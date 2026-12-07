import type { SettingsTab } from '../types'

export interface SettingEntry {
  tab: SettingsTab
  /** Sekmenin içindeki alt kategori. */
  part: string
  /** Ayar satırının başlığı; ekrandaki `data-setting` değeriyle aynı olmalı. */
  title: string
}

/** Her sekmenin alt kategorileri (ekrandaki sırayla) ve içlerindeki ayarlar. */
export const SETTING_PARTS: Record<SettingsTab, Record<string, string[]>> = {
  general: {
    Dosyalar: ['İndirme klasörü', 'Türüne göre klasörle', 'Bitince virüs taraması'],
    Başlangıç: ['Windows ile başlat', 'Tepside küçültülmüş başlat'],
  },
  transfer: {
    Bağlantılar: ['Varsayılan bağlantı sayısı', 'Aynı anda indirme sayısı', 'CDN sunucularına dağıt', 'Kaç sunucuya bölünsün', 'Gelişmiş Seçenekler'],
    'Hız ve zaman': ['Hız sınırı', 'Zamanlayıcı'],
    Ölçüm: [],
  },
  notifications: {
    Windows: ['İndirme tamamlandığında bildirim göster'],
    'Uygulama içi': ['İndirme tamamlandı', 'İndirme hatası', 'SHA-256 özeti', 'Özet doğrulama', 'Virüs taraması'],
  },
  browser: { 'Tarayıcı eklentisi': ['Eklenti klasörü'], 'Ek indirme adresleri': ['Ek indirme adresleri'] },
  about: { Güncellemeler: ['Güncellemeler'], 'Sürüm geçmişi': ['Sürüm geçmişi'] },
}

export const SETTING_ENTRIES: SettingEntry[] = (Object.keys(SETTING_PARTS) as SettingsTab[]).flatMap((tab) =>
  Object.entries(SETTING_PARTS[tab]).flatMap(([part, titles]) => titles.map((title) => ({ tab, part, title }))),
)

/** Başlığında aranan metin geçen ayarlar, sekme sırasıyla. */
export function searchSettings(query: string): SettingEntry[] {
  const needle = query.trim().toLocaleLowerCase('tr')
  if (!needle) return []
  return SETTING_ENTRIES.filter((e) => e.title.toLocaleLowerCase('tr').includes(needle))
}
