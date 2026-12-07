import { useEffect, useState } from 'react'
import { Copy, Minus, Square, X } from 'lucide-react'
import { getCurrentWindow } from '@tauri-apps/api/window'

const btn = 'grid h-9 w-9 place-items-center rounded-[11px] text-mute transition-colors hover:bg-fill hover:text-ink'

// Yerel başlık çubuğu yok: pencere düğmeleri Dock'un içinde, Dock'un boş yerleri sürükleme alanı.
/** `onClose` verilirse ✕ uygulamayı değil, yalnızca o ekranı kapatır (ayarlar). */
export function WindowControls({ onClose }: { onClose?: () => void }) {
  const [maximized, setMaximized] = useState(false)
  const win = (() => {
    try {
      return getCurrentWindow()
    } catch {
      return null // tarayıcıda (tauri dışı) önizleme
    }
  })()

  useEffect(() => {
    if (!win) return
    const sync = () => void win.isMaximized().then(setMaximized)
    sync()
    const un = win.onResized(sync)
    return () => void un.then((f) => f())
  }, [win])

  if (!win) return null
  return (
    <div className="ml-1 flex shrink-0 items-center gap-0.5 border-l border-edge pl-2">
      <button type="button" aria-label="Küçült" title="Küçült" onClick={() => void win.minimize()} className={btn}>
        <Minus size={15} />
      </button>
      <button
        type="button"
        aria-label={maximized ? 'Önceki boyut' : 'Büyüt'}
        title={maximized ? 'Önceki boyut' : 'Büyüt'}
        onClick={() => void win.toggleMaximize()}
        className={btn}
      >
        {maximized ? <Copy size={12} /> : <Square size={12} />}
      </button>
      <button
        type="button"
        aria-label={onClose ? 'Ayarları kapat' : 'Kapat'}
        title={onClose ? 'Ayarları kapat' : 'Kapat'}
        onClick={onClose ?? (() => void win.close())}
        className={`${btn} hover:!bg-bad hover:!text-bg`}
      >
        <X size={16} />
      </button>
    </div>
  )
}
