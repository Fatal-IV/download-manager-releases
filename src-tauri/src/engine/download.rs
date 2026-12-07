use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{IF_RANGE, RANGE};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::fs::OpenOptions;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::error::EngineError;
use super::filename;
use super::probe::probe;
use super::segment::{self, Segment};

const MAX_RETRIES: u32 = 5;
/// 429 alan parça bu kadar kez beklenip yeniden denenir; her seferinde eşzamanlı bağlantı sayısı azalır.
const MAX_THROTTLE_RETRIES: u32 = 20;
/// 429 sonrası ilk bekleme. Sınırı olan CDN'ler (Cloudflare) saniyeler içinde açmaz; sık denemek
/// pencereyi tazeler.
static THROTTLE_BASE_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(if cfg!(test) { 150 } else { 5000 });
fn throttle_base() -> Duration {
    Duration::from_millis(THROTTLE_BASE_MS.load(Ordering::Relaxed))
}
/// Ek bağlantılar bu aralıkla tek tek açılır (yavaş başlangıç); ilk 429'da artış durur.
const RAMP_STEP: Duration = if cfg!(test) { Duration::from_millis(5) } else { Duration::from_millis(400) };
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// İndirmeyi tanımlayan, değişmeyen girdiler.
#[derive(Debug, Clone)]
pub struct JobSpec {
    pub url: String,
    pub dest_dir: PathBuf,
    /// Verilmezse sunucunun bildirdiği ya da URL'den çıkarılan ad kullanılır.
    pub filename: Option<String>,
    pub connections: u32,
    /// Çerez, Referer, User-Agent gibi ek başlıklar (tarayıcı eklentisinden gelir).
    pub headers: Vec<(String, String)>,
    /// Aynı dosyanın yansı adresleri. Boyutu ve Range desteği eşleşenler parçaları paylaşır.
    /// Çerez gibi başlıklar yalnızca ana adrese gönderilir.
    pub mirrors: Vec<String>,
    /// Ana adres birden fazla IP'ye çözülüyorsa (CDN) bağlantıları bu IP'lere dağıt.
    pub spread_ips: bool,
    /// Bağlantıların en fazla kaç farklı IP'ye (sunucuya) dağıtılacağı; `spread_ips` açıkken geçerli.
    pub spread_count: usize,
    /// Tüm indirmelerin paylaştığı hız sınırlayıcı; yoksa sınırsız.
    pub limiter: Option<Arc<super::Limiter>>,
}

/// Bir parçanın sunucuyla yaptığı gerçek konuşmanın kaydı; parçaların gerçekten ayrı bağlantılarla
/// indiğinin kanıtıdır.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SegMeta {
    /// Gönderilen `Range` başlığı.
    pub range: String,
    /// Sunucunun döndürdüğü HTTP kodu (parça için 206 beklenir); 0 = henüz yanıt yok.
    pub http_status: u16,
    /// Sunucunun yanıttaki `Content-Range` başlığı.
    pub content_range: Option<String>,
    /// Bağlantının kurulduğu sunucu adresi (IP:port).
    pub remote: Option<String>,
    /// Parçanın indirildiği kaynak adres (ana adres ya da yansı).
    pub source: String,
    /// Bu parça için kurulan bağlantı sayısı (1 = ilk denemede, fazlası yeniden deneme/devam).
    pub connections_opened: u32,
    /// Sunucu 429 verdi; parça yeniden denemeden önce bekliyor.
    pub waiting: bool,
}

fn lk<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Çalışan bir parça. Bitişi, boşta kalan bir bağlantı kalan kısmı devralınca küçülebilir; bu yüzden
/// bitiş ile inen miktar tek kilit altında tutulur ve her yazma önce buradan pay alır.
struct Slot {
    /// Oluşturulma sırası; kaynak/IP seçiminde parçayı ayırt eder.
    id: usize,
    start: u64,
    range: Mutex<SlotRange>,
    meta: Mutex<SegMeta>,
}

struct SlotRange {
    end: u64,
    downloaded: u64,
}

impl Slot {
    fn new(id: usize, seg: Segment) -> Self {
        Slot {
            id,
            start: seg.start,
            range: Mutex::new(SlotRange { end: seg.end, downloaded: seg.downloaded }),
            meta: Mutex::new(SegMeta::default()),
        }
    }

    fn segment(&self) -> Segment {
        let r = lk(&self.range);
        Segment { start: self.start, end: r.end, downloaded: r.downloaded }
    }

    /// Parçanın sınırı içinde kalarak en fazla `want` bayt pay alır; payı kadar inmiş sayılır.
    fn reserve(&self, want: u64) -> u64 {
        let mut r = lk(&self.range);
        let left = (r.end + 1).saturating_sub(self.start + r.downloaded);
        let n = want.min(left);
        r.downloaded += n;
        n
    }

    /// Diske yazılamayan payı geri verir.
    fn release(&self, n: u64) {
        lk(&self.range).downloaded -= n;
    }

    /// Aralık sınırı olmayan (Range'siz) akış için ham sayaç.
    fn add_unbounded(&self, n: u64) {
        lk(&self.range).downloaded += n;
    }

    fn reset(&self) {
        lk(&self.range).downloaded = 0;
    }

    fn downloaded(&self) -> u64 {
        lk(&self.range).downloaded
    }
}

/// Duraklatıp devam etmek için saklanması gereken her şey.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobState {
    pub total: Option<u64>,
    pub accepts_ranges: bool,
    pub segments: Vec<Segment>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub part_path: PathBuf,
    pub final_path: PathBuf,
    /// Doğrulanmış kaynaklar; ilki ana adres. Eski kayıtlarda boş olabilir.
    #[serde(default)]
    pub sources: Vec<String>,
    /// Sunucularla yapılan konuşmanın özeti; bittikten ve yeniden başlatıldıktan sonra da görülebilsin diye saklanır.
    #[serde(default)]
    pub conn: Option<ConnSummary>,
}

/// Bir sunucu adresine (IP) bağlanan parça sayısı.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostStat {
    pub host: String,
    pub segments: u32,
}

/// İndirmenin hangi sunuculara, kaç parçayla ve hangi yanıtla bölündüğünün kaydı.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnSummary {
    /// Yanıt alan parça sayısı.
    pub segments: u32,
    /// Bunlardan HTTP 206 (kısmi içerik) alanların sayısı.
    pub partial: u32,
    /// Kaynak adres (ana adres + yansılar) sayısı.
    pub sources: u32,
    pub hosts: Vec<HostStat>,
}

