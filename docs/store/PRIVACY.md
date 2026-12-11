# Gizlilik Politikası / Privacy Policy

**İndirme Yöneticisi Entegrasyonu** (Chrome / Edge eklentisi)

## Türkçe

Bu eklenti, tarayıcıdaki indirmeleri ve sayfada oynayan videoları bilgisayarınızda kurulu **İndirme Yöneticisi** uygulamasına iletir.

- **Veri yalnızca bu bilgisayarda kalır.** Eklenti yalnızca `http://127.0.0.1:38653` adresindeki yerel uygulamayla konuşur. Hiçbir veri bir sunucuya, geliştiriciye veya üçüncü bir tarafa gönderilmez.
- **Neler iletilir:** Bir indirme veya video seçtiğinizde dosyanın adresi, sayfa adresi (referer), tarayıcı kimliği (User-Agent) ve o siteye ait çerezler. Çerezler, giriş gerektiren indirmelerin uygulama tarafından yapılabilmesi için gerekir.
- **Neler saklanır:** Yalnızca ayarlarınız (ör. yüzen düğmenin açık olması) tarayıcıda yerel olarak saklanır. Sayfada bulunan video listesi oturum belleğinde tutulur ve sekme kapanınca silinir.
- **Çözümleme, reklam, satış yoktur.** Kullanım verisi toplanmaz, kimlik oluşturulmaz, veri satılmaz.
- **İzinler:** `downloads` (indirmeyi uygulamaya devretmek), `cookies` (giriş gerektiren indirmeler), `webRequest` ve `<all_urls>` (sayfadaki video akışlarını bulmak), `tabs` (hangi sekmede video bulunduğunu göstermek), `contextMenus` (sağ tık menüsü), `storage` (ayarlar).

Sorular için: https://github.com/Fatal-IV/download-manager-releases/issues

## English

This extension hands browser downloads and videos playing on a page over to the **İndirme Yöneticisi** (Download Manager) desktop app installed on your computer.

- **Data stays on this computer.** The extension only talks to the local app at `http://127.0.0.1:38653`. Nothing is sent to any server, to the developer or to any third party.
- **What is passed on:** when you pick a download or video: the file URL, the page URL (referer), the browser User-Agent and the cookies of that site. Cookies are needed so the app can fetch downloads that require a login.
- **What is stored:** only your settings are kept locally in the browser. The list of videos found on a page is kept in session memory and is cleared when the tab closes.
- **No analytics, ads or sale of data.**
- **Permissions:** `downloads` (hand downloads to the app), `cookies` (authenticated downloads), `webRequest` and `<all_urls>` (detect video streams on pages), `tabs` (show which tab has videos), `contextMenus` (right-click menu), `storage` (settings).

Questions: https://github.com/Fatal-IV/download-manager-releases/issues
