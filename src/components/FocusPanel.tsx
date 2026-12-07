import { Pause, Trash2 } from 'lucide-react'
import clsx from 'clsx'
import { formatBytes, formatEta, formatSpeed } from '../lib/format'
import { statusLabel } from '../lib/status'
import { useStore } from '../store'
import type { Download } from '../types'
import { DownloadDetails, SpeedGraph } from './DownloadRow'

const button =
  'flex h-9 items-center gap-1.5 rounded-full border border-edge bg-fill px-4 text-[13px] font-semibold transition-colors hover:bg-fill-hover'

/** Süren indirmenin büyük hız paneli. */
export function FocusPanel({ d }: { d: Download }) {
  const pause = useStore((s) => s.pause)
  const remove = useStore((s) => s.remove)
  const focused = useStore((s) => s.focusId === d.id)
  // Boyut bilinmiyorsa (0) yüzde ve kalan süre hesaplanamaz.
  const known = d.totalBytes > 0
  const pct = known ? Math.min(100, (d.downloadedBytes / d.totalBytes) * 100) : 0
  const [speed, unit] = formatSpeed(d.speed).split(' ')

  return (
    <section
      id={`dl-${d.id}`}
      aria-label={`Süren indirme: ${d.filename}`}
      className={clsx(
        'mb-5 rounded-[28px] border bg-panel px-6 py-5 shadow-[0_12px_32px_var(--color-shadow-soft)]',
        focused ? 'border-accent ring-2 ring-accent/60' : 'border-edge',
      )}
    >
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-sm font-semibold" title={d.filename}>
            {d.filename}
          </h2>
          <p className="mt-1 text-[52px] font-light leading-none tabular-nums">
            {speed} <span className="text-xl text-mute">{unit}</span>
          </p>
          <p className="mt-2 text-[13px] tabular-nums text-mute">
            {[
              statusLabel(d),
              known ? `%${Math.floor(pct)}` : null,
              known ? `${formatBytes(d.downloadedBytes)} / ${formatBytes(d.totalBytes)}` : formatBytes(d.downloadedBytes),
              known && d.speed > 0 ? `${formatEta(d.totalBytes - d.downloadedBytes, d.speed)} kaldı` : null,
            ]
              .filter(Boolean)
              .join(' · ')}
          </p>
        </div>
        <button type="button" onClick={() => pause(d.id)} className={button}>
          <Pause size={15} /> Duraklat
        </button>
        <button type="button" onClick={() => remove(d.id)} className={button}>
          <Trash2 size={15} /> Kaldır
        </button>
      </div>

      <SpeedGraph id={d.id} tall />
      <DownloadDetails key={d.id} d={d} />

      {known && (
        <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-raised">
          <div className="h-full rounded-full bg-accent transition-[width] duration-200" style={{ width: `${pct}%` }} />
        </div>
      )}
    </section>
  )
}
