# Chrome Web Store başvuru metinleri

Paket: `docs/store/indirme-yoneticisi-eklenti-0.3.2.zip` (sniffer.test.js hariç)
Gizlilik politikası adresi: https://github.com/Fatal-IV/download-manager-releases/blob/main/docs/store/PRIVACY.md

## Ad
İndirme Yöneticisi Entegrasyonu

## Kısa açıklama (en çok 132 karakter)
Tarayıcı indirmelerini ve sayfada oynayan videoları İndirme Yöneticisi uygulamasına gönderir.

## Ayrıntılı açıklama
İndirme Yöneticisi Entegrasyonu, bilgisayarınızda kurulu İndirme Yöneticisi uygulamasıyla çalışan bir yardımcıdır. Uygulama olmadan tek başına işe yaramaz.

• Tarayıcıdaki indirmeleri uygulamaya devreder; dosya parçalara bölünüp aynı anda iner, duraklatılıp sürdürülebilir.
• Sayfada oynayan videoları (mp4, webm, mkv, HLS ve DASH akışları, iframe içindekiler dahil) bulur; simgede sayı görünür, tek tıkla uygulamaya gönderir.
• Sağ tık menüsünden herhangi bir bağlantıyı uygulamaya gönderir.
• Uygulama kapalıysa tarayıcı indirmeyi kendisi yapar.
• Her şey yalnızca bu bilgisayarda konuşur (127.0.0.1); hiçbir veri dışarı gönderilmez.

Uygulamayı indirin: https://github.com/Fatal-IV/download-manager-releases/releases/latest
DRM korumalı içerikler desteklenmez.

## Tek amaç (Single purpose)
Tarayıcı indirmelerini ve sayfadaki videoları, bilgisayarda kurulu İndirme Yöneticisi uygulamasına iletmek.

## İzin gerekçeleri
- downloads: Tarayıcı indirmesini iptal edip uygulamaya devretmek.
- cookies: Giriş gerektiren indirmelerde ilgili sitenin çerezlerini uygulamaya iletmek.
- webRequest: Sayfada yüklenen video/ses akışlarını (mp4, m3u8, mpd) ağ isteklerinden tanımak.
- tabs: Hangi sekmede video bulunduğunu simgede göstermek ve sayfa adresini iletmek.
- contextMenus: "İndirme Yöneticisi ile indir" sağ tık menüsü.
- storage: Kullanıcı ayarlarını ve sayfadaki video listesini saklamak.
- Ana makine izinleri (<all_urls>): Videolar herhangi bir sitede olabilir; indirmenin sitenin çerezleriyle yapılabilmesi için gerekir. Veri yalnızca 127.0.0.1:38653 adresine gider.

## Uzaktan kod
Yok. Tüm kod pakette.

## Veri kullanımı formu
Kişisel veri toplanmıyor ve satılmıyor; yalnızca kullanıcının seçtiği indirme adresi, çerezler ve sayfa adresi yerel uygulamaya iletiliyor (üçüncü tarafa değil). Üç onay kutusunu da işaretleyin.

## İnceleme notu (Test instructions)
Eklenti, Windows için İndirme Yöneticisi uygulamasıyla çalışır: https://github.com/Fatal-IV/download-manager-releases/releases/latest . Uygulamayı kurup açık tutun, sonra herhangi bir dosya bağlantısına tıklayın; indirme uygulamada görünür. Uygulama kapalıyken tarayıcı indirmeyi kendisi yapar.

## Mağaza görselleri (sizden)
- En az 1 ekran görüntüsü 1280x800 (eklenti penceresi + uygulamada gelen indirme)
- Küçük tanıtım kutusu 440x280
- Kategori: Üretkenlik · Dil: Türkçe
