# Uygulama içi bildirim sistemi: tasarım

Tarih: 2026-10-01 · Durum: gözden geçirme bekliyor

## Amaç

SHA-256 sonucu ve Windows Defender tarama sonucu satırda küçük, soluk metin olarak kalıyor ve fark
edilmiyor. Bu sonuçların (ve indirme tamamlandı/hata olaylarının) dikkat çekmesi için uygulama
içi bir bildirim sistemi eklenir: toast, kalıcı geçmiş, çan simgesi, okundu işaretleme, silme,
türe göre ayar ve bildirimden ilgili indirmeye gitme.

## Kapsam

Eklenecekler:
- Toast bildirimleri (ekranda geçici görünür).
- Kalıcı bildirim geçmişi (uygulama kapanınca da kalır, son 100).
- Çan simgesi ve okunmamış sayı rozeti; tıklayınca geçmiş paneli açılır.
- Tek bildirim için "Okundu olarak işaretle", toplu "Tümünü okundu olarak işaretle".
- Tek bildirim için "Sil", toplu "Tümünü temizle".
- Bildirim türlerine göre açma/kapama ayarı.
- Bildirime (toast ya da geçmiş satırı) tıklayınca ilgili indirmeye gitme.
- Yeni bildirim kaynakları: indirme tamamlandı, indirme hatası (hash ve tarama ile birlikte).

Kapsam dışı:
- Windows bildirimine tıklayınca uygulamada ilgili indirmeye gitme (yalnız uygulama içi).
- Bildirim sesi.
- 100'den fazla geçmiş saklama.

Mevcut davranışlar değişmez: ayarlardaki "Bitince bildirim göster" Windows bildirimini yönetmeye
devam eder; satırdaki SHA-256 ve tarama metni yerinde kalır.

## Bildirim türleri

| `kind` | Tetikleyici | `level` | Ayar grubu |
|---|---|---|---|
| `download_complete` | İndirme `Completed` olduğunda | success | Tamamlandı |
| `download_failed` | İndirme `Failed` olduğunda | danger | Hata |
| `hash` | SHA-256 hesaplandığında | info | SHA-256 özeti |
| `verify_ok` | Verilen beklenen özet eşleşince | success | Özet doğrulama |
| `verify_fail` | Beklenen özet eşleşmeyince | danger | **Her zaman gösterilir** |
| `scan_clean` | Tarama temiz | success | Virüs taraması |
| `scan_error` | Tarama yapılamadı | info | Virüs taraması |
| `scan_threat` | Tehdit bulundu | danger | **Her zaman gösterilir** |

Güvenlik açısından kritik iki uyarı (`verify_fail`, `scan_threat`) ayarlarla kapatılamaz. Ayarlar
ekranında bu grupların altında bunu belirten bir not bulunur.

Başlık/gövde örnekleri (Türkçe, ileride dil sistemine taşınacak):
- `hash`: "SHA-256 hesaplandı" / gövde: dosya adı + tam 64 karakter özet.
- `scan_threat`: "Tehdit bulundu" / gövde: dosya adı + "Dosyayı açma."
- `download_failed`: "İndirme başarısız" / gövde: dosya adı + hata metni.

## Veri modeli

`notifications` tablosu (mevcut `downloads.db` içinde, `CREATE TABLE IF NOT EXISTS`):

```
id           INTEGER PRIMARY KEY AUTOINCREMENT
kind         TEXT NOT NULL
level        TEXT NOT NULL            -- info | success | danger
title        TEXT NOT NULL
body         TEXT NOT NULL
download_id  TEXT                     -- ilgili indirme; yoksa NULL
created_at   INTEGER NOT NULL         -- unix ms
read         INTEGER NOT NULL DEFAULT 0
```

Her eklemeden sonra `id` büyükten küçüğe sıralanıp 100'ün ötesi silinir.

`download_id` bir silinmiş indirmeye işaret edebilir; bu durum hata sayılmaz (aşağıya bakın).

## Arka uç (Rust)

`Manager` şu yeni üyeleri alır:
- `fn notify(&self, kind, level, title, body, download_id)`: ayar grubunu kontrol eder (kapalıysa
  ve kritik türlerden değilse hiçbir şey yapmaz), kaydı yazar, 100 sınırını uygular,
  `Event::Notify(NotificationDto)` yollar.
- `list_notifications() -> Vec<NotificationDto>` (yeniden eskiye).
- `mark_notification_read(id)`, `mark_all_notifications_read()`.
- `delete_notification(id)`, `clear_notifications()`.

Tetik noktaları (mevcut kod):
- `finish`, `finish_failed` ve video akışı (`RunOutcome::Failed`/tamamlanma): durum geçişinden
  hemen sonra `download_complete` / `download_failed`. Kullanıcı duraklatması bildirim üretmez.
- `hash_now`: özet kaydedildikten sonra `hash`; `expected_sha256` varsa ek olarak `verify_ok` ya da
  `verify_fail`.
- `scan_now`: sonuç kaydedildikten sonra `scan_clean` / `scan_threat` / `scan_error`.

`Settings`'e yeni alan: `notify_kinds` (`download_complete`, `download_failed`, `hash`, `verify`,
`scan`; hepsi varsayılan **açık**; eski kayıtlı ayarlar da açık sayılır, `serde(default)`).

