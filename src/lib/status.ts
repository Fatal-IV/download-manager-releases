import type { Download, DownloadStatus } from '../types'

const STATUS_LABEL: Record<DownloadStatus, string> = {
  queued: 'Sırada',
  downloading: 'İndiriliyor',
  paused: 'Duraklatıldı',
  completed: 'Tamamlandı',
  failed: 'Hata',
}

export function statusLabel(d: Download): string {
  if (d.status === 'paused' && d.autoPaused === 'network') return 'Ağ bekleniyor'
  if (d.status === 'paused' && d.autoPaused === 'schedule') return 'Zamanlayıcı bekliyor'
  if (d.status === 'downloading' && d.rateLimited) return 'Sunucu sınırı: bekleniyor'
  return STATUS_LABEL[d.status]
}
