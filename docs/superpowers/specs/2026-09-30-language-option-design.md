# Dil seçeneği (Türkçe / İngilizce) - tasarım

Tarih: 2026-09-30

## Amaç ve başarı ölçütü
Uygulama İngilizce bilen kullanıcılar için de kullanılabilir olsun; Türkçe olduğu gibi kalsın.
Başarı: dil değişince tüm arayüz, tepsi menüsü ve bildirim **yeniden başlatmadan** değişir; kurulum sihirbazı Windows diline göre açılır.

## Kararlar (kullanıcıdan)
- Diller: Türkçe + İngilizce. Yapı yeni dil eklemeye uygun olacak.
- Başlangıç dili Windows diline göre seçilir; Ayarlar'da "Otomatik / Türkçe / English" ile değiştirilir.
- Kurulum sihirbazı da Windows diline göre açılır.
- Yeni bağımlılık eklenmez.

## Kapsam dışı
- Yenilikler penceresindeki sürüm notları (release notundan geliyor).
- Kullanıcının ilettiği dış metinler (dosya adları, sunucu yanıtları, yt-dlp çıktısı).
- Üçüncü bir dil.

## 1. Arayüz (React)
- `src/i18n/tr.ts` ve `src/i18n/en.ts`: düz nesneler. `en.ts` tipini `tr.ts`'ten alır; eksik anahtar derleme hatasıdır. Değişkenli metinler `{n}` yer tutucusuyla yazılır, kısa bir `format(text, vars)` işlevi doldurur.
- `src/i18n/index.ts`: `Language = 'auto' | 'tr' | 'en'`, `resolve(lang)` (`auto` için `navigator.language` `tr` ile başlıyorsa `tr`, değilse `en`), `useT()` kancası.
- `useT()` Zustand `settings.language` değerine abonedir; değişince bileşenler yeniden çizilir.
- `src/lib/format.ts` (süre, boyut) ve `App.tsx`'teki `toLocaleLowerCase('tr')` çözülen dile göre çalışır.
- `types.ts`'teki Türkçe etiketler (durum, sıralama, filtre adları) sözlüğe taşınır. `CATEGORIES` dizisi **anahtar** olarak kalır (Türkçe kimlik), görünen ad sözlükten gelir.
- Ayarlar'a "Dil" seçimi eklenir.

## 2. Ayar
- `Settings` (Rust ve TS) içine `language: String` (`"auto" | "tr" | "en"`, varsayılan `"auto"`). Mevcut ayar tablosunda saklanır; eski veritabanında alan yoksa varsayılan kullanılır (geriye uyumlu).
- Kural: Rust `auto` değerini sistem dilinden (`GetUserDefaultLocaleName` ya da ortam) çözer; arayüz kendi çözümünü yapar. İkisinin de aynı sonuca varması test edilir.

## 3. Rust tarafı
- `src-tauri/src/msg.rs`: `enum Msg` (kullanıcıya gösterilen her metin için bir varyant) ve `fn text(lang, Msg) -> String`. Değişkenli metinler için varyantlar alan taşır.
- Tepsi menüsü ("Aç", "Çık") ve "İndirme tamamlandı" bildirimi buradan alınır. Dil ayarı değişince tepsi menüsü yeniden kurulur.
- `error` alanına yazılan hata metinleri (`manager.rs`, `engine/error.rs`, `video.rs`, `verify.rs`, `speedtest.rs`, `commands.rs`) `msg::text` ile üretilir.
- **Tuzak 1 - metne bakan mantık:** `manager.rs`'teki `e.contains("Range isteğini yok saydı")` ve `e.starts_with("Ağ hatası")` karşılaştırmaları çeviriyle bozulur. Bunlar `msg::is(err, Msg::RangeIgnored)` gibi bir işleve taşınır; işlev iki dildeki metne de eşleşir. Bu davranış için önce başarısız olan test yazılır.
- Veritabanında kayıtlı eski hata metinleri olduğu gibi kalır (geçici bilgi; yeniden denemede yenilenir).
- **Tuzak 2 - kategori klasörleri:** `category.rs`'in diskte oluşturduğu klasör adları (`Video`, `Müzik`, `Belgeler`, ...) **dile göre değişmez**. Aksi halde dil değişince dosyalar iki klasöre bölünür. Yalnızca arayüzdeki etiket çevrilir.
- Sunucu (`server.rs`) ve motorun iç günlük (log) metinleri çevrilmez.

## 4. Kurulum sihirbazı
- `tauri.conf.json`: `bundle.windows.nsis.languages = ["English", "Turkish"]`, `displayLanguageSelector: false`.
- NSIS çok dilli kurulumda Windows arayüz diline en uygun dili seçer; eşleşme yoksa listedeki ilk dile (İngilizce) düşer. Güncellemeler sessiz kurulur, etkilenmez.

## 5. Test ve doğrulama
- Birim: `tr.ts` ile `en.ts` anahtar kümeleri ve yer tutucuları eşit (vitest yoksa tip denetimi + küçük betik; kurulumu ayrıca kararlaştırılır).
- Birim (Rust): `msg::text` her varyant için iki dilde boş olmayan metin döner; `msg::is` iki dilde eşleşir; `auto` çözümü.
- Rust regresyon: aralık-yok-sayıldı ve ağ-hatası mantığı İngilizce ayarla da çalışır.
- Elle: dil değişince Ayarlar, indirme satırı, tepsi menüsü, bildirim anında değişir.
- Son kontrol: `cargo test --lib`, `npm run build`, `npm run lint`; kurulum sihirbazı için `.nsi` betiğinde iki dilin bulunması. Sihirbazın başka bir Windows dilinde açıldığı bu ortamda denenemez.

## Riskler
- 66 Rust metni + ~170 arayüz metni çevrilecek; İngilizce metinleri kullanıcının gözden geçirmesi gerekir.
- Test altyapısı (vitest) projede yoksa eklemek bağımlılıktır; ilk olarak tip denetimi ve Rust testleriyle yetinilir.
