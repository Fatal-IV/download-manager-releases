# Bildirim Sistemi Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Uygulama içi toast, kalıcı geçmiş, çan simgesi, okundu/silme eylemleri, türe göre ayar ve bildirimden indirmeye gitme özelliklerini eklemek.

**Architecture:** Rust `Manager` bildirimleri üretir, SQLite `notifications` tablosuna yazar (son 100) ve `Event::Notify` ile arayüze yollar. Bildirim saklama/oluşturma mantığı yeni `notifications.rs` modülünde, `Manager` yalnızca tetikler. Arayüz zustand deposunda bildirim ve toast durumunu tutar; `NotificationPanel`, `Toasts` ve Dock'taki çan bunu gösterir.

**Tech Stack:** Rust (rusqlite, serde, Tauri 2), React + TypeScript + zustand + Tailwind, lucide-react.

**Spec:** `docs/superpowers/specs/2026-10-01-bildirim-sistemi-design.md`

**Not:** Proje klasörü git deposu değil; commit adımı yoktur. Her görev, doğrulama komutları yeşil olunca biter. Rust komutları `src-tauri` klasöründen, arayüz komutları proje kökünden çalıştırılır.

## Global Constraints

- Geçmiş sınırı: en çok **100** bildirim; her eklemeden sonra eskiler silinir.
- `verify_fail` ve `scan_threat` ayarlarla **kapatılamaz**; diğer türler beş gruptan biriyle kapanır: `downloadComplete`, `downloadFailed`, `hash`, `verify`, `scan`. Hepsi varsayılan **açık**; eski kayıtlı ayarlar da açık sayılır.
- Toast: sağ altta en çok **3** adet; `info` ve `success` **6 sn** sonra kaybolur, `danger` kapatılana kadar kalır; üzerine gelince süre durur.
- Renkler yalnızca mevcut `accent` (info), `ok` (success), `bad` (danger), `mute`. Yeni renk eklenmez.
- Çan rozeti: 1–9 sayı, 10 ve üstü "9+", 0 iken rozet yok.
- `scan_threat` olup ana pencere görünür değilse ek olarak Windows bildirimi gider. Mevcut "İndirme tamamlandı" Windows bildirimi ve `notifyOnComplete` ayarı değişmez.
- Türkçe metinler (başlıklar): `download_complete` "İndirme tamamlandı", `download_failed` "İndirme başarısız", `hash` "SHA-256 hesaplandı", `verify_ok` "Özet doğrulandı", `verify_fail` "Özet uyuşmuyor", `scan_clean` "Virüs taraması temiz", `scan_error` "Virüs taraması yapılamadı", `scan_threat` "Tehdit bulundu".
- Gövde: çoğu tür için dosya adı; `hash` için `"{dosya}\n{64 karakter özet}"`; `scan_threat` için `"{dosya} — Dosyayı açma."`; `download_failed` için `"{dosya}: {hata}"`; `scan_error` için `"{dosya}: {hata}"`.
- Arayüzde bildirim tipi adı `AppNotification` (tarayıcının `Notification` türüyle çakışmasın).

## Review Focus

- **Eski ayar JSON'u** (`notifyKinds` yok) → tüm gruplar açık yüklenir (Görev 1 testi).
- **Aynı indirme için çok sayıda bildirim** (ör. 150 üretim) → yalnız son 100 kalır, en yeni üstte (Görev 1 testi).
- **Var olmayan `id` ile okundu/silme** → hata vermeden hiçbir şey yapmaz (Görev 1 testi).
- **Çok uzun dosya adı/hata metni** toast ve panelde taşmadan kırılır (Görev 5 ve 6 elle denetim adımı).
- **Silinmiş indirmenin bildirimine tıklama** → çökmez, "İndirme artık yok" gösterir, yalnız okundu işaretler (Görev 7 elle denetim adımı).

---

## Dosya yapısı

