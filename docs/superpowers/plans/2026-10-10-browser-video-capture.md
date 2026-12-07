# Tarayıcı Video Yakalama Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eklenti, sayfadaki video isteklerini (mp4/webm/HLS/DASH…) yakalayıp kullanıcıya listeler ve seçileni uygulamaya yt-dlp ile indirtir.

**Architecture:** MV3 service worker `webRequest` ile medya yanıtlarını sınıflandırır (saf mantık `sniffer.js`), sekme başına `storage.session`'da tutar. Popup ve isteğe bağlı yüzen düğme listeyi gösterir; indirme `POST /add-video` ile mevcut `Manager::add_video`'ya gider.

**Tech Stack:** Chrome MV3 (JS ES modules), `node --test` (eklenti testleri), Rust/axum (`src-tauri/src/server.rs`), mevcut yt-dlp+ffmpeg.

**Spec:** `docs/superpowers/specs/2026-10-10-browser-video-capture-design.md`

## Global Constraints

- Sunucu yalnızca `127.0.0.1:38653`; `guard` (eklenti Origin'i) ve JSON içerik türü zorunluluğu `/add-video`'da da geçerli.
- Biçimler: uzantı `m3u8, mpd, mp4, webm, mkv, mov, flv, m4v`; Content-Type `video/*`, `audio/*`, `application/vnd.apple.mpegurl`, `application/x-mpegurl`, `application/dash+xml`.
- Elenenler: HLS/DASH parçaları (`.ts`, `.m4s`, `.aac`), boyutu bilinen ve < 100 KB (102400 bayt) yanıtlar, `blob:`/`data:`.
- Varsayılan kalite `"best"`. DRM kırma yok. Arayüz metinleri Türkçe; mevcut popup renk/stil değişkenleri kullanılır, yeni renk eklenmez.
- Commit mesajlarına Claude atıf satırı eklenmez (kullanıcı tercihi). Proje git deposu değilse commit adımları atlanır.

## Review Focus

- Tek video sitesinde yüzlerce `.ts` parçası: hiçbiri listelenmemeli, yalnızca `.m3u8`.
- Aynı video farklı sorgu parametresiyle tekrar istenir (token yenileme): tek kayıt kalmalı.
- Range ile gelen 206 yanıtlar: `Content-Range` toplam boyutu esas alınmalı (parça boyutu değil), küçük parça diye elenmemeli.
- Uygulama kapalıyken "İndir": hata yutulmamalı, kullanıcıya bildirilmeli.
- Sekme kapanınca/başka sayfaya gidince eski kayıtlar silinmeli (rozet sıfırlanır).

---

### Task 1: `sniffer.js` sınıflandırma ve tekilleştirme

**Files:**
- Create: `extension/sniffer.js`
- Test: `extension/sniffer.test.js`

**Interfaces:**
- Produces: `export function classify(url: string, contentType: string, size: number): 'hls'|'dash'|'file'|null` — `size` bilinmiyorsa `-1`.
- Produces: `export function normalizeKey(url: string): string` — host+path (sorgu hariç).
- Produces: `export function addCapture(list: Capture[], c: Capture): Capture[]` — `Capture = {url, kind, size, tabId, frameUrl, pageTitle, time}`; aynı `normalizeKey` varsa mevcut kaydı günceller (en yeni URL, en büyük size), yoksa ekler; yeni diziyi döndürür.

- [ ] **Step 1: Testleri yaz** (`node:test` + `node:assert`): `classify('https://a/x.m3u8?t=1','',-1)==='hls'`; `.mpd`→`'dash'`; `.mp4` boyut 5_000_000→`'file'`; `.mp4` boyut 50_000→`null`; `.ts`/`.m4s`→`null`; `blob:`/`data:`→`null`; uzantısız URL + `video/mp4`→`'file'`; `application/vnd.apple.mpegurl`→`'hls'`; `application/dash+xml`→`'dash'`; boyut `-1` olan `.mp4` elenmez. `addCapture` aynı yol farklı `?token=` ile iki kez → uzunluk 1; farklı yol → uzunluk 2.
- [ ] **Step 2:** `node --test extension/` → FAIL (modül yok).
- [ ] **Step 3:** `sniffer.js` içinde yukarıdaki üç fonksiyonu yaz. Uzantı kontrolü URL yolu üzerinden (sorgu hariç); parça uzantıları önce elenir; Content-Type küçük harfe çevrilip `;` sonrası atılır.
- [ ] **Step 4:** `node --test extension/` → tüm testler PASS.
- [ ] **Step 5: Commit** `feat(extension): video yakalama sınıflandırıcısı`

### Task 2: `background.js` yakalama, depolama, rozet

**Files:**
- Modify: `extension/manifest.json` (background `"type": "module"`, `permissions`'a `"tabs"`, sürüm `0.3.0`)
- Modify: `extension/background.js`
- Modify: `extension/sniffer.js` (ekle: `export function parseSize(headers: {name:string,value:string}[]): number`)
- Test: `extension/sniffer.test.js`

**Interfaces:**
- Consumes: `classify`, `addCapture` (Task 1).
- Produces (mesaj API): `chrome.runtime.onMessage` — `{type:'captures', tabId}` → `Capture[]`; `{type:'download', capture: Capture}` → `{ok: boolean, error?: string}`.
- Produces: `parseSize(headers)`: `Content-Range` `bytes a-b/TOTAL` varsa TOTAL, yoksa `Content-Length`, yoksa `-1`.

- [ ] **Step 1:** `parseSize` testleri: `Content-Range: bytes 0-99/5000000`→5000000 (Content-Length 100 olsa bile); sadece `Content-Length: 123`→123; başlık yok→-1; başlık adı büyük/küçük harf duyarsız.
- [ ] **Step 2:** `node --test extension/` → FAIL. **Step 3:** `parseSize` yaz. **Step 4:** PASS.
- [ ] **Step 5:** `background.js`: `webRequest.onResponseStarted` (`urls:['<all_urls>']`, `extraInfoSpec:['responseHeaders']`) → `tabId<0` atla; `classify(url, content-type, parseSize(headers))` null değilse sekmenin kayıtlarını `storage.session` (`caps:<tabId>`) içinde `addCapture` ile güncelle. `frameUrl` = `details.documentUrl || details.initiator`; `pageTitle` = `chrome.tabs.get` başlığı. Rozet = kayıt sayısı (`setBadgeText({tabId})`).
- [ ] **Step 6:** `tabs.onRemoved` ve `tabs.onUpdated` (`changeInfo.url` değişince, üst çerçeve) kayıtları siler, rozeti sıfırlar.
- [ ] **Step 7:** `{type:'download'}` işleyicisi: `appRunning()` false → `flagAppClosed()` + `{ok:false, error:'Uygulama açık değil'}`; aksi halde `POST /add-video` gövdesi `{url, title: pageTitle, referrer: frameUrl||tab.url, cookie: await cookieHeader(url), userAgent: navigator.userAgent, quality:'best'}`; yanıt `ok` → `{ok:true}`, değilse `{ok:false, error}`.
- [ ] **Step 8: Elle doğrula:** `chrome://extensions` → eklentiyi yeniden yükle, mp4 içeren sayfa aç, rozet sayısı artıyor; sekmeyi kapat/yönlendir, rozet siliniyor; konsolda hata yok.
- [ ] **Step 9: Commit** `feat(extension): ağdan video yakalama ve rozet`

### Task 3: `/add-video` sunucu ucu

**Files:**
- Modify: `src-tauri/src/server.rs` (+ `#[cfg(test)] mod tests`)

**Interfaces:**
- Produces: `fn build_headers(referrer: Option<String>, user_agent: Option<String>, cookie: Option<String>) -> Vec<(String, String)>` — `add()` ile aynı sıra ve boş değer filtreleme; `add()` de bunu kullanacak şekilde düzenlenir.
- Produces: `POST /add-video`, gövde `AddVideoBody {url, title: Option<String>, referrer, user_agent, cookie, quality: Option<String>}` (camelCase). Başarı 200, `add_video` hatası 400 + mesaj.

- [ ] **Step 1: Testleri yaz:** `build_headers(Some("r"),Some("ua"),Some("c"))` → `[("Referer","r"),("User-Agent","ua"),("Cookie","c")]`; boş string ve `None` atlanır; `AddVideoBody` JSON `{"url":"https://x/a.m3u8","userAgent":"u"}` ayrıştırılır (`title`/`quality` None).
- [ ] **Step 2:** `cargo test --manifest-path src-tauri/Cargo.toml server` → FAIL.
- [ ] **Step 3:** `build_headers`'ı çıkar, `add()`'i ona bağla; `add_video` handler'ı yaz: `guard`, `m.add_video(url, quality.unwrap_or("best"), title.unwrap_or_default(), headers)`; rotayı `.route("/add-video", post(add_video))` ile ekle.
- [ ] **Step 4:** aynı komut → PASS; `cargo build --manifest-path src-tauri/Cargo.toml` hatasız.
- [ ] **Step 5: Commit** `feat: /add-video ucu`

### Task 4: Popup'ta yakalananlar listesi

**Files:**
- Modify: `extension/popup.html`, `extension/popup.js`

**Interfaces:**
- Consumes: `{type:'captures', tabId}` ve `{type:'download', capture}` mesajları (Task 2).

- [ ] **Step 1:** `popup.html`'e mevcut `.card`/`h2`/`ul` stilleriyle "Bu sayfadaki videolar" kartı ekle (`#videos` listesi, `#novideo` boş mesajı: "Bu sayfada video bulunamadı. Videoyu oynatmayı deneyin.").
- [ ] **Step 2:** `popup.js`: aktif sekmeyi `chrome.tabs.query({active:true,currentWindow:true})` ile al, `captures` iste; her kayıt için satır: tür etiketi (HLS/DASH/Dosya), boyut (biliniyorsa MB), kısaltılmış ad (başlık ya da URL son parçası), "İndir" düğmesi. Tıklanınca `download` mesajı; `ok` ise düğme "Eklendi ✓" (devre dışı), değilse hata metni satırın altında.
- [ ] **Step 3: Elle doğrula:** uygulama açıkken mp4 sayfasında "İndir" → uygulamada Video türünde indirme görünür; uygulama kapalıyken hata metni çıkar.
- [ ] **Step 4: Commit** `feat(extension): popup video listesi`

### Task 5: Yüzen düğme (isteğe bağlı)

**Files:**
- Create: `extension/content.js`
- Modify: `extension/manifest.json` (`content_scripts`: `matches:["<all_urls>"]`, `js:["content.js"]`, `run_at:"document_idle"`), `extension/background.js`, `extension/popup.html`, `extension/popup.js`

**Interfaces:**
- Produces: arka plandan içerik betiğine `{type:'count', n: number}` (`chrome.tabs.sendMessage`); içerik betiği `n>0` ve `floating !== false` iken sağ-altta sabit yuvarlak "⬇" düğmesi gösterir (Shadow DOM, sayfa stilinden yalıtılmış, renk `#5865f2`); tıklayınca arka plana `{type:'openPopup'}` gönderir (`chrome.action.openPopup()`).
- Ayar: `chrome.storage.local.floating` (varsayılan true); popup'ta "Sayfada yüzen düğme" anahtarı (mevcut `.switch`).

- [ ] **Step 1:** `content.js` yaz (yalnızca üst çerçeve; `storage.onChanged` ile ayar canlı uygulanır; `n===0` düğmeyi kaldırır).
- [ ] **Step 2:** `background.js`: sayım değişince `sendMessage` (hata yutulur); `openPopup` işleyicisi.
- [ ] **Step 3:** popup'a anahtarı ekle.
- [ ] **Step 4: Elle doğrula:** video sayfasında köşede düğme belirir; ayardan kapatınca kaybolur; video olmayan sayfada hiç görünmez.
- [ ] **Step 5: Commit** `feat(extension): yüzen indirme düğmesi`

### Task 6: Uçtan uca doğrulama ve belgeler

**Files:**
- Modify: `README.md`, `README.en.md` ("Browser extension" bölümü); gerekirse `src-tauri/src/video.rs` hata metni

- [ ] **Step 1:** Gerçek bir HLS (`.m3u8`) örneği ve iframe'li bir sayfada uçtan uca dene: yakalama → İndir → uygulamada ilerleme → oynatılabilir dosya. Sonucu raporla.
- [ ] **Step 2:** DRM'li/korumalı akışta hata mesajının anlaşılır olduğunu doğrula; gerekirse `video.rs` hata metnine "Korumalı içerik olabilir" ipucunu ekle.
- [ ] **Step 3:** README'lere özelliği ve DRM sınırını yaz. `node --test extension/` ve `cargo test --manifest-path src-tauri/Cargo.toml` çalıştır; hepsi PASS.
- [ ] **Step 4: Commit** `docs: video yakalama`