impl ConnSummary {
    /// Parça kayıtlarından özet çıkarır. Yanıt alan parça yoksa `prev` korunur; önceki çalıştırmada
    /// görülen ama bu çalıştırmada görünmeyen sunucular da eklenir.
    pub fn from_meta(meta: &[SegMeta], prev: Option<&ConnSummary>) -> Option<ConnSummary> {
        let answered: Vec<&SegMeta> = meta.iter().filter(|m| m.http_status > 0).collect();
        if answered.is_empty() {
            return prev.cloned();
        }
        let mut hosts: Vec<HostStat> = Vec::new();
        for m in &answered {
            let Some(r) = &m.remote else { continue };
            let host = r.rsplit_once(':').map_or(r.as_str(), |(h, _)| h).to_string();
            match hosts.iter_mut().find(|h| h.host == host) {
                Some(h) => h.segments += 1,
                None => hosts.push(HostStat { host, segments: 1 }),
            }
        }
        if let Some(p) = prev {
            for h in &p.hosts {
                if !hosts.iter().any(|x| x.host == h.host) {
                    hosts.push(h.clone());
                }
            }
        }
        let mut sources: Vec<&str> = answered.iter().map(|m| m.source.as_str()).filter(|s| !s.is_empty()).collect();
        sources.sort_unstable();
        sources.dedup();
        Some(ConnSummary {
            segments: answered.len() as u32,
            partial: answered.iter().filter(|m| m.http_status == 206).count() as u32,
            sources: sources.len() as u32,
            hosts,
        })
    }
}

impl JobState {
    pub fn downloaded(&self) -> u64 {
        self.segments.iter().map(|s| s.downloaded).sum()
    }

    /// Parça parça `Range` ile indirilebilir mi?
    fn ranged(&self) -> bool {
        self.accepts_ranges && self.total.is_some()
    }

    /// `If-Range` için doğrulayıcı. Zayıf ETag'ler (`W/`) bu başlıkta geçersizdir.
    fn validator(&self) -> Option<String> {
        match &self.etag {
            Some(e) if !e.starts_with("W/") => Some(e.clone()),
            _ => self.last_modified.clone(),
        }
    }

