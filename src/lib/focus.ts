import type { Download, Filter } from '../types'

/** Büyük panelde gösterilecek indirme: seçilen hâlâ iniyorsa o, değilse en son eklenen inen. */
export function pickFocus(visible: Download[], selectedId: string | null, filter: Filter): Download | null {
  if (filter === 'completed') return null
  const running = visible.filter((d) => d.status === 'downloading')
  return running.find((d) => d.id === selectedId) ?? running.sort((a, b) => b.addedAt - a.addedAt)[0] ?? null
}
