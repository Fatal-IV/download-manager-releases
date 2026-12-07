# Cam + Odak Görünümü Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Onaylanan Yeni 1 (ana ekran), Yeni 2b (indirme çubuğu) ve Yeni 3 (ayarlar) görünümlerini uygulamak.

**Architecture:** Yalnızca `src/` değişir. Renkler tema değişkenlerinden gelir; seçim ve arama mantığı saf modüllerde tutulup `node --test` ile sınanır.

**Tech Stack:** React 19, TypeScript, Tailwind 4, zustand, Tauri 2. Yeni bağımlılık yok.

**Spec:** `docs/superpowers/specs/2026-12-07-cam-odak-tasarim.md`
**Görsel kaynak:** https://claude.ai/artifact/ND5JeANpukaUdopiA4DpBc (Yeni 1, 2b, 3)

## Global Constraints

- `src-tauri/`, `extension/`, `installer/` değişmez. Sürüm artırma ve yayın bu planda yok.
- Arayüz metinleri Türkçe ve sade; mevcut açıklama metinleri aynen kalır.
- Bileşenlerde sabit renk (`bg-white/10`, hex) yok; tema değişkenleri kullanılır.
- Metin karşıtlığı en az 4.5:1. Pencere en az 900×560.
- İstenmeyen süs, renk ya da özellik eklenmez.
- Klasör git deposu değil: commit yok. Her görevin sonunda `npm run build` hatasız olmalı.

## Review Focus

1. 900 px genişlikte üst çubuk taşmamalı; pencere düğmeleri hep görünür ve tıklanır kalmalı.
2. Boyutu bilinmeyen (`totalBytes = 0`) ya da yeni başlamış indirmede panel `NaN` / `%Infinity` göstermemeli.
3. Bildirimden gidilen indirme büyük paneldeyse de bulunup vurgulanmalı.
4. Çok uzun dosya adı ve bağlantı panelde, kartta ve indirme çubuğunda kesilmeli, düzeni bozmamalı.
5. Ayar aramasında o an görünmeyen satır (ör. zamanlayıcı saatleri) seçilirse hata vermeden sekme açılmalı.

---

### Task 0: Yedek

- [ ] `src` klasörünü `C:\Users\fatal\Desktop\Yedekler\DownloadManager-src-2026-12-07` içine kopyala (geri dönüş noktası). Hedef varsa üzerine yazma.
- [ ] `npm run build` çalıştır; başlangıçta hatasız olduğunu doğrula.

### Task 1: Renkler

**Files:** Modify `src/index.css`, `src/components/*.tsx`, `src/App.tsx`; Create `tests/theme.test.ts`

**Produces:** Tailwind sınıfı `text-on-accent` (`--color-on-accent`).

- [ ] **Test yaz:** `tests/theme.test.ts`, `src/index.css` içindeki `@theme` (koyu) ve `[data-theme='light']` bloklarını okur, WCAG oranını hesaplar. Her iki temada `ink`, `mute`, `ok`, `warn`, `bad` × (`bg`, `panel`) ≥ 4.5 ve `on-accent` × `accent` ≥ 4.5. Ayrıca koyu `accent === '#5ea2ff'`, açık `accent === '#0a5fd6'`.
- [ ] `node --test tests/theme.test.ts` → FAIL (`on-accent` yok).
- [ ] Değişkenleri güncelle:

| değişken | koyu | açık |
|---|---|---|
| bg | #101318 | #e9edf3 |
| panel | #1a1f27 | #f9fbfd |
| raised | #252c37 | #dde3ec |
| line | #2f3744 | #d3dae5 |
| ink | #f1f4f9 | #131821 |
| mute | #a3acbb | #525c6d |
| accent | #5ea2ff | #0a5fd6 |
| on-accent | #06142b | #ffffff |
| ok / warn / bad | #4fd1a0 / #f2b65a / #ff7676 | #0d7350 / #8f5500 / #c42b3b |

Gölge ve katman değişkenleri açık temada soğuk tona (`rgb(30 45 75 / …)`, `rgb(19 24 33 / …)`) çevrilir.