    fn is_complete(&self) -> bool {
        self.total.is_some() && self.segments.iter().all(Segment::is_done)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Completed(PathBuf),
    Paused,
    Failed(String),
}

/// Sonuç ne olursa olsun güncel durum döner; böylece duraklatılan ya da hata alan iş sürdürülebilir.
#[derive(Debug, Clone)]
pub struct RunResult {
    pub state: JobState,
    pub outcome: Outcome,
    /// Sunucu 429 verdi ve bu indirme tek akışa düşürüldü. Yalnızca bu indirme için geçerlidir; hiçbir yerde
    /// hatırlanmaz.
    pub throttled: bool,
}

fn with_part_ext(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// `ad.ext` doluysa `ad (1).ext`, `ad (2).ext`… üretir. `.part` dosyaları da dolu sayılır.
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let taken = |p: &Path| p.exists() || with_part_ext(p).exists();
    let first = dir.join(name);
    if !taken(&first) {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = p.extension().and_then(|s| s.to_str());
    (1u32..)
        .map(|n| match ext {
            Some(e) => dir.join(format!("{stem} ({n}).{e}")),
            None => dir.join(format!("{stem} ({n})")),
        })
        .find(|c| !taken(c))
        .expect("sonsuz aralıkta boş ad bulunur")
}

/// Sunucuyu yoklar, parçaları planlar ve `.part` dosyasını önceden ayırır.
/// `n`. 429 sonrası bekleme: `Retry-After` varsa o, yoksa üstel artan süre; en çok 60 sn.
pub(super) fn throttle_wait(n: u32, retry_after: Option<u64>) -> Duration {
    let d = match retry_after {
        Some(s) => Duration::from_secs(s),
        None => throttle_base() * 2u32.pow(n.saturating_sub(1).min(4)),
    };
    d.clamp(Duration::from_secs(1).min(throttle_base()), Duration::from_secs(60))
}

pub(super) fn retry_after_of(resp: &reqwest::Response) -> Option<u64> {
    retry_after(resp)
}

pub async fn prepare(client: &Client, spec: &JobSpec) -> Result<JobState, EngineError> {
    prepare_with(client, spec, &|| {}).await
}

/// `prepare`; sunucu 429 verip yoklama beklemeye geçtiğinde her seferinde `on_wait` çağrılır.
pub async fn prepare_with(client: &Client, spec: &JobSpec, on_wait: &(dyn Fn() + Sync)) -> Result<JobState, EngineError> {
    let info = super::probe::probe_with(client, &spec.url, &spec.headers, on_wait).await?;
    let name = match &spec.filename {
        Some(n) => filename::sanitize(n),
        None => info.filename.clone(),
    };
    tokio::fs::create_dir_all(&spec.dest_dir).await?;
    let final_path = unique_path(&spec.dest_dir, &name);
    let part_path = with_part_ext(&final_path);

    let segments = match info.total {
        Some(t) if info.accepts_ranges => segment::plan(t, spec.connections),
        Some(t) => segment::plan(t, 1),
        // Boyut bilinmiyor: tek yer tutucu parça; gerçek boyut indirme bitince öğrenilir.
        None => vec![Segment { start: 0, end: 0, downloaded: 0 }],
    };

    // Yansıları sınarız; yalnızca aynı boyutta ve Range destekleyenler kullanılır.
    let mut sources = vec![spec.url.clone()];
    if info.accepts_ranges && info.total.is_some() {
        for m in &spec.mirrors {
            if sources.contains(m) {
                continue;
            }
            if let Ok(mi) = probe(client, m, &[]).await {
                if mi.accepts_ranges && mi.total == info.total {
                    sources.push(m.clone());
                }
            }
        }
    }

    let file = tokio::fs::File::create(&part_path).await?;
    if let Some(t) = info.total {
        file.set_len(t).await?;
    }

    Ok(JobState {
        total: info.total,
        accepts_ranges: info.accepts_ranges,
        segments,
        etag: info.etag,
        last_modified: info.last_modified,
        part_path,
        final_path,
        sources,
        conn: None,
    })
}

/// Adı birden fazla IP'ye çözülen sunucu için her IP'ye sabitlenmiş istemciler üretir.
/// IPv4 ve IPv6 adresleri birlikte değerlendirilir (IPv4 önce); ulaşılamayan adresler kısa bir bağlantı
/// denemesiyle elenir, böylece çalışmayan bir IPv6 adresine parça düşmez.
async fn pinned_clients(url: &str, count: usize) -> Vec<Client> {
    let Ok(u) = reqwest::Url::parse(url) else { return Vec::new() };
    let (Some(host), Some(port)) = (u.host_str(), u.port_or_known_default()) else { return Vec::new() };
    if host.parse::<std::net::IpAddr>().is_ok() {
        return Vec::new();
    }
    let Ok(addrs) = tokio::net::lookup_host((host, port)).await else { return Vec::new() };
    let mut ips: Vec<std::net::IpAddr> = addrs.map(|a| a.ip()).collect();
    // Sistem DNS'i yeterli adres vermediyse genel çözümleyicilerden ek uç sunucular iste (CDN'ler her
    // çözümleyiciye farklı adres verir).
    if ips.len() < count {
        let extra = futures_util::future::join_all(super::dns::PUBLIC_RESOLVERS.iter().map(|r| super::dns::resolve_a(host, r))).await;
        ips.extend(extra.into_iter().flatten());
    }
    // `IpAddr` sıralamasında IPv4 adresleri IPv6'dan önce gelir.
    ips.sort();
    ips.dedup();
    ips.truncate(count.max(1) * 2);
    let probes = ips.iter().map(|ip| {
        let addr = std::net::SocketAddr::new(*ip, port);
        async move {
            let ok = tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect(addr)).await;
            matches!(ok, Ok(Ok(_)))
        }
    });
    let reachable = futures_util::future::join_all(probes).await;
    let mut ips: Vec<std::net::IpAddr> =
        ips.into_iter().zip(reachable).filter_map(|(ip, ok)| ok.then_some(ip)).collect();
    ips.truncate(count);
    if ips.len() < 2 {
        return Vec::new();
    }
    ips.into_iter()
        .filter_map(|ip| {
            Client::builder()
                .resolve(host, std::net::SocketAddr::new(ip, port))
                .connect_timeout(Duration::from_secs(20))
                .build()
                .ok()
        })
        .collect()
}

async fn build_sources(client: &Client, spec: &JobSpec, state: &JobState) -> Vec<Source> {
    let urls = if state.sources.is_empty() { vec![spec.url.clone()] } else { state.sources.clone() };
    let ranged = state.ranged();
    let mut out = Vec::new();
    for (i, url) in urls.into_iter().enumerate() {
        let mut clients = if spec.spread_ips && ranged { pinned_clients(&url, spec.spread_count).await } else { Vec::new() };
        if clients.is_empty() {
            clients.push(client.clone());
        }
        let primary = i == 0;
        out.push(Source {
            url,
            headers: if primary { spec.headers.clone() } else { Vec::new() },
            clients,
            validator: if primary { state.validator() } else { None },
        });
    }
    out
}

/// Görev başına paylaşılan, değişmeyen bağlam.
/// Bir indirme kaynağı: adres, ona özel başlıklar ve bağlantı kurulacak istemciler.
struct Source {
    url: String,
    headers: Vec<(String, String)>,
    /// CDN dağıtımında her biri farklı bir IP'ye sabitlenmiş istemciler; yoksa tek istemci.
    clients: Vec<Client>,
    /// `If-Range` doğrulayıcısı; yalnızca ana adres için.
    validator: Option<String>,
}

struct Shared {
    sources: Vec<Source>,
    part_path: PathBuf,
    ranged: bool,
    total: Option<u64>,
    /// Devam ediliyorsa sunucuya `If-Range` ile kaynağın değişmediğini doğrulatırız.
    resuming: bool,
    /// Tüm parçalar, oluşturulma sırasıyla. Bölünme yeni parça ekler; var olan hiç silinmez.
    parts: Mutex<Vec<Arc<Slot>>>,
    /// Aynı anda açık olabilecek bağlantı sayısı; sunucu 429 verirse azalır.
    slots: Arc<Semaphore>,
    cap: AtomicUsize,
    /// Sunucu en az bir kez 429 verdi; bağlantı artışı durur.
    throttled: AtomicBool,
    /// Birden fazla bağlantıyla çalışırken 429 görüldü: bekleyen parçalar başlamaz, çalışanlar biter ve
    /// kalan iş tek akışa birleştirilir.
    collapsing: AtomicBool,
    /// Bu çalıştırma birleştirmeye uygun mu (Range var ve birden fazla bağlantı isteniyor).
    collapsible: bool,
    limiter: Option<Arc<super::Limiter>>,
}

impl Shared {
    /// Parçaları ve kayıtlarını dosya konumuna göre sıralı döner.
    fn snapshot(&self) -> (Vec<Segment>, Vec<SegMeta>) {
        let mut all: Vec<(Segment, SegMeta)> =
            lk(&self.parts).iter().map(|p| (p.segment(), lk(&p.meta).clone())).collect();
        all.sort_by_key(|(s, _)| s.start);
        all.into_iter().unzip()
    }

