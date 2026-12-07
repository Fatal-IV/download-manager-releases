//! yt-dlp ile video/ses indirme. yt-dlp ve ffmpeg ilk kullanımda uygulama veri klasörüne indirilir.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

/// Sabitlenmiş araç sürümleri, adresleri ve SHA-256 özetleri (`scripts/update-tools.mjs` üretir).
const TOOLS_JSON: &str = include_str!("../../tools.json");

#[derive(Deserialize)]
struct Pinned {
    url: Option<String>,
    urls: Option<Vec<String>>,
    sha256: String,
}

#[derive(Deserialize)]
struct Manifest {
    ytdlp: Pinned,
    ffmpeg: Pinned,
}

fn manifest() -> Manifest {
    serde_json::from_str(TOOLS_JSON).expect("tools.json geçersiz")
}

/// yt-dlp'nin aynı anda indirdiği HLS/DASH parça sayısı (`-N`).
pub const CONCURRENT_FRAGMENTS: u32 = 4;
/// Bir ffmpeg kaynağına tanınan en uzun süre; aşılırsa sıradaki kaynağa geçilir.
const FFMPEG_TIMEOUT: Duration = Duration::from_secs(600);
/// Siteler sık değiştiği için yt-dlp bu süreden eskiyse kullanılmadan önce kendini günceller.
const UPDATE_AFTER: Duration = Duration::from_secs(7 * 24 * 3600);

/// Araçların bulunduğu klasör.
#[derive(Clone)]
pub struct Tools {
    pub dir: PathBuf,
}

impl Tools {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("tools") }
    }
    pub fn ytdlp(&self) -> PathBuf {
        self.dir.join("yt-dlp.exe")
    }
    pub fn ffmpeg(&self) -> PathBuf {
        self.dir.join("ffmpeg.exe")
    }
    pub fn ready(&self) -> bool {
        self.ytdlp().is_file() && self.ffmpeg().is_file()
    }
}

/// Konsol penceresi açmadan çalışan bir komut.
fn command(exe: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(exe);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c.kill_on_drop(true);
    c
}

/// URL'yi dosyaya indirir; ilerleme `0..1` olarak bildirilir. İndirilen içeriğin SHA-256 özeti
/// `sha256` ile eşleşmezse dosya silinir ve hata döner; eşleşmeyen dosya asla yerine konmaz.
async fn download_file(
    client: &Client,
    url: &str,
    dest: &Path,
    sha256: &str,
    on_progress: &(dyn Fn(f64) + Send + Sync),
) -> Result<(), String> {
    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("Sunucu {} durum kodu döndürdü", resp.status().as_u16()));
    }
    let total = resp.content_length().unwrap_or(0);
    let tmp = dest.with_extension("tmp");
    let mut file = tokio::fs::File::create(&tmp).await.map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut last = 0.0;
    let streamed: Result<(), String> = async {
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| e.to_string())?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            hasher.update(&chunk);
            done += chunk.len() as u64;
            if total > 0 {
                let p = done as f64 / total as f64;
                if p - last >= 0.01 {
                    last = p;
                    on_progress(p);
                }
            }
        }
        file.flush().await.map_err(|e| e.to_string())
    }
    .await;
    drop(file);
    if let Err(e) = streamed {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(e);
    }
    if !crate::verify::hex(&hasher.finalize()).eq_ignore_ascii_case(sha256) {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err("Doğrulama başarısız: dosya beklenen özetle eşleşmiyor".to_string());
    }
    tokio::fs::rename(&tmp, dest).await.map_err(|e| e.to_string())?;
    on_progress(1.0);
    Ok(())
}

/// Hata mesajlarında hangi kaynağın başarısız olduğunu göstermek için adresin sunucu adı.
fn host_of(url: &str) -> &str {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url)
}

