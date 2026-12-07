import { WindowControls } from './TitleBar'
import { Bell, Download as DownloadIcon, Moon, Plus, Settings, Sun } from 'lucide-react'
import clsx from 'clsx'
import { badgeText, formatSpeed } from '../lib/format'
import { useStore } from '../store'
import type { Filter } from '../types'

const FILTERS: { id: Filter; short: string; label: string }[] = [
  { id: 'all', short: 'Tümü', label: 'Tüm indirmeler' },
  { id: 'active', short: 'Devam eden', label: 'Devam edenler' },
  { id: 'completed', short: 'Biten', label: 'Tamamlananlar' },
]

const round =
  'relative grid h-10 w-10 shrink-0 place-items-center rounded-full border border-edge transition-transform active:scale-95'
const idle = 'bg-fill text-ink hover:bg-fill-hover'

export function Dock({ counts, onAdd, speed }: { counts: Record<Filter, number>; onAdd: () => void; speed: number }) {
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
      <nav
        data-tauri-drag-region
        className="pointer-events-auto flex h-16 w-full items-center gap-3 rounded-full border border-edge-strong bg-dock px-3 shadow-[0_12px_32px_var(--color-shadow-soft),inset_0_1px_0_var(--color-edge)] backdrop-blur-3xl backdrop-saturate-200"
      >
        <div data-tauri-drag-region className="flex shrink-0 items-center gap-2.5">
          <div className="grid h-10 w-10 place-items-center rounded-full bg-accent text-on-accent">
            <DownloadIcon size={18} />
          </div>
          <span className="hidden text-[15px] font-semibold tracking-tight min-[1360px]:inline">İndirme Yöneticisi</span>
        </div>

        <div className="flex shrink-0 gap-1 rounded-full bg-fill p-1">
          {FILTERS.map((f) => (
            <button
              key={f.id}
              onClick={() => setFilter(f.id)}
              aria-pressed={filter === f.id}
              aria-label={`${f.label}, ${counts[f.id]}`}
              className={clsx(
                'flex h-8 items-center gap-1.5 whitespace-nowrap rounded-full px-3 text-[13px] transition-colors',
                filter === f.id ? 'bg-panel font-semibold text-ink shadow-sm' : 'text-mute hover:text-ink',
              )}
            >
              {f.short}
              <span className="tabular-nums">{counts[f.id]}</span>
            </button>
          ))}
        </div>

        <div data-tauri-drag-region className="flex min-w-0 flex-1 items-center justify-end gap-2">
          <span data-tauri-drag-region className="min-w-0 truncate text-xs tabular-nums text-mute">
            {speed > 0 ? `↓ ${formatSpeed(speed)}` : 'Boşta'}
          </span>
          <button
            onClick={onAdd}
            title="Yeni indirme"
            aria-label="Yeni indirme"
            className="flex h-10 min-w-10 shrink-0 items-center justify-center gap-2 rounded-full bg-accent text-sm font-semibold text-on-accent transition-transform active:scale-95 xl:px-4"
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