`lib.rs`: `Event::Notify` geldiğinde arayüze `notification` olayı gönderilir. Ek olarak bildirim
`scan_threat` ise ve ana pencere görünür değilse Windows bildirimi de gönderilir.

Yeni Tauri komutları: `list_notifications`, `mark_notification_read`, `mark_all_notifications_read`,
`delete_notification`, `clear_notifications` (hepsi `lib.rs` `invoke_handler` listesine eklenir).

## Arayüz

**Durum (`store.ts`):** `notifications: Notification[]`, `toasts: Toast[]`, `panelOpen`, `focusId`.
Başlangıçta `list_notifications` ile yüklenir; `notification` olayı gelince listenin başına eklenir
ve bir toast oluşturulur. Yerel güncelleme: komut başarılı olunca durum güncellenir.

**Çan (Dock):** Dock'ta ayarlar simgesinin yanında. Okunmamış sayısı rozetle (9'dan fazlası "9+").
Tıklayınca panel açılır/kapanır.

**Panel:** Cam stilinde açılır panel. Üst bölüm: başlık, "Tümünü okundu olarak işaretle" (okunmamış
yoksa pasif), "Tümünü temizle" (boşsa pasif). Her satır: seviye simgesi, başlık, gövde, göreli zaman,
okunmamışsa nokta. Satırdaki eylemler: "Okundu olarak işaretle" (yalnız okunmamışta), "Sil".
`hash` satırında tam özet monospace ve seçilebilir, yanında "Kopyala" düğmesi ("Kopyalandı"
geri bildirimi). Boşken: "Henüz bildirim yok".

**Toast:** Sağ altta, en fazla 3 adet üst üste. `info` ve `success` 6 sn sonra kaybolur, `danger`
kapatılana kadar kalır. Üzerine gelince zamanlayıcı durur. Kapat (X) düğmesi vardır. Hareket azaltma
tercihi açıksa geçiş animasyonu yoktur.

**Renkler:** Yalnızca mevcut `accent` (info), `ok` (success), `bad` (danger) ve `mute` tonları.
Yeni renk eklenmez.

**Bildirimden indirmeye gitme:** Toast'a ya da panel satırına tıklayınca:
1. Satır okundu işaretlenir.
2. Panel kapanır.
3. `filter` "all", `query` boşaltılır ve tür süzgeci temizlenir; böylece satır görünür olur.
4. İlgili indirme satırı (`id="dl-<id>"`) ekrana kaydırılır ve 2 sn vurgulanır.

İndirme silinmişse satırda soluk "İndirme artık yok" notu gösterilir, tıklama yalnızca bildirimi
okundu işaretler. Toast tıklaması da aynı kuralı izler.

**Ayarlar ekranı:** "Bildirimler" bölümü, beş açma/kapama anahtarı (tamamlandı, hata, SHA-256
özeti, özet doğrulama, virüs taraması) ve kritik uyarıların kapatılamadığını belirten not.

## Kenar durumlar

- Aynı olay tekrar gelirse (ör. hash düğmesine iki kez basma) iki ayrı bildirim oluşur; birleştirme yok.
- Uygulama kapalıyken bildirim üretilmez; açılışta yarım kalan tarama zaten sıfırlanıyor (mevcut davranış).
- Silinmiş indirmenin eski bildirimleri geçmişte kalır, 100 sınırıyla kendiliğinden düşer.
- Veritabanı yazımı başarısız olursa bildirim yine olay olarak arayüze gider ama kalıcı olmaz;
  hata sessizce yutulur (mevcut `persist` ile aynı davranış).
- Tarayıcı simülasyon modunda (`mockApi`) bildirimler bellekte tutulur; kalıcılık yoktur.

## Test

Rust birim testleri (mevcut `manager::tests` desenini izler):
- Hash hesaplanınca `hash` bildirimi oluşur; `expected_sha256` ile `verify_ok`/`verify_fail` oluşur.
- Tamamlanan indirme `download_complete`, başarısız indirme `download_failed` üretir.
- Ayar grubu kapalıyken ilgili bildirim oluşmaz; `verify_fail` ve `scan_threat` kapalı olsa bile oluşur.
- `mark_read` (tek) ve `mark_all_read`; `delete` ve `clear`.
- 100'den fazla bildirimde en eski olanlar silinir.
- `Manager` yeniden açılınca geçmiş ve okundu durumları korunur.
- Eski ayar JSON'u (`notify_kinds` yok) tüm türler açık yüklenir.

Arayüz: `tsc` ve `oxlint`, ardından elle deneme (toast, rozet, okundu, silme, ayar, tıklayınca
gitme, silinmiş indirme). Arayüzde otomatik test altyapısı bulunmuyor.

## Etkilenen dosyalar

Rust: `manager.rs`, `commands.rs`, `lib.rs`.
Arayüz: `types.ts`, `store.ts`, `lib/api.ts`, `lib/tauriApi.ts`, `lib/mockApi.ts`, `App.tsx`,
`Dock.tsx`, `DownloadRow.tsx` (satır `id` ve vurgu), `SettingsDialog.tsx`; yeni:
`NotificationPanel.tsx`, `Toasts.tsx`.