/// Eksik araçları indirir. `on_progress(ad, 0..1)` ile ilerleme bildirilir.
pub async fn ensure(client: &Client, tools: &Tools, on_progress: Box<dyn Fn(&str, f64) + Send + Sync>) -> Result<(), String> {
    tokio::fs::create_dir_all(&tools.dir).await.map_err(|e| e.to_string())?;

    if !tools.ytdlp().is_file() {
        let cb = |p: f64| on_progress("yt-dlp", p);
        let pin = manifest().ytdlp;
        download_file(client, pin.url.as_deref().unwrap_or_default(), &tools.ytdlp(), &pin.sha256, &cb)
            .await
            .map_err(|e| format!("yt-dlp indirilemedi: {e}"))?;
    } else if is_stale(&tools.ytdlp()) {
        // En iyi çaba: güncellenemezse eski sürümle devam edilir.
        let _ = tokio::time::timeout(Duration::from_secs(60), command(tools.ytdlp()).arg("-U").output()).await;
    }

    if !tools.ffmpeg().is_file() {
        let zip = tools.dir.join("ffmpeg.zip");
        let cb = |p: f64| on_progress("ffmpeg", p);
        let mut errors: Vec<String> = Vec::new();
        let mut done = false;
        let pin = manifest().ffmpeg;
        for url in pin.urls.unwrap_or_default() {
            match tokio::time::timeout(FFMPEG_TIMEOUT, download_file(client, &url, &zip, &pin.sha256, &cb)).await {
                Ok(Ok(())) => {
                    done = true;
                    break;
                }
                Ok(Err(e)) => errors.push(format!("{}: {e}", host_of(&url))),
                Err(_) => errors.push(format!("{}: zaman aşımı", host_of(&url))),
            }
        }
        if !done {
            return Err(format!("ffmpeg indirilemedi ({})", errors.join("; ")));
        }
        let unpacked = tools.dir.join("ffmpeg-unpacked");
        let _ = tokio::fs::remove_dir_all(&unpacked).await;
        tokio::fs::create_dir_all(&unpacked).await.map_err(|e| e.to_string())?;
        // Windows 10+ ile gelen tar.exe zip dosyalarını da açar.
        let out = command("tar").arg("-xf").arg(&zip).arg("-C").arg(&unpacked).output().await.map_err(|e| e.to_string())?;
        let exe = find_file(&unpacked, "ffmpeg.exe");
        let result = match (out.status.success(), exe) {
            (true, Some(exe)) => tokio::fs::rename(&exe, tools.ffmpeg()).await.map_err(|e| e.to_string()),
            _ => Err("ffmpeg arşivi açılamadı".to_string()),
        };
        let _ = tokio::fs::remove_dir_all(&unpacked).await;
        let _ = tokio::fs::remove_file(&zip).await;
        result?;
    }
    Ok(())
}

fn is_stale(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age > UPDATE_AFTER)
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_file(&p, name) {
                return Some(found);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

/// Arayüze dönen video özeti.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfo {
    pub title: String,
    pub uploader: Option<String>,
    /// Saniye.
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    /// Sunulan görüntü yükseklikleri, büyükten küçüğe (ör. 1080, 720, 480).
    pub heights: Vec<u32>,
}

pub fn parse_info(json: &str) -> Result<VideoInfo, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Yanıt çözümlenemedi: {e}"))?;
    let title = v["title"].as_str().filter(|t| !t.is_empty()).ok_or("Videonun başlığı alınamadı")?.to_string();
    let mut heights: Vec<u32> = v["formats"]
        .as_array()
        .map(|fs| {
            fs.iter()
                .filter(|f| f["vcodec"].as_str().is_some_and(|c| c != "none"))
                .filter_map(|f| f["height"].as_u64())
                .map(|h| h as u32)
                .collect()
        })
        .unwrap_or_default();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    Ok(VideoInfo {
        title,
        uploader: v["uploader"].as_str().map(str::to_string),
        duration: v["duration"].as_f64(),
        thumbnail: v["thumbnail"].as_str().map(str::to_string),
        heights,
    })
}

fn header_args(headers: &[(String, String)]) -> Vec<String> {
    headers.iter().flat_map(|(k, v)| ["--add-header".to_string(), format!("{k}:{v}")]).collect()
}