    /// Boşta kalan bağlantı için en çok baytı kalan parçanın ikinci yarısını yeni parça yapar.
    /// Bölünecek yer yoksa `None`.
    fn split_largest(&self) -> Option<Arc<Slot>> {
        if !self.ranged {
            return None;
        }
        let mut parts = lk(&self.parts);
        let victim = parts
            .iter()
            .filter_map(|p| {
                let r = lk(&p.range);
                let pos = p.start + r.downloaded;
                segment::split_point(pos, r.end).map(|_| (r.end + 1 - pos, p))
            })
            .max_by_key(|(left, _)| *left)
            .map(|(_, p)| p.clone())?;
        let mut r = lk(&victim.range);
        // Yukarıdaki ölçümden sonra parça ilerlemiş olabilir; konumu kilit altında yeniden hesapla.
        let mid = segment::split_point(victim.start + r.downloaded, r.end)?;
        let tail = Segment { start: mid, end: r.end, downloaded: 0 };
        r.end = mid - 1;
        drop(r);
        let slot = Arc::new(Slot::new(parts.len(), tail));
        parts.push(slot.clone());
        Some(slot)
    }
}

/// Biten baytları koruyup bitmemiş her şeyi, ilk eksik bayttan dosya sonuna uzanan tek parçaya birleştirir.
/// Böylece kalan iş tek bir istekle (parçalara bölünmeden) indirilebilir.
fn collapse(state: &JobState) -> JobState {
    let mut out = state.clone();
    let (Some(total), Some(p)) = (
        state.total,
        state.segments.iter().filter(|s| !s.is_done()).map(Segment::resume_from).min(),
    ) else {
        return out;
    };
    out.segments = state
        .segments
        .iter()
        .filter(|s| s.start < p)
        .map(|s| {
            if s.end < p {
                *s
            } else {
                Segment { start: s.start, end: p - 1, downloaded: p - s.start }
            }
        })
        .collect();
    out.segments.push(Segment { start: p, end: total - 1, downloaded: 0 });
    out
}

/// İndirmeyi çalıştırır. `cancel` tetiklenirse indirilen kısım korunarak `Paused` döner.
/// Sunucu 429 ile istek sınırı koyarsa paralel parçalar bırakılır ve kalan iş tek istekle bitirilir.
pub async fn run(
    client: &Client,
    spec: &JobSpec,
    state: JobState,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync>,
) -> RunResult {
    let mut res = run_once(client, spec, state, cancel.clone(), on_progress.clone()).await;
    let incomplete = matches!(res.outcome, Outcome::Failed(_)) && !res.state.is_complete();
    if res.throttled && incomplete && !cancel.is_cancelled() {
        // Sınır penceresinin açılması için bir süre dokunmadan bekleriz.
        tokio::select! {
            _ = cancel.cancelled() => {}
            _ = tokio::time::sleep(throttle_wait(1, None)) => {}
        }
        let mut single = spec.clone();
        single.connections = 1;
        res = run_once(client, &single, collapse(&res.state), cancel, on_progress).await;
        res.throttled = true;
    }
    res
}

async fn run_once(
    client: &Client,
    spec: &JobSpec,
    mut state: JobState,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync>,
) -> RunResult {
    // Range desteklemeyen sunucuda kaldığı yerden devam edilemez; baştan başlarız.
    if !state.accepts_ranges {
        for s in &mut state.segments {
            s.downloaded = 0;
        }
    }

    let sources = build_sources(client, spec, &state).await;
    let parts: Vec<Arc<Slot>> =
        state.segments.iter().enumerate().map(|(i, s)| Arc::new(Slot::new(i, *s))).collect();
    let pending: Vec<Arc<Slot>> = parts
        .iter()
        .filter(|p| !(state.total.is_some() && p.segment().is_done()))
        .cloned()
        .collect();
    // Önceki bölünmelerden çok parça kalmış olsa da kullanıcının bağlantı sayısını aşmayız.
    let permits = pending.len().min(spec.connections.max(1) as usize).max(1);
    let shared = Arc::new(Shared {
        sources,
        part_path: state.part_path.clone(),
        ranged: state.ranged(),
        total: state.total,
        resuming: state.downloaded() > 0,
        parts: Mutex::new(parts),
        // Tek bağlantıyla başlarız; sunucu sınırlıyorsa çoğu istek 429 alıp hiç ilerlemezdi.
        slots: Arc::new(Semaphore::new(1)),
        cap: AtomicUsize::new(1),
        throttled: AtomicBool::new(false),
        collapsing: AtomicBool::new(false),
        collapsible: state.ranged() && spec.connections > 1 && permits > 1,
        limiter: spec.limiter.clone(),
    });

    // Bir parça hata verirse kardeşlerini durdurmak için ayrı bir alt belirteç.
    let stop = cancel.child_token();
    let mut set = JoinSet::new();
    for slot in pending {
        set.spawn(fetch_segment(shared.clone(), slot, stop.clone()));
    }

    let reporter_stop = CancellationToken::new();
    tokio::spawn({
        let shared = shared.clone();
        let stop = reporter_stop.clone();
        async move {
            while shared.cap.load(Ordering::SeqCst) < permits {
                tokio::select! {
                    _ = stop.cancelled() => return,
                    _ = tokio::time::sleep(RAMP_STEP) => {}
                }
                if shared.throttled.load(Ordering::SeqCst) {
                    return;
                }
                shared.cap.fetch_add(1, Ordering::SeqCst);
                shared.slots.add_permits(1);
            }
        }
    });
    let reporter = tokio::spawn({
        let shared = shared.clone();
        let stop = reporter_stop.clone();
        let cb = on_progress.clone();
        async move {
            loop {
                tokio::select! {
                    _ = stop.cancelled() => break,
                    _ = tokio::time::sleep(PROGRESS_INTERVAL) => {
                        let (segs, meta) = shared.snapshot();
                        cb(&segs, &meta);
                    }
                }
            }
        }
    });

    let mut failure: Option<String> = None;
    while let Some(res) = set.join_next().await {
        let err = match res {
            Ok(Ok(())) => {
                // Bağlantı boşa çıktı: en çok baytı kalan parçayı paylaşarak çalışmaya devam et.
                if failure.is_none() && !stop.is_cancelled() && !shared.collapsing.load(Ordering::SeqCst) {
                    if let Some(slot) = shared.split_largest() {
                        set.spawn(fetch_segment(shared.clone(), slot, stop.clone()));
                    }
                }
                continue;
            }
            Ok(Err(e)) => e.to_string(),
            Err(join) => join.to_string(),
        };
        failure.get_or_insert(err);
        stop.cancel();
    }
    reporter_stop.cancel();
    let _ = reporter.await;

    let (segs, meta) = shared.snapshot();
    state.segments = segs;
    state.conn = ConnSummary::from_meta(&meta, state.conn.as_ref());
    on_progress(&state.segments, &meta);

    // Boyut bilinmiyorsa akışın sorunsuz bitmesi tamamlanma demektir.
    if state.total.is_none() && failure.is_none() && !cancel.is_cancelled() {
        let n = state.downloaded();
        state.total = Some(n);
        state.segments = if n == 0 { Vec::new() } else { vec![Segment { start: 0, end: n - 1, downloaded: n }] };
    }

    let outcome = if let Some(msg) = failure {
        Outcome::Failed(msg)
    } else if state.is_complete() {
        match finalize(&mut state).await {
            Ok(path) => Outcome::Completed(path),
            Err(e) => Outcome::Failed(e.to_string()),
        }
    } else if cancel.is_cancelled() {
        Outcome::Paused
    } else {
        Outcome::Failed("İndirme eksik bitti".to_string())
    };

    RunResult { state, outcome, throttled: shared.collapsing.load(Ordering::SeqCst) }
}

/// `.part` dosyasını son adına taşır.
async fn finalize(state: &mut JobState) -> Result<PathBuf, EngineError> {
    // Hazırlıktan bu yana aynı ad alınmış olabilir; ezmeyelim.
    if state.final_path.exists() {
        let dir = state.final_path.parent().unwrap_or(Path::new("."));
        let name = state.final_path.file_name().and_then(|n| n.to_str()).unwrap_or("indirme");
        state.final_path = unique_path(dir, name);
    }
    tokio::fs::rename(&state.part_path, &state.final_path).await?;
    Ok(state.final_path.clone())
}

/// Tek bir parçayı indirir. Geçici hatalarda üstel geri çekilmeyle yeniden dener; sunucu 429 verirse
/// eşzamanlı bağlantı sayısını azaltıp `Retry-After` kadar bekler.
async fn fetch_segment(
    sh: Arc<Shared>,
    slot: Arc<Slot>,
    cancel: CancellationToken,
) -> Result<(), EngineError> {
    let idx = slot.id;
    let mut attempt = 0;
    let mut throttled = 0;
    // Kaynak kayması: bir yansı başarısız olursa parça sıradaki kaynağa geçer.
    let mut shift = 0;
    // Her yeniden denemede IP'yi de değiştiririz.
    let mut failures = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Ok(());
        }
        let permit = tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            p = sh.slots.clone().acquire_owned() => match p {
                Ok(p) => p,
                Err(_) => return Ok(()),
            },
        };
        if sh.collapsing.load(Ordering::SeqCst) {
            return Ok(());
        }
        let n = sh.sources.len();
        let src = &sh.sources[(idx + shift) % n];
        let client = &src.clients[(idx / n + failures) % src.clients.len()];
        let wait = match try_once(&sh, src, client, &slot, &cancel).await {
            Ok(()) => return Ok(()),
            Err(EngineError::Throttled { .. }) if sh.collapsible => {
                // Parça kalır; çalışan kardeşler biter, sonra kalan iş tek akışla indirilir.
                sh.collapsing.store(true, Ordering::SeqCst);
                sh.throttled.store(true, Ordering::SeqCst);
                return Ok(());
            }
            Err(EngineError::Throttled { retry_after }) if throttled < MAX_THROTTLE_RETRIES => {
                throttled += 1;
                lk(&slot.meta).waiting = true;
                sh.throttled.store(true, Ordering::SeqCst);
                // Bu izni geri vermeyiz: sunucu bu kadar bağlantıyı kaldırmıyor. En az 1 bağlantı kalır.
                let shrunk = sh.cap.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |c| (c > 1).then(|| c - 1));
                if shrunk.is_ok() {
                    permit.forget();
                } else {
                    drop(permit);
                }
                throttle_wait(throttled, retry_after)
            }
            Err(e) if attempt < MAX_RETRIES && e.is_retryable() => {
                attempt += 1;
                failures += 1;
                drop(permit);
                Duration::from_millis(250 * 2u64.pow(attempt - 1))
            }
            Err(e) if shift + 1 < n => {
                // Bu kaynak vazgeçirdi; parçayı sıradaki kaynaktan dene.
                let _ = e;
                shift += 1;
                attempt = 0;
                drop(permit);
                Duration::from_millis(200)
            }
            Err(e) => return Err(e),
        };
        tokio::select! {
            _ = cancel.cancelled() => return Ok(()),
            _ = tokio::time::sleep(wait) => {}
        }
    }
}