| Dosya | Sorumluluk |
|---|---|
| `src-tauri/src/notifications.rs` (yeni) | Bildirim türleri, ayar grubu eşlemesi, başlık/gövde üretimi, SQLite ekle/listele/okundu/sil/temizle |
| `src-tauri/src/manager.rs` | `Settings.notify_kinds`, `Event::Notify`, `Manager::notify` ve tetik noktaları |
| `src-tauri/src/commands.rs`, `lib.rs` | 5 yeni komut, olay köprüsü, tehditte Windows bildirimi |
| `src/types.ts`, `lib/api.ts`, `lib/tauriApi.ts`, `lib/mockApi.ts` | Tipler ve API yüzeyi |
| `src/store.ts` | Bildirim, toast, panel ve odak durumu |
| `src/components/NotificationPanel.tsx` (yeni), `Toasts.tsx` (yeni) | Geçmiş paneli ve toast yığını |
| `src/components/Dock.tsx`, `App.tsx`, `DownloadRow.tsx`, `SettingsDialog.tsx` | Çan, odaklanma, satır vurgusu, ayar bölümü |

---

### Görev 1: Bildirim saklama modülü ve ayar grupları

**Files:**
- Create: `src-tauri/src/notifications.rs` (içinde `#[cfg(test)] mod tests`)
- Modify: `src-tauri/src/lib.rs` (`pub mod notifications;`), `src-tauri/src/manager.rs` (`Settings`)

