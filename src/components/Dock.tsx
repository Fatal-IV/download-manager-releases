import { WindowControls } from './TitleBar'
import { Bell, Download as DownloadIcon, Moon, Plus, Settings, Sun } from 'lucide-react'
import clsx from 'clsx'
import { badgeText } from '../lib/format'
import { useStore } from '../store'
import type { Filter } from '../types'

const FILTERS: { id: Filter; short: string; label: string }[] = [
  { id: 'all', short: 'Tüm Dosyalar', label: 'Tüm indirmeler' },
  { id: 'active', short: 'Etkin', label: 'Devam edenler' },
  { id: 'completed', short: 'Tamamlanan', label: 'Tamamlananlar' },
]

const round = 'relative grid h-9 w-9 shrink-0 place-items-center rounded-full transition-transform active:scale-95'
const idle = 'text-ink hover:bg-fill'
/** Üst çubuğun üç cam adasından her biri. */
const island =
  'pointer-events-auto flex h-14 items-center rounded-full border border-edge-strong bg-dock shadow-[0_12px_32px_var(--color-shadow-soft),inset_0_1px_0_var(--color-edge)] backdrop-blur-3xl backdrop-saturate-200'

export function Dock({ counts, onAdd }: { counts: Record<Filter, number>; onAdd: () => void }) {
  const filter = useStore((s) => s.filter)
  const setFilter = useStore((s) => s.setFilter)
  const theme = useStore((s) => s.theme)
  const toggleTheme = useStore((s) => s.toggleTheme)
  const unread = useStore((s) => s.notifications.filter((n) => !n.read).length)
  const panelOpen = useStore((s) => s.panelOpen)
  const setPanelOpen = useStore((s) => s.setPanelOpen)
  const settingsOpen = useStore((s) => s.settingsOpen)
  const toggleSettings = useStore((s) => s.toggleSettings)

  return (
    <div className="pointer-events-none absolute inset-x-0 top-3 z-20 px-4">
      <nav data-tauri-drag-region className="pointer-events-auto grid grid-cols-[1fr_auto_1fr] items-center gap-3">
        <div data-tauri-drag-region className={clsx(island, 'gap-2.5 justify-self-start pl-2.5 pr-5')}>
          <div className="pointer-events-none grid h-9 w-9 shrink-0 place-items-center rounded-full bg-accent text-on-accent">
            <DownloadIcon size={18} />
          </div>
          <span data-tauri-drag-region className="whitespace-nowrap text-[15px] font-semibold tracking-tight">
            İndirme Yöneticisi
          </span>
        </div>

        <div className={clsx(island, 'gap-1 px-2')}>
          {FILTERS.map((f) => (
            <button
              key={f.id}
              onClick={() => setFilter(f.id)}
              aria-pressed={filter === f.id}
              aria-label={`${f.label}, ${counts[f.id]}`}
              className={clsx(
                'flex h-9 items-center gap-1.5 whitespace-nowrap rounded-full px-3 text-[13px] font-medium transition-colors',
                filter === f.id ? 'bg-accent text-on-accent' : 'text-mute hover:text-ink',
              )}
            >
              {f.short}
              <span className="tabular-nums">{counts[f.id]}</span>
            </button>
          ))}
        </div>

        <div data-tauri-drag-region className={clsx(island, 'gap-0.5 justify-self-end px-2.5')}>
          <button
            onClick={onAdd}
            title="Yeni indirme"
            aria-label="Yeni indirme"
            className="mr-1 flex h-9 min-w-9 shrink-0 items-center justify-center gap-2 rounded-full bg-accent text-sm font-semibold text-on-accent transition-transform active:scale-95 xl:px-4"
          >
            <Plus size={18} />
            <span className="hidden xl:inline">Yeni indirme</span>
          </button>
          <button
            onClick={() => setPanelOpen(!panelOpen)}
            title="Bildirimler"
            aria-label={unread > 0 ? `Bildirimler, ${unread} okunmamış` : 'Bildirimler'}
            aria-expanded={panelOpen}
            data-notification-bell
            className={clsx(round, panelOpen ? 'bg-accent text-on-accent' : idle)}
          >
            <Bell size={17} />
            {unread > 0 && (
              <span className="absolute -right-1 -top-1 grid min-w-[18px] place-items-center rounded-full bg-accent px-1 text-[10px] font-semibold leading-[18px] text-on-accent ring-2 ring-bg">
                {badgeText(unread)}
              </span>
            )}
          </button>
          <button
            onClick={toggleTheme}
            title={theme === 'dark' ? 'Açık tema' : 'Koyu tema'}
            aria-label={theme === 'dark' ? 'Açık temaya geç' : 'Koyu temaya geç'}
            className={clsx(round, idle)}
          >
            {theme === 'dark' ? <Sun size={17} /> : <Moon size={17} />}
          </button>
          <button
            onClick={toggleSettings}
            title="Ayarlar"
            aria-label="Ayarlar"
            aria-pressed={settingsOpen}
            className={clsx(round, settingsOpen ? 'bg-accent text-on-accent' : idle)}
          >
            <Settings size={17} />
          </button>
          <WindowControls />
        </div>
      </nav>
    </div>
  )
}