/// `Retry-After` saniye cinsindense okur (tarih biçimi desteklenmez).
fn retry_after(resp: &reqwest::Response) -> Option<u64> {
    resp.headers().get(reqwest::header::RETRY_AFTER)?.to_str().ok()?.trim().parse().ok()
}

async fn try_once(
    sh: &Shared,
    src: &Source,
    client: &Client,
    slot: &Slot,
    cancel: &CancellationToken,
) -> Result<(), EngineError> {
    // Bölünme parçanın bitişini istek sürerken değiştirebilir; istek anındaki hali kullanılır,
    // akış sırasında `reserve` güncel sınırı uygular.
    let seg = slot.segment();
    let mut req = client.get(&src.url);
    for (k, v) in &src.headers {
        req = req.header(k, v);
    }

    let start = if sh.ranged {
        let done = seg.downloaded;
        if done >= seg.len() {
            return Ok(());
        }
        let start = seg.start + done;
        req = req.header(RANGE, format!("bytes={start}-{}", seg.end));
        if done > 0 || sh.resuming {
            if let Some(v) = &src.validator {
                req = req.header(IF_RANGE, v);
            }
        }
        start
    } else {
        // Range yok: her denemede baştan yazarız.
        slot.reset();
        0
    };

    let resp = req.send().await?;
    let status = resp.status();
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(EngineError::Throttled { retry_after: retry_after(&resp) });
    }
    {
        let mut m = lk(&slot.meta);
        m.range = if sh.ranged { format!("bytes={start}-{}", seg.end) } else { "(tümü)".into() };
        m.http_status = status.as_u16();
        m.content_range = resp
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        m.remote = resp.remote_addr().map(|a| a.to_string());
        m.source = src.url.clone();
        m.connections_opened += 1;
        m.waiting = false;
    }
    if sh.ranged {
        if status != StatusCode::PARTIAL_CONTENT {
            // 200 gelmesi, If-Range'in tutmadığını, yani kaynağın değiştiğini gösterir.
            return Err(if status.is_success() {
                EngineError::ResourceChanged
            } else {
                EngineError::Status(status.as_u16())
            });
        }
    } else if !status.is_success() {
        return Err(EngineError::Status(status.as_u16()));
    }

    let mut file = OpenOptions::new().write(true).open(&sh.part_path).await?;
    file.seek(SeekFrom::Start(start)).await?;
    let mut stream = resp.bytes_stream();

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                file.flush().await?;
                return Ok(());
            }
            next = stream.next() => match next {
                None => break,
                Some(Err(e)) => {
                    file.flush().await?;
                    return Err(e.into());
                }
                Some(Ok(chunk)) => {
                    if let Some(l) = &sh.limiter {
                        // Beklerken duraklatılırsa hemen çık; akış okunmadıkça TCP de yavaşlar.
                        tokio::select! {
                            _ = l.acquire(chunk.len()) => {}
                            _ = cancel.cancelled() => {
                                file.flush().await?;
                                return Ok(());
                            }
                        }
                    }
                    let n = if sh.ranged {
                        // Parçanın (bölünmeyle küçülmüş olabilecek) sınırını aşan bayt komşu parçanın
                        // alanına yazılmasın; sunucu fazla gönderse bile kırpılır.
                        let n = slot.reserve(chunk.len() as u64);
                        if n == 0 {
                            break;
                        }
                        n as usize
                    } else {
                        chunk.len()
                    };
                    if let Err(e) = file.write_all(&chunk[..n]).await {
                        if sh.ranged {
                            slot.release(n as u64);
                        }
                        return Err(e.into());
                    }
                    if !sh.ranged {
                        slot.add_unbounded(n as u64);
                    }
                }
            }
        }
    }
    file.flush().await?;

    if let Some(total) = sh.total {
        let expected = if sh.ranged { slot.segment().len() } else { total };
        if slot.downloaded() < expected {
            return Err(EngineError::Truncated);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testserver::{pattern, spawn, Cfg};
    use super::*;

    fn spec(url: String, dir: &Path, connections: u32) -> JobSpec {
        JobSpec { url, dest_dir: dir.to_path_buf(), filename: None, connections, headers: vec![], mirrors: vec![], spread_ips: false, spread_count: 2, limiter: None }
    }

    fn noop() -> Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync> {
        Arc::new(|_, _| {})
    }

    #[tokio::test]
    async fn probe_outlasts_a_rate_limited_server() {
        // Sınır birkaç denemeden uzun sürüyor; yoklama pes edip indirmeyi düşürmemeli.
        let srv = spawn(Cfg { total: 512 * 1024, reject_first: 6, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 2);
        let state = prepare(&client, &sp).await.expect("yoklama 429'larda pes etmemeli");
        assert_eq!(state.total, Some(512 * 1024));
    }

    #[tokio::test]
    async fn completes_against_ip_request_limit() {
        // Pencerede yalnızca 2 isteğe izin veren sunucu (AnyDesk/Cloudflare benzeri).
        let total = 4 * 1024 * 1024;
        let srv = spawn(Cfg { total, rate_limit: Some((2, 1500)), ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 8);
        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("tamamlanmadı: {:?}", res.outcome) };
        assert_eq!(std::fs::read(path).unwrap(), pattern(total));
    }

    #[tokio::test]
    async fn prepare_reports_waiting_on_server_limit() {
        let srv = spawn(Cfg { total: 512 * 1024, reject_first: 2, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 2);
        let waits = AtomicUsize::new(0);
        prepare_with(&client, &sp, &|| {
            waits.fetch_add(1, Ordering::SeqCst);
        })
        .await
        .unwrap();
        assert_eq!(waits.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn segments_flag_waiting_while_throttled() {
        let total = 4 * 1024 * 1024;
        let srv = spawn(Cfg { total, rate_limit: Some((2, 1500)), ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 8);
        let state = prepare(&client, &sp).await.unwrap();
        let seen = Arc::new(AtomicBool::new(false));
        let flag = seen.clone();
        let cb: Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync> = Arc::new(move |_, m| {
            if m.iter().any(|x| x.waiting) {
                flag.store(true, Ordering::SeqCst);
            }
        });
        let res = run(&client, &sp, state, CancellationToken::new(), cb).await;
        assert!(matches!(res.outcome, Outcome::Completed(_)));
        assert!(seen.load(Ordering::SeqCst), "429 beklemesi hiç bildirilmedi");
        assert!(res.state.segments.len() > 1);
    }

    /// Gerçek ağ: `cargo test live_anydesk -- --ignored --nocapture`
    #[tokio::test]
    #[ignore]
    async fn live_anydesk_download() {
        THROTTLE_BASE_MS.store(5000, Ordering::Relaxed); // gerçek bekleme süreleri
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let mut sp = spec("https://download.anydesk.com/AnyDesk.exe".into(), dir.path(), 8);
        sp.headers = vec![("Referer".into(), "https://anydesk.com/".into())];
        let t = std::time::Instant::now();
        let state = prepare_with(&client, &sp, &|| println!("[{:?}] yoklama 429, bekleniyor", t.elapsed())).await.unwrap();
        println!("[{:?}] yoklama tamam: {:?} bayt", t.elapsed(), state.total);
        let last = Arc::new(Mutex::new(std::time::Instant::now() - Duration::from_secs(9)));
        let cb: Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync> = Arc::new(move |segs, meta| {
            let mut l = last.lock().unwrap();
            if l.elapsed() >= Duration::from_secs(5) {
                *l = std::time::Instant::now();
                let got: u64 = segs.iter().map(|s| s.downloaded).sum();
                let st: Vec<_> = meta.iter().map(|m| (m.http_status, m.waiting)).collect();
                println!("[{:?}] {} bayt, {} parça, {:?}", t.elapsed(), got, segs.len(), st);
            }
        });
        let res = run(&client, &sp, state, CancellationToken::new(), cb).await;
        println!("[{:?}] sonuç: {:?}, parça: {}", t.elapsed(), res.outcome, res.state.segments.len());
        assert!(matches!(res.outcome, Outcome::Completed(_)));
    }

    #[test]
    fn collapse_merges_unfinished_work_into_one_tail() {
        let seg = |start, end, downloaded| Segment { start, end, downloaded };
        let st = JobState {
            total: Some(400),
            accepts_ranges: true,
            segments: vec![seg(0, 99, 100), seg(100, 199, 30), seg(200, 299, 100), seg(300, 399, 0)],
            etag: None,
            last_modified: None,
            part_path: PathBuf::new(),
            final_path: PathBuf::new(),
            sources: vec![],
            conn: None,
        };
        let c = collapse(&st);
        assert_eq!(c.segments, vec![seg(0, 99, 100), seg(100, 129, 30), seg(130, 399, 0)]);
    }

    #[tokio::test]
    async fn throttled_download_collapses_to_a_single_stream() {
        let total = 4 * 1024 * 1024;
        let srv = spawn(Cfg { total, rate_limit: Some((2, 1500)), ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 8);
        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(path).unwrap(), pattern(total));
        assert!(res.throttled, "429 görüldü ama tek akışa geçilmedi");
        assert!(res.state.segments.len() <= 3, "parça sayısı azalmadı: {}", res.state.segments.len());
        assert!(srv.requests() <= 14, "çok fazla istek: {}", srv.requests());
    }

    #[tokio::test]
    async fn unthrottled_download_stays_parallel() {
        let srv = spawn(Cfg { total: 4 * 1024 * 1024, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);
        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        assert!(matches!(res.outcome, Outcome::Completed(_)));
        assert!(!res.throttled);
        assert!(res.state.segments.len() >= 4);
    }

    #[test]
    fn throttle_wait_grows_and_honors_retry_after() {
        assert_eq!(throttle_wait(1, Some(3)), Duration::from_secs(3));
        assert_eq!(throttle_wait(1, Some(500)), Duration::from_secs(60));
        assert!(throttle_wait(2, None) > throttle_wait(1, None));
        assert!(throttle_wait(20, None) <= Duration::from_secs(60));
    }

    #[tokio::test]
    async fn segments_report_real_range_requests() {
        let srv = spawn(Cfg { total: 4 * 1024 * 1024, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);
        let state = prepare(&client, &sp).await.unwrap();
        let last: Arc<Mutex<Vec<SegMeta>>> = Arc::default();
        let sink = last.clone();
        let cb: Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync> =
            Arc::new(move |_, m| *sink.lock().unwrap() = m.to_vec());
        let res = run(&client, &sp, state.clone(), CancellationToken::new(), cb).await;
        assert!(matches!(res.outcome, Outcome::Completed(_)));
        let meta = last.lock().unwrap().clone();
        // Hızlı sunucuda boşa çıkan bağlantı bir parçayı bölebilir; en az ilk dördü vardır.
        assert!(meta.len() >= 4);
        assert_eq!(meta.len(), res.state.segments.len());
        for (m, seg) in meta.iter().zip(&res.state.segments) {
            assert_eq!(m.http_status, 206);
            // İstek anındaki bitiş, sonradan bölünmeyle küçülmüş olabilir; başlangıç değişmez.
            assert!(m.range.starts_with(&format!("bytes={}-", seg.start)), "{} / {}", m.range, seg.start);
            assert!(m.content_range.as_deref().unwrap().starts_with(&format!("bytes {}-", seg.start)));
            assert!(m.remote.is_some());
            assert_eq!(m.connections_opened, 1);
        }
    }

    /// Parçalar boşluksuz, çakışmasız ve tamamen inmiş olmalı.
    fn assert_tiled(state: &JobState, total: u64) {
        let mut segs = state.segments.clone();
        segs.sort_by_key(|s| s.start);
        assert_eq!(segs.first().unwrap().start, 0);
        assert_eq!(segs.last().unwrap().end, total - 1);
        for w in segs.windows(2) {
            assert_eq!(w[0].end + 1, w[1].start, "boşluk ya da çakışma var");
        }
        for s in &segs {
            assert_eq!(s.downloaded, s.len(), "parça {}-{} eksik ya da fazla indi", s.start, s.end);
        }
    }

    #[tokio::test]
    async fn idle_connection_takes_half_of_the_slowest_segment() {
        // İlk parça yavaş; diğer üçü hemen biter ve boşta kalan bağlantılar onu paylaşmalı.
        let total = 4 * 1024 * 1024;
        let srv = spawn(Cfg { total, slow_first_ms: 40, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);
        let state = prepare(&client, &sp).await.unwrap();
        assert_eq!(state.segments.len(), 4);

        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(path).unwrap(), pattern(total));
        assert!(res.state.segments.len() > 4, "yavaş parça bölünmedi: {} parça", res.state.segments.len());
        assert_tiled(&res.state, total as u64);
        assert!(srv.peak_concurrent() <= 4, "bağlantı sınırı aşıldı: {}", srv.peak_concurrent());
    }

    #[tokio::test]
    async fn pause_and_resume_after_a_split_keeps_the_file_exact() {
        let total = 4 * 1024 * 1024;
        let srv = spawn(Cfg { total, slow_first_ms: 40, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);
        let state = prepare(&client, &sp).await.unwrap();

        let cancel = CancellationToken::new();
        let c2 = cancel.clone();
        tokio::spawn(async move {
            // Hızlı parçalar birkaç ms'de biter ve yavaşı böler; yavaş kalan kısım ~160 ms sürer.
            tokio::time::sleep(Duration::from_millis(60)).await;
            c2.cancel();
        });
        let paused = run(&client, &sp, state, cancel, noop()).await;
        assert_eq!(paused.outcome, Outcome::Paused);
        assert!(paused.state.segments.len() > 4, "duraklatmadan önce bölünmedi");

        let expected = pattern(total);
        let on_disk = std::fs::read(&paused.state.part_path).unwrap();
        for s in &paused.state.segments {
            let (a, b) = (s.start as usize, (s.start + s.downloaded) as usize);
            assert_eq!(on_disk[a..b], expected[a..b], "parça {}-{} bozuk", s.start, s.end);
        }

        let resumed = run(&client, &sp, paused.state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = resumed.outcome else { panic!("{:?}", resumed.outcome) };
        assert_eq!(std::fs::read(&path).unwrap(), expected);
        assert_tiled(&resumed.state, total as u64);
    }

    #[tokio::test]
    async fn backs_off_when_server_limits_connections() {
        // Sunucu aynı anda en fazla 2 bağlantıya izin veriyor; 8 istiyoruz.
        let srv = spawn(Cfg { total: 4 * 1024 * 1024, throttle_ms: 5, max_concurrent: 2, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 8);
        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(path).unwrap(), pattern(4 * 1024 * 1024));
        assert!(srv.peak_concurrent() <= 2);
    }

    #[tokio::test]
    async fn parts_are_shared_across_valid_mirrors_and_bad_mirrors_are_dropped() {
        let total = 4 * 1024 * 1024;
        let main = spawn(Cfg { total, ..Cfg::default() }).await;
        let good = spawn(Cfg { total, ..Cfg::default() }).await;
        let wrong_size = spawn(Cfg { total: total + 5, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let mut sp = spec(main.url.clone(), dir.path(), 4);
        sp.mirrors = vec![good.url.clone(), wrong_size.url.clone()];
        let state = prepare(&client, &sp).await.unwrap();
        assert_eq!(state.sources, vec![main.url.clone(), good.url.clone()]);

        let last: Arc<Mutex<Vec<SegMeta>>> = Arc::default();
        let sink = last.clone();
        let cb: Arc<dyn Fn(&[Segment], &[SegMeta]) + Send + Sync> =
            Arc::new(move |_, m| *sink.lock().unwrap() = m.to_vec());
        let res = run(&client, &sp, state, CancellationToken::new(), cb).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(path).unwrap(), pattern(total));
        let meta = last.lock().unwrap().clone();
        assert!(meta.iter().any(|m| m.source == main.url));
        assert!(meta.iter().any(|m| m.source == good.url));
    }

    #[tokio::test]
    async fn falls_back_to_main_when_a_mirror_fails() {
        let total = 2 * 1024 * 1024;
        let main = spawn(Cfg { total, ..Cfg::default() }).await;
        let flaky = spawn(Cfg { total, fail_range_requests: 1000, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let mut sp = spec(main.url.clone(), dir.path(), 4);
        sp.mirrors = vec![flaky.url.clone()];
        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(path).unwrap(), pattern(total));
    }

    #[tokio::test]
    async fn probe_reports_size_ranges_and_filename() {
        let srv = spawn(Cfg { total: 1_000_000, ..Cfg::default() }).await;
        let info = probe(&Client::new(), &srv.url, &[]).await.unwrap();
        assert_eq!(info.total, Some(1_000_000));
        assert!(info.accepts_ranges);
        assert_eq!(info.filename, "test file.bin");
        assert!(info.etag.is_some());
    }

    #[tokio::test]
    async fn segmented_download_matches_source() {
        let total = 3 * 1024 * 1024 + 123;
        let srv = spawn(Cfg { total, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);

        let state = prepare(&client, &sp).await.unwrap();
        assert_eq!(state.segments.len(), 4);
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;

        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(&path).unwrap(), pattern(total));
        assert!(!res.state.part_path.exists(), ".part dosyası kalmamalı");
        assert_eq!(res.state.downloaded(), total as u64);
    }

    #[tokio::test]
    async fn pause_then_resume_completes_correctly() {
        let total = 4 * 1024 * 1024;
        let srv = spawn(Cfg { total, throttle_ms: 25, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);
        let state = prepare(&client, &sp).await.unwrap();

        // İlk çalıştırma: bir süre sonra duraklat.
        let cancel = CancellationToken::new();
        let c2 = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(150)).await;
            c2.cancel();
        });
        let paused = run(&client, &sp, state, cancel, noop()).await;
        assert_eq!(paused.outcome, Outcome::Paused);
        let got = paused.state.downloaded();
        assert!(got > 0 && got < total as u64, "kısmi indirmeli: {got}");

        // Duraklatma anında her parçanın diske yazdığı bayt, kaynakla birebir aynı olmalı.
        let on_disk = std::fs::read(&paused.state.part_path).unwrap();
        let expected = pattern(total);
        for s in &paused.state.segments {
            let (a, b) = (s.start as usize, (s.start + s.downloaded) as usize);
            assert_eq!(on_disk[a..b], expected[a..b], "parça {}-{} bozuk", s.start, s.end);
        }

        // Devam: kalan kısım inip dosya tamamlanmalı.
        let resumed = run(&client, &sp, paused.state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = resumed.outcome else { panic!("{:?}", resumed.outcome) };
        assert_eq!(std::fs::read(&path).unwrap(), expected);
    }

    #[tokio::test]
    async fn falls_back_to_single_connection_without_range_support() {
        let total = 1024 * 1024;
        let srv = spawn(Cfg { total, ranges: false, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 8);

        let state = prepare(&client, &sp).await.unwrap();
        assert!(!state.accepts_ranges);
        assert_eq!(state.segments.len(), 1);
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(&path).unwrap(), pattern(total));
    }

    #[tokio::test]
    async fn retries_transient_server_errors() {
        let total = 2 * 1024 * 1024;
        let srv = spawn(Cfg { total, fail_range_requests: 2, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);

        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(&path).unwrap(), pattern(total));
    }

    #[tokio::test]
    async fn permanent_client_error_fails_without_retrying_forever() {
        let srv = spawn(Cfg { total: 2 * 1024 * 1024, status_override: Some(403), ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let res = prepare(&Client::new(), &spec(srv.url.clone(), dir.path(), 4)).await;
        assert!(matches!(res, Err(EngineError::Status(403))));
    }

    #[tokio::test]
    async fn unknown_length_downloads_until_stream_ends() {
        let total = 700 * 1024;
        let srv = spawn(Cfg { total, ranges: false, unknown_length: true, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);

        let state = prepare(&client, &sp).await.unwrap();
        assert_eq!(state.total, None);
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::read(&path).unwrap(), pattern(total));
        assert_eq!(res.state.total, Some(total as u64));
    }

    #[tokio::test]
    async fn empty_file_completes() {
        let srv = spawn(Cfg { total: 0, ..Cfg::default() }).await;
        let dir = tempfile::tempdir().unwrap();
        let client = Client::new();
        let sp = spec(srv.url.clone(), dir.path(), 4);
        let state = prepare(&client, &sp).await.unwrap();
        let res = run(&client, &sp, state, CancellationToken::new(), noop()).await;
        let Outcome::Completed(path) = res.outcome else { panic!("{:?}", res.outcome) };
        assert_eq!(std::fs::metadata(path).unwrap().len(), 0);
    }

    #[test]
    fn unique_path_avoids_existing_files_and_part_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.zip"), b"x").unwrap();
        std::fs::write(dir.path().join("a (1).zip.part"), b"x").unwrap();
        assert_eq!(unique_path(dir.path(), "a.zip"), dir.path().join("a (2).zip"));
        assert_eq!(unique_path(dir.path(), "b.zip"), dir.path().join("b.zip"));
    }
}
