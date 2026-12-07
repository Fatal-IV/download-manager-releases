# Tarayıcı video yakalama (IDM tarzı) — tasarım

## Amaç
Kullanıcı bir sayfada video oynarken eklenti medya isteklerini yakalar ve "İndir" seçeneği sunar.
Yavaş internetli kullanıcılar videoyu indirip sonra izleyebilir. Tüm bilinen video biçimleri hedeflenir
(mp4/webm/mkv/mov/flv/m4v, HLS `.m3u8`, DASH `.mpd`); özellikle iframe içine gömülü oynatıcılara sahip
dizi/film siteleri. Resmî sitelere kısıtlama konmaz. DRM (Widevine vb.) kapsam dışıdır; standart AES-128 HLS çalışır.

## Mevcut altyapı (değişmez)
- `extension/` (MV3): `/ping`, `/add` ile `127.0.0.1:38653` sunucusuna konuşur.
- `manager.add_video(url, quality, title, headers)`: yt-dlp + ffmpeg ile indirir (HLS/DASH/doğrudan dosya).
- `server.rs`: `guard` yalnızca eklenti kaynaklarını kabul eder.

## Yaklaşım
`webRequest` ile ağ dinleme (sayfaya enjeksiyon yok; iframe'ler otomatik kapsanır).
`<video>`/`blob:` taraması elendi: blob indirilemez, karmaşıklık/uyumsuzluk riski yüksek.

## Bileşenler

### 1. `extension/sniffer.js` (saf mantık, test edilebilir)
- `classify(url, contentType, size)` → `{kind: 'hls'|'dash'|'file'|null}`.
  - Uzantı: m3u8, mpd, mp4, webm, mkv, mov, flv, m4v. Content-Type: `video/*`, `audio/*`,
    `application/vnd.apple.mpegurl`, `application/x-mpegurl`, `application/dash+xml`.
  - Elenir: HLS/DASH parçaları (`.ts`, `.m4s`, `.aac` parça yolları), boyutu bilinen ve < 100 KB dosyalar,
    `blob:`/`data:` adresleri.
- `dedupe`: aynı URL (sorgu parametreleri dahil) tek kayıt. HLS'te master liste tercih edilir.

### 2. `extension/background.js`
- `webRequest.onResponseStarted` (+ `responseHeaders`) ile yakalar; kayıt: `{url, kind, size, tabId, frameUrl, pageTitle, time}`.
- Sekme başına `chrome.storage.session`'da tutulur; sekme kapanınca/yönlenince temizlenir. Rozet = sayısı.
- Referer: iframe kaynağı (`frameUrl`), yoksa sayfa URL'si. Çerez: `chrome.cookies`. UA: tarayıcınki.
- İndir: `POST /add-video`.

### 3. Sunum
- `popup`: yakalananlar listesi (başlık, tür, boyut, "İndir"). Mevcut ayarlarla aynı stil.
- `content.js` yüzen "⬇" düğmesi: yalnızca o sekmede yakalama varsa görünür; ayarda aç/kapa (varsayılan açık).
  Tıklayınca popup'taki liste küçük panel olarak açılır.

### 4. `server.rs` — `/add-video`
- Gövde: `{url, title, referrer, cookie, userAgent, quality}`; `guard` ve JSON içerik türü zorunluluğu aynen.
- Başlıkları `add()` ile aynı şekilde kurar, `manager.add_video(url, quality|"best", title, headers)` çağırır.
- Hata: geçersiz URL → 400.

### 5. Kalite seçimi
İlk sürüm: varsayılan "en iyi". Popup'ta "Kaliteler…" seçeneği mevcut `video_info` komutunu kullanabilir;
yoksa sonraki sürüme bırakılır (YAGNI).

## Hata durumları
- Uygulama kapalı → mevcut `flagAppClosed` rozeti.
- DRM/korumalı akış → yt-dlp hatası, indirme satırında "Korumalı içerik olabilir" mesajı.
- yt-dlp/ffmpeg yok → mevcut ilk kullanım kurulumu.

## Test
- `sniffer.js` birim testleri (sınıflandırma, süzme, tekilleştirme).
- Rust: `/add-video` gövde ayrıştırma ve başlık kurma testi.
- Elle: gerçek bir HLS örneği ve iframe'li bir sayfa ile uçtan uca.

## Kapsam dışı
DRM kırma, blob tabanlı MSE yakalama, Firefox paketi, çoklu dil.