/// Videonun başlığını ve sunulan kalitelerini alır.
pub async fn info(tools: &Tools, url: &str, headers: &[(String, String)]) -> Result<VideoInfo, String> {
    let out = command(tools.ytdlp())
        .args(["-J", "--no-playlist", "--no-warnings"])
        .args(header_args(headers))
        .arg("--")
        .arg(url)
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(last_error(&String::from_utf8_lossy(&out.stderr)));
    }
    parse_info(&String::from_utf8_lossy(&out.stdout))
}

/// `quality`: "best", bir yükseklik ("1080", "720", ...) ya da "audio".
pub fn format_args(quality: &str) -> Vec<String> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect();
    match quality {
        "audio" => s(&["-f", "ba/b", "-x", "--audio-format", "mp3"]),
        h if h.parse::<u32>().is_ok() => {
            vec!["-f".into(), format!("bv*[height<={h}]+ba/b[height<={h}]/b"), "--merge-output-format".into(), "mp4".into()]
        }
        _ => s(&["-f", "bv*+ba/b", "--merge-output-format", "mp4"]),
    }
}

/// Çıktı dosya adı şablonu. Düz akış adreslerinde (`master.txt`, `index.m3u8`) yt-dlp başlığı "master" gibi
/// anlamsız çıktığı için sayfa başlığı kullanılır; bilinen sitelerde yt-dlp'nin kendi başlığı kalır.
fn output_template(url: &str, name: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    let bare = [".m3u8", ".mpd", ".txt"].iter().any(|e| path.ends_with(e));
    if bare && !name.trim().is_empty() {
        format!("{} [%(id)s].%(ext)s", name.trim().replace('%', "%%"))
    } else {
        "%(title).150B [%(id)s].%(ext)s".to_string()
    }
}

/// yt-dlp'nin ilerleme dışındaki satırlarından çıkardığımız sunucu/akış bilgisi.
#[derive(Debug, PartialEq)]
pub enum Note {
    /// Sunucu HTTP 429 (çok fazla istek) döndürdü; yt-dlp bekleyip yeniden deniyor.
    Throttled,
    /// İndirilecek akış sayısı (görüntü + ses ayrıysa 2).
    Streams(u32),
    /// Yeni bir akışın indirilmesi başladı.
    StreamStarted,
}

pub fn parse_note(line: &str) -> Option<Note> {
    let l = line.trim();
    if l.starts_with("[download] Got error:") && l.contains("HTTP Error 429") {
        return Some(Note::Throttled);
    }
    if let Some(rest) = l.strip_prefix("[info] ").and_then(|r| r.split_once("Downloading ")).map(|(_, r)| r) {
        // "1 format(s): 2983+group_closedual-Turkish"
        if let Some((_, ids)) = rest.split_once("format(s):") {
            return Some(Note::Streams(ids.trim().split('+').count() as u32));
        }
    }
    l.starts_with("[download] Destination:").then_some(Note::StreamStarted)
}

/// yt-dlp'nin ilerleme satırı: `DMP|inen|toplam|tahmini toplam|hız`.
#[derive(Debug, PartialEq)]
pub struct Progress {
    pub downloaded: u64,
    pub total: u64,
    pub speed: f64,
    /// HLS/DASH akışlarında (şu anki parça, toplam parça); parçasız indirmede `None`.
    pub fragments: Option<(u64, u64)>,
}

pub fn parse_progress(line: &str) -> Option<Progress> {
    let rest = line.trim().strip_prefix("DMP|")?;
    let f: Vec<&str> = rest.split('|').collect();
    if f.len() < 4 {
        return None;
    }
    let num = |s: &str| s.trim().parse::<f64>().ok();
    Some(Progress {
        downloaded: num(f[0])? as u64,
        total: num(f[1]).or_else(|| num(f[2])).unwrap_or(0.0) as u64,
        speed: num(f[3]).unwrap_or(0.0),
        fragments: match (f.get(4).and_then(|v| num(v)), f.get(5).and_then(|v| num(v))) {
            (Some(i), Some(n)) if n > 0.0 => Some((i as u64, n as u64)),
            _ => None,
        },
    })
}

