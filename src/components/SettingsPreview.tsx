import { CheckCircle2, Download as DownloadIcon, FolderOpen, Puzzle } from 'lucide-react'
import clsx from 'clsx'
import { formatSpeed } from '../lib/format'
import { useStore } from '../store'
import type { SettingsTab } from '../types'

const chip = 'flex items-center gap-2 rounded-[10px] border border-edge bg-panel px-2.5 py-2 text-[11px]'

export interface Description {
  title: string
  hint: string
}

/** Açık sekmenin seçimlerini gösteren küçük canlı çizim ve üzerine gelinen ayarın açıklaması. */
export function SettingsPreview({
  tab,
  version,
  extPath,
  currentDir,
  description,
}: {
  description: Description | null
  tab: SettingsTab
  version: string
  extPath: string | null
  currentDir: string
}) {
  const settings = useStore((s) => s.settings)
  const limit = settings.speedLimitKbps

  let stage
  let note
  if (tab === 'general') {
    stage = (
      <>
        <div className={chip}>
          <FolderOpen size={14} className="shrink-0 text-accent" />
          <span className="min-w-0 break-all">{currentDir || '…'}</span>
        </div>
        {settings.sortByCategory && <div className={clsx(chip, 'ml-4')}>Arşivler</div>}
        <div className={clsx(chip, settings.sortByCategory && 'ml-8')}>ornek.zip</div>
      </>
    )
    note = settings.sortByCategory ? 'Yeni dosyalar türüne göre klasörlenir.' : 'Yeni dosyalar bu klasöre kaydedilir.'
  } else if (tab === 'transfer') {
    stage = (
      <>
        <div className="flex flex-wrap gap-1">
          {Array.from({ length: settings.connections }, (_, i) => (
            <span key={i} className="h-2 min-w-3 flex-1 rounded-full bg-accent" />
          ))}
        </div>
        <div className={chip}>Hız sınırı: {limit ? formatSpeed(limit * 1024) : 'Sınırsız'}</div>
      </>
    )
    note = `Her indirme ${settings.connections} parçaya bölünür.`
  } else if (tab === 'notifications') {
    stage = (
      <div className={clsx(chip, !settings.notifyOnComplete && 'opacity-40')}>
        <CheckCircle2 size={16} className="shrink-0 text-ok" />
        <span>
          <b className="block">İndirme tamamlandı</b>
          ornek.zip
        </span>
      </div>
    )
    note = settings.notifyOnComplete ? 'Windows bildirimi açık.' : 'Windows bildirimi kapalı.'
  } else if (tab === 'browser') {
    stage = (
      <div className={chip}>
        <Puzzle size={16} className="shrink-0 text-accent" />
        {extPath ? 'Eklenti klasörü hazır' : 'Eklenti klasörü bulunamadı'}
      </div>
    )
    note = 'Tarayıcıdaki indirmeler eklenti ile uygulamaya gelir.'
  } else {
    stage = (
      <div className="flex flex-col items-center gap-2 text-center text-xs">
        <div className="grid h-14 w-14 place-items-center rounded-2xl bg-accent text-on-accent">
          <DownloadIcon size={26} />
        </div>
        <b className="text-sm">İndirme Yöneticisi</b>
        {version && <span className="text-mute">v{version}</span>}
      </div>
    )
  }

  return (
    <aside aria-label="Önizleme" className="sticky top-0 w-[220px] shrink-0 space-y-2.5 rounded-xl border border-edge bg-panel p-3.5">
      <h3 className="text-[11px] font-bold uppercase tracking-widest text-mute">Önizleme</h3>
      <div className="flex min-h-[150px] flex-col justify-center gap-2 rounded-[10px] bg-inset p-3">{stage}</div>
      {note && <p className="text-xs leading-snug text-mute">{note}</p>}
      <div aria-live="polite" className="border-t border-edge pt-2.5 text-xs leading-relaxed">
        {description ? (
          <>
            <b className="block text-ink">{description.title}</b>
            <span className="text-mute">{description.hint}</span>
          </>
        ) : (
          <span className="text-mute">Bir ayarın üzerine gelince açıklaması burada görünür.</span>
        )}
      </div>
    </aside>
  )
}
