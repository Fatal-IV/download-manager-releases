# Cam + Odak görünüm güncellemesi

Tarih: 2026-12-07
Taslaklar: https://claude.ai/artifact/ND5JeANpukaUdopiA4DpBc (Yeni 1, Yeni 2b, Yeni 3)

## Amaç

Uygulamaya modern, koyu ve açık temada iyi duran yeni bir görünüm vermek. İndirme işleyişi (Rust tarafı) değişmez.

## Renkler

Kiremit + sıcak grafit kalkar. `src/index.css` içindeki tema değişkenleri güncellenir.

| | Koyu | Açık |
|---|---|---|
| Zemin | #101318 | #e9edf3 |
| Kart | #1a1f27 | #f9fbfd |
| Yazı | #f1f4f9 | #131821 |
| Soluk yazı | #a3acbb | #525c6d |
| Vurgu | #5ea2ff (üstünde #06142b) | #0a5fd6 (üstünde beyaz) |

Ayarlar ekranı da aynı değişkenleri kullanır; MacDows'tan düzen alınır, ayrı bir renk takımı eklenmez.

## Ana ekran (Yeni 1)

- Üst çubuk: tam yuvarlak cam çubuk. Filtreler tek kapsül içinde.
- Taslakta yer almayan ama **korunacaklar**: toplam hız / "Boşta", bildirim zili, tema düğmesi, ayarlar, pencere düğmeleri, sürükleme alanı.
- Arama, tür süzgeci ve sıralama: büyük panelin altında, listenin hemen üstünde ince bir satır.
- Büyük hız paneli:
  - İnen bir dosyayı gösterir: hız, grafik, yüzde, boyut, kalan süre, parça sayısı, duraklat.
  - Birden fazla indirme varsa listede tıklanan panele gelir. Seçim yoksa en yeni inen gösterilir.
  - Hiçbir şey inmiyorsa panel gizlenir.
  - Parça çubukları, bağlantı ayrıntıları, video parça haritası ve uyarılar panelin altında yer alır.
  - Paneldeki dosya listede ikinci kez gösterilmez. "Tamamlananlar" süzgecinde panel görünmez.
- Liste kartları: yuvarlak cam tarzı kart. Mevcut işlemlerin hepsi kalır (SHA-256, tarama, klasörde göster, devam et, duraklat, kaldır).

## Yeni indirme (Yeni 2b)

- Üstten açılan çubuk: bağlantı alanı, Yapıştır, İndir.
- Altında dosya adı ve sunucu; bağlantı sayısı açılır seçim (1, 2, 4, 8, 16, 32).
- "Ek indirme adresi" ve "Doğrulama ve giriş bilgisi" tıklanınca aşağı açılır; açıklama metinleri aynen kalır.
- Enter indirir, Esc ve dışarı tıklama kapatır. Hata mesajları kalır.

## Ayarlar (Yeni 3, MacDows düzeni)

- Pencerenin tamamını kaplar. Üstte sekmeler (Genel, İndirme, Bildirimler, Tarayıcı, Hakkında) ve pencere düğmeleri; kapatma düğmesi ve Esc ana ekrana döner.
- Büyük sayfa başlığı, sağında "Ayarlarda ara". Sonuca tıklayınca sekme açılır, satıra kayılır ve kısa süre vurgulanır.
- Başlıklı düz kartlar. Bütün ayarlar ve açıklamaları aynen kalır.
- Sağda canlı önizleme (sekmeye göre): Genel = kayıt klasörü yolu; İndirme = bağlantı sayısı kadar parça ve hız sınırı; Bildirimler = örnek bildirim; Tarayıcı = eklenti klasörü durumu; Hakkında = uygulama simgesi ve sürüm.
- Pencere dar olduğunda (900 px) önizleme gizlenmez, 220 px kalır.

## Hareket

- Dock'taki büyütme efekti ve üzerine gelince dönen ışık kaldırılır.
- Son biten indirmedeki dönen ışık kalır.
- Hareket azaltma tercihi ve pencere gizliyken animasyon durdurma aynen çalışır.

## Diğer parçalar

Bildirim paneli, toast, güncelleme şeridi, "Yenilikler" penceresi, hız testi ve sürüm geçmişi yalnızca yeni renk ve köşe biçimini alır.

## Dışarıda kalanlar

Dil sistemi, yeni indirme özellikleri, kurucunun (installer) görünümü, tarayıcı eklentisinin görünümü.

## Doğrulama

- `npm run build` hatasız.
- Tarayıcı önizlemesinde ve `npm run tauri dev` ile koyu/açık temada, 900×560 ve 1180×760 boyutlarında ekran kontrolü.
- Metin karşıtlığı en az 4.5:1.
