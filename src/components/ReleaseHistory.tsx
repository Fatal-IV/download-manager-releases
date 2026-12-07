import { useCallback, useEffect, useState } from 'react'
import { ChevronDown, RefreshCw } from 'lucide-react'
import clsx from 'clsx'
import { api } from '../lib/api'
import { noteLines } from '../lib/releaseNotes'
import type { ReleaseInfo } from '../types'

// Sekme kapanıp açılınca yeniden çekilmesin diye oturum boyunca saklanır.
let cache: ReleaseInfo[] | null = null

const formatDate = (iso: string) => {
  const d = new Date(iso)
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', year: 'numeric' })
}

export function ReleaseHistory({ currentVersion }: { currentVersion: string }) {
  const [releases, setReleases] = useState<ReleaseInfo[] | null>(cache)
  const [failed, setFailed] = useState(false)
  const [open, setOpen] = useState<string | null>(null)

  const fetchAll = useCallback(() => {
    api
      .releaseHistory()
      .then((r) => {
        cache = r
        setReleases(r)
      })
      .catch(() => setFailed(true))
  }, [])

  useEffect(() => {
    if (!cache) fetchAll()
  }, [fetchAll])

  const retry = () => {
    setFailed(false)
    fetchAll()
  }

  if (failed) {
    return (
      <div className="space-y-3 py-3.5">
        <p className="text-sm text-mute">Sürüm geçmişi alınamadı.</p>
        <button
          type="button"
          onClick={retry}
          className="flex h-10 w-full items-center justify-center gap-2 rounded-full bg-inset text-sm font-medium transition-colors hover:bg-fill"
        >
          <RefreshCw size={15} />
          Yeniden deneyin
        </button>
      </div>
    )
  }

  if (!releases) return <p className="py-3.5 text-sm text-mute">Sürüm geçmişi yükleniyor…</p>
  if (releases.length === 0) return <p className="py-3.5 text-sm text-mute">Henüz yayınlanmış sürüm yok.</p>

  // Açık satır seçilmediyse en yeni sürüm açık gelir.
  const expanded = open ?? releases[0].version

  return (
    <>
      {releases.map((r) => {
        const isOpen = expanded === r.version
        const lines = noteLines(r.notes)
        const date = formatDate(r.date)
        return (
          <div key={r.version}>
            <button
              type="button"
              aria-expanded={isOpen}
              onClick={() => setOpen(isOpen ? '' : r.version)}
              className="flex w-full items-center gap-3 py-3.5 text-left"
            >
              <span className="min-w-0 flex-1">
                <span className="text-sm font-medium">v{r.version}</span>
                {date && <span className="ml-2 text-xs text-mute">{date}</span>}
              </span>
              {r.version === currentVersion && (
                <span className="rounded-full bg-accent/15 px-2 py-0.5 text-[11px] font-medium text-accent">Kurulu</span>
              )}
              <ChevronDown size={16} className={clsx('shrink-0 text-mute transition-transform', isOpen && 'rotate-180')} />
            </button>
            {isOpen && (
              <div className="pb-3.5">
                {lines.length > 0 ? (
                  <ul className="space-y-2 rounded-2xl bg-inset p-4 text-sm">
                    {lines.map((l, i) => (
                      <li key={i} className="flex gap-2.5">
                        <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-accent" />
                        <span>{l}</span>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <p className="rounded-2xl bg-inset p-4 text-sm text-mute">Bu sürüm için not eklenmemiş.</p>
                )}
              </div>
            )}
          </div>
        )
      })}
    </>
  )
}