/// stderr'den kullanıcıya gösterilecek son "ERROR:" satırını çıkarır.
fn last_error(stderr: &str) -> String {
    stderr
        .lines()
        .rev()
        .find(|l| l.contains("ERROR:"))
        .or_else(|| stderr.lines().rev().find(|l| !l.trim().is_empty()))
        .map(|l| l.trim().trim_start_matches("ERROR:").trim().to_string())
        .unwrap_or_else(|| "yt-dlp başarısız oldu".to_string())
}

pub enum RunOutcome {
    Done(PathBuf),
    Cancelled,
    Failed(String),
}

pub struct RunSpec<'a> {
    pub tools: &'a Tools,
    pub url: &'a str,
    /// Kullanıcının/sayfanın verdiği ad (dosya adı ipucu); boş olabilir.
    pub name: &'a str,
    pub dest_dir: &'a Path,
    pub quality: &'a str,
    pub headers: &'a [(String, String)],
    /// KB/sn; 0 = sınırsız.
    pub limit_kbps: u32,
}

/// Videoyu indirir. İptalde süreç ağacı öldürülür; yt-dlp bir sonraki çalıştırmada `.part` dosyasından sürdürür.
pub async fn run(
    spec: RunSpec<'_>,
    cancel: CancellationToken,
    on_progress: impl Fn(Progress),
    on_note: impl Fn(Note),
) -> RunOutcome {
    let mut cmd = command(spec.tools.ytdlp());
    cmd.args(["--no-playlist", "--no-warnings", "--newline", "--no-colors", "--progress", "--no-simulate"])
        .args(["--progress-template", "download:DMP|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.fragment_index)s|%(progress.fragment_count)s"])
        .args(["--print", "after_move:DMF|%(filepath)s"])
        .args(["-N", &CONCURRENT_FRAGMENTS.to_string(), "--ffmpeg-location"])
        .arg(&spec.tools.dir)
        .arg("-P")
        .arg(spec.dest_dir)
        .args(["-o", &output_template(spec.url, spec.name)])
        // Sunucu 429 ile hız sınırı koyduğunda üstel bekleyip yeniden dene; parçayı sessizce atlama
        // (atlanırsa film bozuk çıkar), bunun yerine hata ver ve `.ytdl` kaydından sürdürülebilsin.
        .args(["--fragment-retries", "30", "--retry-sleep", "fragment:exp=1:30", "--abort-on-unavailable-fragments"])
        .args(format_args(spec.quality))
        .args(header_args(spec.headers));
    if spec.limit_kbps > 0 {
        cmd.arg("--limit-rate").arg(format!("{}K", spec.limit_kbps));
    }
    cmd.arg("--").arg(spec.url).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return RunOutcome::Failed(format!("yt-dlp başlatılamadı: {e}")),
    };
    let pid = child.id();
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout")).lines();
    let stderr = child.stderr.take().expect("stderr");
    let err_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        let mut all = String::new();
        while let Ok(Some(l)) = lines.next_line().await {
            all.push_str(&l);
            all.push('\n');
        }
        all
    });

    let mut final_path: Option<PathBuf> = None;
    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                kill_tree(pid).await;
                let _ = child.wait().await;
                return RunOutcome::Cancelled;
            }
            line = stdout.next_line() => match line {
                Ok(Some(l)) => {
                    if let Some(p) = parse_progress(&l) {
                        on_progress(p);
                    } else if let Some(n) = parse_note(&l) {
                        on_note(n);
                    } else if let Some(path) = l.trim().strip_prefix("DMF|") {
                        final_path = Some(PathBuf::from(path));
                    }
                }
                _ => break,
            }
        }
    }
    let status = child.wait().await;
    let stderr = err_task.await.unwrap_or_default();
    match (status, final_path) {
        (Ok(s), Some(p)) if s.success() => RunOutcome::Done(p),
        (Ok(s), None) if s.success() => RunOutcome::Failed("yt-dlp dosya yolunu bildirmedi".into()),
        _ => RunOutcome::Failed(last_error(&stderr)),
    }
}