- [ ] Vurgu zemini üstündeki her `text-white` → `text-on-accent` (anahtar topuzu beyaz kalır). Pencere kapatma düğmesinde `hover:!text-white` → `hover:!text-bg`.
- [ ] Test PASS, `npm run build` hatasız.

### Task 2: Üst çubuk

**Files:** Modify `src/components/Dock.tsx`, `src/components/TitleBar.tsx`, `src/index.css`

**Consumes:** `text-on-accent`. **Produces:** `Dock` props'u değişmez: `{ counts, onAdd, speed }`.

- [ ] Büyütme kodunu (`BASE`, `MAX_SCALE`, `SIGMA`, `onMove`, ref'ler) ve `orbit-hover` / `orbit-light` kullanımını tüm bileşenlerden sil; CSS kurallarını kaldır. `latest-border` ve `@property --border-angle` kalır.
- [ ] Çubuk: `h-16 rounded-full`, cam zemin (mevcut backdrop-blur), sürükleme alanları korunur. Solda uygulama simgesi + tek kapsülde `Tümü`, `Devam eden`, `Biten` (sayılarıyla; tam adlar `aria-label` olur). Sağda hız / `Boşta`, `Yeni indirme` (`xl` altında yalnız `+`), zil, tema, ayarlar, pencere düğmeleri.
- [ ] `npm run build`; tarayıcı önizlemesinde 900 px ve 1180 px'te taşma olmadığını ekran görüntüsüyle doğrula.

### Task 3: Büyük hız paneli ve liste

**Files:** Create `src/lib/focus.ts`, `src/components/FocusPanel.tsx`, `tests/focus.test.ts`; Modify `src/App.tsx`, `src/components/DownloadRow.tsx`

**Produces:**
- `pickFocus(visible: Download[], selectedId: string | null, filter: Filter): Download | null` (yalnız `import type` kullanır)
- `DownloadRow.tsx` dışa aktarır: `SpeedGraph({ id })`, `DownloadDetails({ d })` (parça çubukları, ayrıntılar, video haritası, uyarılar, hata), `statusLabel(d)`
- `DownloadRow({ d, onSelect }: { d: Download; onSelect?: () => void })`

- [ ] **Test yaz** (`dl(id, status, addedAt)` yardımcıyla):

```ts
assert.equal(pickFocus([dl('a','downloading',1), dl('b','downloading',2)], null, 'all')?.id, 'b')
assert.equal(pickFocus([dl('a','downloading',1), dl('b','downloading',2)], 'a', 'all')?.id, 'a')
assert.equal(pickFocus([dl('a','paused',1), dl('b','downloading',2)], 'a', 'all')?.id, 'b')
assert.equal(pickFocus([dl('a','completed',1)], null, 'all'), null)
assert.equal(pickFocus([dl('a','downloading',1)], null, 'completed'), null)
assert.equal(pickFocus([], 'yok', 'active'), null)
```

- [ ] `node --test tests/focus.test.ts` → FAIL; `pickFocus`'u yaz; → PASS.
- [ ] `FocusPanel({ d })`: kök `id="dl-<id>"` ve satırdaki odak vurgusu; dosya adı (kesilir), büyük hız (`statusLabel` "İndiriliyor" değilse onu da gösterir), yüzde / boyut / kalan süre / parça sayısı (`totalBytes = 0` iken yüzde ve süre gizlenir), `Duraklat` ve `Kaldır`, tam genişlik `SpeedGraph`, altında `DownloadDetails`.
- [ ] `App`: `selectedId` durumu; panel `visible` listesinden seçilir, o dosya listeden çıkarılır. Sıra: panel → ince araç satırı (başlık, arama, tür, sıralama) → kartlar. Panel varken liste boşsa "Burada henüz indirme yok" gösterilmez.
- [ ] Kartlar `rounded-[20px]`, uzantı rozeti, mevcut tüm simge düğmeleri. İnen bir karta (düğme dışında) tıklamak `onSelect` çağırır.
- [ ] `npm run build`; `npm run tauri dev` ile iki eş zamanlı indirmede panel değiştirmeyi doğrula.

### Task 4: Yeni indirme çubuğu

**Files:** Modify `src/components/AddDialog.tsx`

- [ ] Durum, gönderim ve doğrulama kodu aynen kalır; yalnız görünüm değişir: üstten `top-4`, `w-[720px] max-w-full rounded-[32px]`, `max-h-[calc(100vh-32px)] overflow-y-auto`.
- [ ] 1. satır: bağlantı alanı, `Yapıştır`, `İndir`. 2. satır (bağlantı geçerliyse): uzantı, ad, sunucu, bağlantı sayısı `<select>` (`1,2,4,8,16,32`, etiket "8 bağlantı", `title="Sunucu reddederse otomatik azaltılır"`). 3. satır: `+ Ek indirme adresi`, `+ Doğrulama ve giriş bilgisi`, "Esc kapatır"; açılan alanlar ve metinleri aynen.
- [ ] `npm run build`; Enter, Esc, dışarı tıklama, geçersiz bağlantı mesajı ve iki bölüm açıkken 560 px yükseklikte kaydırmayı doğrula.

### Task 5: Ayar araması (mantık)

**Files:** Create `src/lib/settingsSearch.ts`, `tests/settingsSearch.test.ts`

**Produces:** `interface SettingEntry { tab: SettingsTab; title: string }`, `searchSettings(query: string): SettingEntry[]` (yalnız `import type`).

- [ ] **Test yaz:**

```ts
assert.deepEqual(searchSettings('  '), [])
assert.equal(searchSettings('VİRÜS')[0].title, 'Bitince virüs taraması')
assert.equal(searchSettings('hız sınırı')[0].tab, 'transfer')
assert.deepEqual(searchSettings('qqqq'), [])
```

- [ ] FAIL gör; `SettingsDialog.tsx` içindeki her `Row` / `SwitchRow` başlığını listeye al, `toLocaleLowerCase('tr')` ile ara; PASS.

### Task 6: Ayarlar ekranı

**Files:** Modify `src/components/SettingsDialog.tsx`; Create `src/components/SettingsPreview.tsx`

**Consumes:** `searchSettings`, `WindowControls`, `SETTINGS_TABS`.
**Produces:** `SettingsPreview({ tab, version, extPath, currentDir }: { tab: SettingsTab; version: string; extPath: string | null; currentDir: string })`

- [ ] Tam pencere (`fixed inset-0 z-30 bg-bg`, `dialog-overlay` sınıfı kalır): üstte sekmeler + kapat + `WindowControls` (boş alan sürüklenir); altında 26 px başlık ve "Ayarlarda ara"; solda kartlar, sağda 220 px önizleme.
- [ ] `Row` / `SwitchRow` köküne `data-setting={title}`. Sonuca tıklayınca: sekmeyi aç, satır varsa ortaya kaydır ve 1,8 sn vurgula, yoksa sessizce geç. Hareket azaltmada sabit vurgu.
- [ ] Önizleme belgedeki gibi: Genel = klasör yolu; İndirme = `settings.connections` kadar parça + hız sınırı; Bildirimler = örnek bildirim; Tarayıcı = eklenti klasörü var/yok; Hakkında = simge + sürüm.
- [ ] `npm run build`; beş sekme, arama, Esc, 900×560 kontrolü.

### Task 7: Kalan parçalar ve son kontrol

**Files:** Modify `NotificationPanel.tsx`, `Toasts.tsx`, `UpdateBanner.tsx`, `WhatsNewDialog.tsx`, `SpeedTest.tsx`, `ReleaseHistory.tsx`

- [ ] Yalnız köşe biçimi: kartlar `rounded-[20px]`, düğmeler `rounded-full`. İşlev ve metin değişmez.
- [ ] `node --test tests/theme.test.ts tests/focus.test.ts tests/settingsSearch.test.ts` → hepsi PASS; `npm run build` ve `npm run lint` temiz.
- [ ] `npm run tauri dev`: koyu ve açık temada, 900×560 ve 1180×760'ta ana ekran, indirme çubuğu, ayarlar, bildirim paneli ekran kontrolü. Review Focus maddelerini tek tek dene. Yapılamayan kontrolü açıkça bildir.