**Interfaces:**
- Produces (`notifications.rs`):
  - `pub enum Kind { DownloadComplete, DownloadFailed, Hash, VerifyOk, VerifyFail, ScanClean, ScanError, ScanThreat }` ile `fn as_str(self) -> &'static str` (spec'teki snake_case adlar), `fn level(self) -> &'static str` (`"info"|"success"|"danger"`), `fn is_critical(self) -> bool` (yalnız `VerifyFail`, `ScanThreat`).
  - `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)] #[serde(rename_all = "camelCase")] pub struct NotifyKinds { pub download_complete: bool, pub download_failed: bool, pub hash: bool, pub verify: bool, pub scan: bool }` — `Default` hepsi `true`; `pub fn allows(&self, kind: Kind) -> bool` (kritikse her zaman `true`).
  - `#[derive(Serialize, Clone, Debug)] #[serde(rename_all = "camelCase")] pub struct NotificationDto { pub id: i64, pub kind: String, pub level: String, pub title: String, pub body: String, pub download_id: Option<String>, pub created_at: i64, pub read: bool }`
  - `pub const MAX_KEPT: i64 = 100;`
  - `pub fn compose(kind: Kind, filename: &str, detail: Option<&str>) -> (String, String)` (başlık, gövde; Global Constraints'teki metinler).
  - `pub fn init(db: &Connection) -> rusqlite::Result<()>`, `pub fn insert(db: &Connection, kind: Kind, title: &str, body: &str, download_id: Option<&str>) -> rusqlite::Result<NotificationDto>` (ekler, sonra `MAX_KEPT` ötesini siler), `pub fn list(db: &Connection) -> Vec<NotificationDto>` (en yeni üstte), `pub fn mark_read(db, id: i64)`, `pub fn mark_all_read(db)`, `pub fn delete(db, id: i64)`, `pub fn clear(db)`.
- Produces (`manager.rs`): `Settings.notify_kinds: NotifyKinds` (`Default`'ta hepsi açık).

- [ ] **Step 1: Failing testleri yaz** (`notifications.rs` `tests` modülü, bellek içi `Connection::open_in_memory()`):
  - `insert_then_list_returns_newest_first`: iki kayıt ekle; `list` ilk elemanı sonuncu; `read == false`.
  - `keeps_only_the_latest_100`: 150 kayıt ekle; `list().len() == 100`, en üstte 150. kayıt, en altta 51. kayıt.
  - `mark_read_and_mark_all_read`: üç kayıttan birini `mark_read` → yalnız o `read`; `mark_all_read` → hepsi `read`.
  - `delete_and_clear`: `delete(id)` bir kaydı siler; `clear` hepsini; var olmayan `id` ile `mark_read`/`delete` panik/hata vermez ve liste değişmez.
  - `critical_kinds_ignore_group_switches`: tüm gruplar `false` olan `NotifyKinds` ile `allows(Kind::VerifyFail)` ve `allows(Kind::ScanThreat)` `true`; `allows(Kind::Hash)`, `allows(Kind::ScanClean)`, `allows(Kind::DownloadFailed)` `false`.
  - `old_settings_json_enables_all_groups` (`manager.rs` testlerinde): `serde_json::from_str::<Settings>(r#"{"connections":4}"#)` → `notify_kinds == NotifyKinds::default()` ve hepsi `true`.
  - `compose_uses_spec_texts`: `compose(Kind::Hash, "a.zip", Some("abc"))` → başlık "SHA-256 hesaplandı", gövde `"a.zip\nabc"`; `compose(Kind::ScanThreat, "a.zip", None)` gövde `"a.zip — Dosyayı açma."`; `compose(Kind::DownloadFailed, "a.zip", Some("403"))` gövde `"a.zip: 403"`.
- [ ] **Step 2:** `cargo test --lib notifications` ve `cargo test --lib old_settings_json` → derleme/atama hatası ya da başarısız (modül yok). Beklenen: FAIL.
- [ ] **Step 3:** `notifications.rs` modülünü yukarıdaki imzalarla yaz; tabloyu spec'teki şemayla `CREATE TABLE IF NOT EXISTS` ile oluştur; `insert` içinde budama: `DELETE FROM notifications WHERE id NOT IN (SELECT id FROM notifications ORDER BY id DESC LIMIT ?)`. `Settings`'e `pub notify_kinds: NotifyKinds` ekle (`Default`'ta `NotifyKinds::default()`), `lib.rs`'e `pub mod notifications;` ekle.
- [ ] **Step 4:** `cargo test --lib notifications` ve `cargo test --lib old_settings_json` → hepsi PASS.

---

### Görev 2: `Manager` entegrasyonu ve tetik noktaları

**Files:**
- Modify: `src-tauri/src/manager.rs` (`Manager::new`, `Event`, `finish`, `finish_failed`, video `RunOutcome` kolları, `hash_now`, `scan_now`, `tests`)

**Interfaces:**
- Consumes: Görev 1'in `notifications::{init, insert, list, mark_read, mark_all_read, delete, clear, compose, Kind, NotificationDto}` ve `Settings.notify_kinds`.
- Produces:
  - `Event::Notify(NotificationDto)` (mevcut `Event` enum'una yeni kol).
  - `impl Manager`: `fn notify(&self, kind: Kind, download_id: Option<&str>, filename: &str, detail: Option<&str>)` (özel); `pub fn list_notifications(&self) -> Vec<NotificationDto>`; `pub fn mark_notification_read(&self, id: i64)`; `pub fn mark_all_notifications_read(&self)`; `pub fn delete_notification(&self, id: i64)`; `pub fn clear_notifications(&self)`.
  - `fn record_scan_result(&self, id: &str, verdict: &str, error: Option<String>)` (özel; `scan_now`'ın sonuç kaydı + bildirimi, doğrudan test edilebilsin diye ayrılır; `verdict` `"clean"|"threat"|"error"`).

- [ ] **Step 1: Failing testleri yaz** (`manager::tests`; mevcut `expected_sha256_is_verified_after_download` desenini ve `wait_for` yardımcısını kullan; `Manager::new(dir.join("t.db"), dir.clone(), Arc::new(|_| {}))`):
  - `completed_and_failed_downloads_create_notifications`: test sunucusundan indir → `list_notifications()` içinde `kind == "download_complete"`, `download_id` indirmenin `id`'si. `Cfg { status_override: Some(403), .. }` sunucusundan indir → `download_failed` (`level == "danger"`).
  - `hash_and_verification_create_notifications`: `expected_sha256` doğru → `hash` ve `verify_ok`; yanlış özet → `hash` ve `verify_fail`; beklenen özet yokken `m.hash(id)` → yalnız `hash`.
  - `scan_result_creates_notification`: tamamlanmış indirme için `m.record_scan_result(&id, "threat", None)` → `scan_threat` (`danger`); `"clean"` → `scan_clean`; `"error"` + `Some("x")` → `scan_error`, gövde "…: x" ile biter.
  - `disabled_groups_suppress_notifications_but_not_critical`: `set_settings` ile `notify_kinds` içinde `hash`, `verify`, `scan`, `download_complete`, `download_failed` `false` → tamamlanan indirme ve elle hash hiçbir bildirim üretmez; ardından `record_scan_result(.., "threat", None)` ve yanlış beklenen özetli indirme yine `scan_threat` / `verify_fail` üretir.
  - `notification_history_survives_restart`: bir bildirim üret, `mark_notification_read`; aynı `t.db` ile yeni `Manager::new` → `list_notifications()` aynı kaydı `read == true` ile döndürür.
  - `notify_event_is_emitted`: `emit` olarak olayları bir `Arc<Mutex<Vec<…>>>`'ye yazan kapanış ver (`Event` `Clone` değilse yalnız `Notify` kollarının `kind` alanını kaydet); indirme sonrası `"download_complete"` görülür.
- [ ] **Step 2:** `cargo test --lib manager::tests` → yeni testler FAIL (metotlar yok).
- [ ] **Step 3:** `Manager::new` içinde `notifications::init(&db)` çağır. `notify` içinde `settings().notify_kinds.allows(kind)` kontrolü, `notifications::compose`, `insert`, ardından `(self.0.emit)(Event::Notify(dto))`; DB hatası olayı engellemez (dto üretilemezse sessizce çık). Tetikler: `finish` ve video kolundaki `Completed`/`Failed` geçişlerinden sonra, `finish_failed` içinde; `hash_now` içinde özet kaydedildikten sonra `Hash`, `expected_sha256` varsa `VerifyOk`/`VerifyFail`; `scan_now` sonucu `record_scan_result`'a devret. Kullanıcı duraklatması bildirim üretmez. Not: `notify` çağrıları `jobs` kilidi tutulurken değil, kilit bırakıldıktan sonra yapılmalı (kilit sırası; `update_job` zaten olay yolluyor).
- [ ] **Step 4:** `cargo test --lib manager::tests` → hepsi PASS; sonra tam `cargo test` → önceki 53+ test hâlâ yeşil.

---

### Görev 3: Tauri komutları ve olay köprüsü

**Files:**
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: Görev 2'nin `Manager` metotları ve `Event::Notify`.
- Produces: Tauri komutları `list_notifications() -> Vec<NotificationDto>`, `mark_notification_read(id: i64)`, `mark_all_notifications_read()`, `delete_notification(id: i64)`, `clear_notifications()`; arayüze `notification` olayı (yük: `NotificationDto`, camelCase).

- [ ] **Step 1:** `commands.rs`'e 5 komutu `#[tauri::command]` ile ekle (mevcut `hash_download` biçiminde, `m: State<'_, Manager>`); `lib.rs` `invoke_handler` listesine ekle.
- [ ] **Step 2:** `lib.rs` `emit` kapanışındaki `match ev`'ye `Event::Notify(n)` kolu ekle: `handle.emit("notification", n.clone())`. `n.kind == "scan_threat"` ve ana pencere görünür değilse (`get_webview_window("main").is_some_and(|w| !w.is_visible().unwrap_or(false))`) `handle.notification().builder().title(&n.title).body(&n.body).show()`.
- [ ] **Step 3:** `cargo build` → derleme uyarısız; `cargo test` → hepsi PASS (komutlar için ayrı birim test yok; davranış Görev 2'de test edildi).

---

### Görev 4: Arayüz tipleri, API katmanı ve depo

**Files:**
- Modify: `src/types.ts`, `src/lib/tauriApi.ts`, `src/lib/mockApi.ts`, `src/store.ts`

**Interfaces:**
- Produces (`types.ts`): `NotificationKind` (8 snake_case dize birliği), `NotificationLevel = 'info' | 'success' | 'danger'`, `interface AppNotification { id: number; kind: NotificationKind; level: NotificationLevel; title: string; body: string; downloadId: string | null; createdAt: number; read: boolean }`, `interface NotifyKinds { downloadComplete: boolean; downloadFailed: boolean; hash: boolean; verify: boolean; scan: boolean }`, `Settings.notifyKinds: NotifyKinds`; `Api` arayüzüne `listNotifications(): Promise<AppNotification[]>`, `markNotificationRead(id: number): Promise<void>`, `markAllNotificationsRead(): Promise<void>`, `deleteNotification(id: number): Promise<void>`, `clearNotifications(): Promise<void>`, `subscribeNotifications(onNew: (n: AppNotification) => void): () => void`.
- Produces (`store.ts`): `notifications: AppNotification[]` (yeni üstte), `toasts: AppNotification[]` (en çok 3), `panelOpen: boolean`, `focusId: string | null`; eylemler `setPanelOpen(open: boolean)`, `markRead(id: number)`, `markAllRead()`, `removeNotification(id: number)`, `clearNotifications()`, `dismissToast(id: number)`, `openNotification(n: AppNotification)` (okundu işaretler, paneli kapatır, `n.downloadId` varsa `focusDownload`), `focusDownload(id: string)` (`filter` "all", `query` "", `focusId = id`), `clearFocus()`; `unreadCount(state)` türetilmiş seçici (dışa aktarılan yardımcı).

- [ ] **Step 1:** `types.ts`'e tipleri, `Settings.notifyKinds` alanını ve `Api` metotlarını ekle. `store.ts` ve `mockApi.ts` varsayılan ayarlarına `notifyKinds` (hepsi `true`) ekle.
- [ ] **Step 2:** `tauriApi.ts`: beş `invoke` (`list_notifications`, `mark_notification_read` `{ id }`, `mark_all_notifications_read`, `delete_notification` `{ id }`, `clear_notifications`) ve `subscribeNotifications` (`listen<AppNotification>('notification', …)`, `subscribe` ile aynı iptal deseni).
- [ ] **Step 3:** `mockApi.ts`: bellek içi bildirim listesi ve aboneler; `hash()` ve `scan()` (şu an boş) artık ilgili indirme için `hash` / `scan_clean` bildirimi üretip abonelere yollar; `markNotificationRead` vb. bellekte günceller. Böylece tarayıcı simülasyonunda arayüz denenebilir.
- [ ] **Step 4:** `store.ts` `init()`: `api.listNotifications()` ile yükle; `api.subscribeNotifications` ile gelen bildirimi listenin başına ve `toasts`'a ekle (toasts 3'ü aşarsa en eskisini at); `init`'in döndürdüğü temizleme fonksiyonu bu aboneliği de bitirsin. Eylemler önce yerel durumu güncelleyip ardından ilgili `api` çağrısını yapar (hata sessizce yutulur, mevcut `saveSettings` deseni).
- [ ] **Step 5:** `npx tsc -b` ve `npx oxlint` → hatasız.

---

### Görev 5: Çan simgesi ve geçmiş paneli

**Files:**
- Create: `src/components/NotificationPanel.tsx`
- Modify: `src/components/Dock.tsx`, `src/App.tsx`

**Interfaces:**
- Consumes: Görev 4'ün depo eylemleri/seçicileri.
- Produces: `export function NotificationPanel(): JSX.Element | null` (`panelOpen` kapalıyken `null`); `Dock` içinde çan düğmesi.

- [ ] **Step 1:** `Dock.tsx`'te ayarlar düğmesinin yanına `Bell` (lucide-react) düğmesi ekle: `aria-label="Bildirimler"`, tıklayınca `setPanelOpen(!panelOpen)`; `unreadCount` > 0 ise rozet (1–9 sayı, 10+ "9+"; `bg-bad` değil `bg-accent` tonu).
- [ ] **Step 2:** `NotificationPanel.tsx`: Dock'un altında sağa hizalı, cam stilli panel (mevcut Dock/diyalog sınıflarını örnek al). Üst çubuk: başlık "Bildirimler", **"Tümünü okundu olarak işaretle"** (okunmamış yoksa `disabled`), **"Tümünü temizle"** (liste boşsa `disabled`). Satır: seviye simgesi (`info`→`accent`, `success`→`ok`, `danger`→`bad`), başlık, gövde, göreli zaman (`formatRelative`, `lib/format.ts`'e eklenir: "az önce", "N dk önce", "N sa önce", "N gün önce"), okunmamışsa nokta. Satır eylemleri: **"Okundu olarak işaretle"** (yalnız okunmamışta) ve **"Sil"**. `hash` türünde gövdenin ilk satırı dosya adı, ikincisi tam özet (`font-mono break-all select-text`) + ayrı **"Kopyala"** düğmesi (tıklayınca 2 sn "Kopyalandı"). Satıra tıklama `openNotification(n)`. Boşken "Henüz bildirim yok". Dışarı tıklama ve Esc paneli kapatır.
- [ ] **Step 3:** `App.tsx`'e `<NotificationPanel />` ekle.
- [ ] **Step 4:** `npx tsc -b` ve `npx oxlint` → hatasız. Elle: `npm run dev` (tarayıcı simülasyonu) ile bir indirme ekle, tamamlanınca SHA-256 hesapla → çanda rozet 1, panelde "SHA-256 hesaplandı" ve tam özet; "Okundu olarak işaretle" rozeti düşürür; "Sil" satırı kaldırır; "Tümünü temizle" listeyi boşaltır; uzun dosya adı taşmadan kırılır.

---

### Görev 6: Toast yığını

**Files:**
- Create: `src/components/Toasts.tsx`
- Modify: `src/App.tsx`

**Interfaces:**
- Consumes: `toasts`, `dismissToast`, `openNotification` (Görev 4).
- Produces: `export function Toasts(): JSX.Element`.

- [ ] **Step 1:** `Toasts.tsx`: sağ altta `fixed`, en çok 3 toast üst üste. Her toast: seviye simgesi/rengi, başlık, gövdenin ilk satırı (uzunsa kırp), kapat (X) düğmesi (`aria-label="Kapat"`). Toast'a tıklama `openNotification(n)` + `dismissToast`. `info`/`success` için 6 sn sonra `dismissToast`; fare üzerindeyken sayaç durur, ayrılınca 6 sn yeniden başlar; `danger` otomatik kapanmaz. Giriş animasyonu `prefers-reduced-motion` açıkken yok.
- [ ] **Step 2:** `App.tsx`'e `<Toasts />` ekle.
- [ ] **Step 3:** `npx tsc -b` ve `npx oxlint` → hatasız. Elle: simülasyonda hash → toast görünür, 6 sn sonra kaybolur; fareyle üstüne gelince kalır; 4 bildirim art arda → en çok 3 görünür; uzun metin taşmaz.

---

### Görev 7: Bildirimden indirmeye gitme

**Files:**
- Modify: `src/components/DownloadRow.tsx`, `src/App.tsx`, `src/components/NotificationPanel.tsx`, `src/components/Toasts.tsx`

**Interfaces:**
- Consumes: `focusId`, `focusDownload`, `clearFocus`, `openNotification` (Görev 4), `downloads` kaydı.

- [ ] **Step 1:** `DownloadRow.tsx` kök öğesine `id={`dl-${d.id}`}` ver; `focusId === d.id` iken 2 sn süren vurgu halkası (`ring-2 ring-accent` ve geçiş) uygula.
- [ ] **Step 2:** `App.tsx`: `focusId` değişince tür süzgeci (`category`) `''` yapılır; bir sonraki çizimden sonra `document.getElementById('dl-'+focusId)?.scrollIntoView({ block: 'center', behavior: 'smooth' })`; 2 sn sonra `clearFocus()`.
- [ ] **Step 3:** `openNotification`, `downloads[n.downloadId]` yoksa yalnız okundu işaretler (odak yok). Panel satırında ve toast'ta bu durumda gövdenin altında soluk "İndirme artık yok" notu gösterilir.
- [ ] **Step 4:** `npx tsc -b` ve `npx oxlint` → hatasız. Elle: "Tamamlananlar" süzgecindeyken devam eden bir indirmenin bildirimine tıkla → süzgeç "Tüm indirmeler"e döner, satır ortalanır ve vurgulanır; indirmeyi sil, bildirimine tıkla → çökme yok, "İndirme artık yok", bildirim okundu olur.

---

### Görev 8: Ayarlar bölümü ve uçtan uca doğrulama

**Files:**
- Modify: `src/components/SettingsDialog.tsx`

**Interfaces:**
- Consumes: `settings.notifyKinds`, `saveSettings`.

- [ ] **Step 1:** `SettingsDialog.tsx`'e "Bildirimler" bölümü ekle: mevcut `Toggle` bileşeniyle beş anahtar — "İndirme tamamlandı", "İndirme hatası", "SHA-256 özeti", "Özet doğrulama", "Virüs taraması" — her biri `save({ notifyKinds: { ...settings.notifyKinds, <alan>: !settings.notifyKinds.<alan> } })`. Altında not: "Tehdit bulundu ve özet uyuşmuyor uyarıları her zaman gösterilir."
- [ ] **Step 2:** Doğrulama: `cargo test` (tümü yeşil), `npx tsc -b`, `npx oxlint`, `npm run build`.
- [ ] **Step 3:** Elle uçtan uca (`npm run tauri dev`, kurulu sürüm kapalıyken): küçük bir dosya indir → "İndirme tamamlandı" toast'ı; SHA-256 düğmesi → toast + panelde tam özet + Kopyala; hata veren bir adres → "İndirme başarısız" (kırmızı, kapanmaz); Ayarlar'da "SHA-256 özeti"ni kapat → SHA-256 düğmesi artık bildirim üretmez; uygulamayı kapatıp aç → geçmiş ve okundu durumları yerinde; pencere tepsideyken tarama sonucu tehdit olursa Windows bildirimi gelir (Defender'ı tetiklemek için EICAR test dizesi yalnızca kullanıcı onayıyla denenir).