/// yt-dlp.exe (PyInstaller) bir alt süreç başlatır; ikisini birden sonlandırmak için ağacı öldürürüz.
async fn kill_tree(pid: Option<u32>) {
    if let Some(pid) = pid {
        let _ = command("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).output().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ytdlp_notes_for_server_details() {
        assert_eq!(
            parse_note("[download] Got error: HTTP Error 429: Too Many Requests. Retrying fragment 109 (10/10)..."),
            Some(Note::Throttled)
        );
        assert_eq!(parse_note("[download] Got error: HTTP Error 429: Too Many Requests. Retrying (1/10)..."), Some(Note::Throttled));
        // Başka hatalar hız sınırı sayılmaz.
        assert_eq!(parse_note("[download] Got error: HTTP Error 500: Server Error. Retrying (1/10)..."), None);
        assert_eq!(parse_note("[info] master: Downloading 1 format(s): 2983+group_closedual-Turkish"), Some(Note::Streams(2)));
        assert_eq!(parse_note("[info] x: Downloading 1 format(s): 22"), Some(Note::Streams(1)));
        assert_eq!(parse_note(r"[download] Destination: C:\master [master].f2983.mp4"), Some(Note::StreamStarted));
        assert_eq!(parse_note("[download]  50.0% of 10MiB"), None);
    }

    #[test]
    fn bare_stream_urls_use_page_title_as_file_name() {
        assert_eq!(output_template("https://cdn/x/txt/master.txt", "Film Adı"), "Film Adı [%(id)s].%(ext)s");
        assert_eq!(output_template("https://cdn/a/index.m3u8?t=1", "Film"), "Film [%(id)s].%(ext)s");
        // Boş başlık ya da bilinen site: yt-dlp'nin kendi başlığı.
        assert_eq!(output_template("https://cdn/x/master.m3u8", ""), "%(title).150B [%(id)s].%(ext)s");
        assert_eq!(output_template("https://www.youtube.com/watch?v=1", "Film"), "%(title).150B [%(id)s].%(ext)s");
    }

    #[test]
    fn host_of_extracts_server_name() {
        assert_eq!(host_of("https://github.com/a/b.zip"), "github.com");
        assert_eq!(host_of("nonsense"), "nonsense");
    }

    #[test]
    fn pinned_tools_manifest_is_complete() {
        let m = manifest();
        for sha in [&m.ytdlp.sha256, &m.ffmpeg.sha256] {
            assert_eq!(sha.len(), 64);
            assert!(sha.chars().all(|c| c.is_ascii_hexdigit()));
        }
        assert!(m.ytdlp.url.unwrap().starts_with("https://"));
        assert!(m.ffmpeg.urls.unwrap().iter().all(|u| u.starts_with("https://")));
    }

    /// Yerel bir sunucudan `body` içeriğini döndürüp `download_file`'ı verilen özetle çalıştırır.
    async fn serve_and_download(body: &'static [u8], sha256: &str, name: &str) -> (Result<(), String>, PathBuf) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = tokio::io::AsyncReadExt::read(&mut sock, &mut buf).await;
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            sock.write_all(head.as_bytes()).await.unwrap();
            sock.write_all(body).await.unwrap();
        });
        let dest = std::env::temp_dir().join(name);
        let _ = std::fs::remove_file(&dest);
        let r = download_file(&Client::new(), &format!("http://127.0.0.1:{port}/x"), &dest, sha256, &|_| {}).await;
        (r, dest)
    }

    #[tokio::test]
    async fn download_with_matching_sha256_is_kept() {
        // "abc" için bilinen SHA-256.
        let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let (r, dest) = serve_and_download(b"abc", sha, "dm-verify-ok.bin").await;
        assert_eq!(r, Ok(()));
        assert_eq!(std::fs::read(&dest).unwrap(), b"abc");
        let _ = std::fs::remove_file(&dest);
    }

    #[tokio::test]
    async fn download_with_wrong_sha256_is_rejected_and_removed() {
        let (r, dest) = serve_and_download(b"abc", &"0".repeat(64), "dm-verify-bad.bin").await;
        assert!(r.unwrap_err().contains("Doğrulama başarısız"));
        assert!(!dest.exists(), "doğrulanmayan dosya yerine konmamalı");
        assert!(!dest.with_extension("tmp").exists(), "geçici dosya silinmeli");
    }

    #[test]
    fn parses_fragment_position_for_segmented_streams() {
        let p = parse_progress("DMP|10|NA|2000|NA|312|1500").unwrap();
        assert_eq!(p.fragments, Some((312, 1500)));
        // Parçasız (tek dosya) indirmede yt-dlp "NA" yazar.
        assert_eq!(parse_progress("DMP|10|NA|2000|NA|NA|NA").unwrap().fragments, None);
        // Sıra bilinip toplam bilinmiyorsa gösterilmez.
        assert_eq!(parse_progress("DMP|10|NA|2000|NA|5|NA").unwrap().fragments, None);
    }

    #[test]
    fn parses_progress_lines() {
        assert_eq!(
            parse_progress("DMP|1024|4096|NA|512.5"),
            Some(Progress { downloaded: 1024, total: 4096, speed: 512.5, fragments: None })
        );
        // Kesin toplam yoksa tahmini toplam kullanılır; hız bilinmiyorsa 0.
        assert_eq!(parse_progress("DMP|10|NA|2000|NA"), Some(Progress { downloaded: 10, total: 2000, speed: 0.0, fragments: None }));
        assert_eq!(parse_progress("[download] 50%"), None);
        assert_eq!(parse_progress("DMP|NA|1|1|1"), None);
    }

    #[test]
    fn parses_video_info_and_heights() {
        let json = r#"{"title":"Me at the zoo","uploader":"jawed","duration":19.0,"thumbnail":"http://x/t.jpg",
            "formats":[{"vcodec":"avc1","height":144},{"vcodec":"avc1","height":720},{"vcodec":"none","height":null},
                       {"vcodec":"vp9","height":720},{"vcodec":"avc1","height":360}]}"#;
        let i = parse_info(json).unwrap();
        assert_eq!(i.title, "Me at the zoo");
        assert_eq!(i.heights, vec![720, 360, 144]);
        assert!(parse_info("{}").is_err());
        assert!(parse_info("bozuk").is_err());
    }

    #[test]
    fn quality_maps_to_format_selectors() {
        assert!(format_args("best").contains(&"bv*+ba/b".to_string()));
        assert!(format_args("720").contains(&"bv*[height<=720]+ba/b[height<=720]/b".to_string()));
        let audio = format_args("audio");
        assert!(audio.contains(&"-x".to_string()) && audio.contains(&"mp3".to_string()));
    }

    #[test]
    fn extracts_last_error_line() {
        let err = "WARNING: x\nERROR: [youtube] abc: Video unavailable\n";
        assert_eq!(last_error(err), "[youtube] abc: Video unavailable");
        assert_eq!(last_error(""), "yt-dlp başarısız oldu");
    }

    /// Gerçek ağ ve yt-dlp gerektirir: `cargo test --lib real_video -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn real_video_download() {
        let dir = std::env::temp_dir().join("dm-video-real");
        let _ = std::fs::remove_dir_all(&dir);
        let tools = Tools::new(&dir);
        let client = Client::new();
        ensure(&client, &tools, Box::new(|_, _| {})).await.unwrap();
        let url = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
        let info = info(&tools, url, &[]).await.unwrap();
        assert_eq!(info.title, "Me at the zoo");
        let out = run(
            RunSpec { tools: &tools, url, name: "", dest_dir: &dir.join("out"), quality: "360", headers: &[], limit_kbps: 0 },
            CancellationToken::new(),
            |_| {},
            |_| {},
        )
        .await;
        match out {
            RunOutcome::Done(p) => assert!(std::fs::metadata(p).unwrap().len() > 10_000),
            RunOutcome::Failed(e) => panic!("{e}"),
            RunOutcome::Cancelled => panic!("iptal edildi"),
        }
    }
}
