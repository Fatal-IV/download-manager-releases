import { useEffect, useMemo, useRef, useState } from 'react'
import { ClipboardPaste, Download, File, KeyRound, Minus, Plus, X } from 'lucide-react'
import clsx from 'clsx'
import { api } from '../lib/api'
import { filenameFromUrl } from '../lib/format'
import { useStore } from '../store'

const CONNECTION_OPTIONS = [1, 2, 4, 8, 16, 32]

function parseUrl(v: string): URL | null {
  try {
    const u = new URL(v)
    return u.protocol === 'http:' || u.protocol === 'https:' ? u : null
  } catch {
    return null
  }
}

export function AddDialog({ onClose }: { onClose: () => void }) {
  const add = useStore((s) => s.add)
  const [url, setUrl] = useState('')
  const defaultConnections = useStore((s) => s.settings.connections)
  const [connections, setConnections] = useState(defaultConnections)
  const { downloadDir, sortByCategory, advancedAdd } = useStore((s) => s.settings)
  const [mirrorsOpen, setMirrorsOpen] = useState(advancedAdd)
  const [mirrorText, setMirrorText] = useState('')
  const [advancedOpen, setAdvancedOpen] = useState(advancedAdd)
  const [sha256, setSha256] = useState('')
  const [username, setUsername] = useState('')
  const [password, setPassword] = useState('')
  const [cookie, setCookie] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const inputRef = useRef<HTMLInputElement>(null)
  const [defaultDir, setDefaultDir] = useState('')
  useEffect(() => {
    api.defaultDownloadDir().then(setDefaultDir).catch(() => {})
  }, [])

  const parsed = useMemo(() => parseUrl(url.trim()), [url])
  const filename = parsed ? filenameFromUrl(parsed.href) : ''
  const ext = filename.includes('.') ? filename.split('.').pop()!.slice(0, 5).toUpperCase() : ''

  useEffect(() => {
    inputRef.current?.focus()
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  async function paste() {
    try {
      const text = (await navigator.clipboard.readText()).trim()
      if (text) setUrl(text)
    } catch {
      // Pano izni verilmediyse sessizce geç; kullanıcı elle yapıştırabilir.
    }
    inputRef.current?.focus()
  }

  const mirrors = useMemo(
    () =>
      mirrorText
        .split(/\s+/)
        .map((m) => m.trim())
        .filter((m) => parseUrl(m)),
    [mirrorText],
  )

  async function submit(e: React.FormEvent) {
    e.preventDefault()
    if (!parsed || busy) return
    setBusy(true)
    try {
      await add(parsed.href, connections, mirrors, { sha256, username, password, cookie })
      onClose()
    } catch (err) {
      setError(String(err))
      setBusy(false)
    }
  }

  const dashed =
    'flex min-h-[42px] items-center justify-center gap-1.5 rounded-2xl border border-dashed border-edge-strong text-[13px] transition-colors hover:bg-fill'

  return (
    <div
      className="dialog-overlay fixed inset-0 z-30 grid place-items-center bg-scrim p-4 backdrop-blur-md"
      onMouseDown={(e) => e.target === e.currentTarget && onClose()}
    >
      <form
        onSubmit={submit}
        aria-label="Yeni indirme"
        className="dialog-card flex max-h-[calc(100vh-32px)] w-[760px] max-w-full flex-col overflow-hidden rounded-[32px] border border-edge bg-panel shadow-[0_24px_80px_var(--color-shadow-strong),inset_0_1px_0_var(--color-edge)]"
      >
        <div className="shrink-0 bg-accent/10 px-6 pb-5 pt-4">
          <div className="flex items-center">
            <h2 className="flex-1 text-[22px] font-semibold tracking-tight">Yeni indirme</h2>
            <button
              type="button"
              onClick={onClose}
              aria-label="Kapat"
              className="grid h-9 w-9 place-items-center rounded-full border border-edge bg-fill transition-colors hover:bg-fill-hover"
            >
              <X size={17} />
            </button>
          </div>
          <div
            className={clsx(
              'mt-3 flex items-center gap-2 rounded-full border bg-panel py-1.5 pl-5 pr-1.5 focus-within:border-accent',
              url && !parsed ? 'border-bad' : 'border-edge-strong',
            )}
          >
            <input
              ref={inputRef}
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              placeholder="https://ornek.com/dosya.zip"
              aria-label="Dosya bağlantısı"
              spellCheck={false}
              className="h-10 min-w-0 flex-1 select-text bg-transparent text-sm outline-none placeholder:text-mute"
            />
            <button
              type="button"
              onClick={paste}
              className="flex h-10 shrink-0 items-center gap-1.5 rounded-full bg-fill px-4 text-[13px] font-semibold transition-colors hover:bg-fill-hover"
            >
              <ClipboardPaste size={14} /> Yapıştır
            </button>
          </div>
          {error && <p className="mt-2 break-all px-2 text-xs text-bad">{error}</p>}
          {url && !parsed && <p className="mt-2 px-2 text-xs text-bad">Geçerli bir http(s) bağlantısı girin.</p>}
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto px-6 py-5">
          <div className="flex items-stretch gap-5">
            <div className="flex w-[220px] shrink-0 flex-col items-center justify-center gap-2 rounded-3xl bg-accent/10 px-4 py-5 text-center">
              <div
                className={clsx(
                  'flex h-28 w-24 items-end justify-center rounded-[20px] bg-accent pb-4 text-xl font-bold text-on-accent shadow-[0_14px_30px_var(--color-shadow-soft)]',
                  !parsed && 'opacity-40',
                )}
              >
                {ext || <File size={28} />}
              </div>
              <div className="mt-2 w-full break-words text-[15px] font-semibold">
                <span className="line-clamp-3">{filename || 'Dosya adı burada görünecek'}</span>
              </div>
              <div className="w-full truncate text-xs text-mute">{parsed ? parsed.host : 'Sunucu'}</div>
            </div>

            <div className="flex min-w-0 flex-1 flex-col gap-3">
              <div className="rounded-[18px] border border-edge px-4 py-3">
                <div className="text-xs text-mute">Kaydedilecek klasör</div>
                <div className="mt-0.5 break-all text-sm font-semibold">{downloadDir || defaultDir || '…'}</div>
                {sortByCategory && <div className="text-xs text-mute">Türüne göre alt klasöre kaydedilir.</div>}
              </div>
              <div>
                <div className="mb-1.5 px-1 text-xs text-mute" title="Sunucu reddederse otomatik azaltılır">
                  Paralel bağlantı
                </div>
                <div className="grid grid-cols-6 gap-1 rounded-full bg-fill p-1">
                  {CONNECTION_OPTIONS.map((n) => (
                    <button
                      key={n}
                      type="button"
                      onClick={() => setConnections(n)}
                      aria-pressed={connections === n}
                      className={clsx(
                        'h-9 rounded-full text-[13px] font-semibold tabular-nums transition-colors',
                        connections === n ? 'bg-accent text-on-accent' : 'text-mute hover:bg-fill hover:text-ink',
                      )}
                    >
                      {n}
                    </button>
                  ))}
                </div>
              </div>
              {advancedAdd && (
                <>
                  <button type="button" onClick={() => setMirrorsOpen(!mirrorsOpen)} aria-expanded={mirrorsOpen} className={dashed}>
                    {mirrorsOpen ? <Minus size={14} /> : <Plus size={14} />}
                    Ek indirme adresi{mirrors.length > 0 && ` · ${mirrors.length}`}
                  </button>
                  <button type="button" onClick={() => setAdvancedOpen(!advancedOpen)} aria-expanded={advancedOpen} className={dashed}>
                    {advancedOpen ? <Minus size={14} /> : <Plus size={14} />}
                    Doğrulama ve giriş bilgisi
                  </button>
                </>
              )}
            </div>
          </div>

          {mirrorsOpen && (
            <div className="mt-3">
                <textarea
                  value={mirrorText}
                  onChange={(e) => setMirrorText(e.target.value)}
                  placeholder="Aynı dosyanın başka bir siteden de indirilebilen adresi, her satıra bir tane"
                  rows={3}
                  spellCheck={false}
                  className="mt-2 w-full resize-none select-text rounded-2xl border border-edge bg-inset px-4 py-3 text-sm outline-none transition-colors placeholder:text-mute/70 focus:border-accent"
                />
                <p className="mt-1.5 px-1 text-xs text-mute">
                  Dosya birden fazla sitede duruyorsa buraya ekleyin; parçalar bu sitelere paylaştırılıp
                  daha hızlı iner. Aynı dosya olmayan ya da parça indirmeyi desteklemeyen adresler otomatik atlanır.
                </p>
            </div>
          )}

          {advancedOpen && (
            <div className="mt-3">
              <div className="mt-2 space-y-2">
                <input
                  value={sha256}
                  onChange={(e) => setSha256(e.target.value)}
                  placeholder="Beklenen SHA-256 (bitince dosyayla karşılaştırılır)"
                  spellCheck={false}
                  className="h-11 w-full select-text rounded-2xl border border-edge bg-inset px-4 font-mono text-xs outline-none transition-colors placeholder:font-sans placeholder:text-mute/70 focus:border-accent"
                />
                <div className="grid grid-cols-2 gap-2">
                  <input
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    placeholder="Kullanıcı adı"
                    autoComplete="off"
                    spellCheck={false}
                    className="h-11 select-text rounded-2xl border border-edge bg-inset px-4 text-sm outline-none transition-colors placeholder:text-mute/70 focus:border-accent"
                  />
                  <input
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="Parola"
                    type="password"
                    autoComplete="off"
                    className="h-11 select-text rounded-2xl border border-edge bg-inset px-4 text-sm outline-none transition-colors placeholder:text-mute/70 focus:border-accent"
                  />
                </div>
                <input
                  value={cookie}
                  onChange={(e) => setCookie(e.target.value)}
                  placeholder="Çerez (ör. oturum=abc123; kullanici=1)"
                  spellCheck={false}
                  className="h-11 w-full select-text rounded-2xl border border-edge bg-inset px-4 text-sm outline-none transition-colors placeholder:text-mute/70 focus:border-accent"
                />
                <p className="flex items-start gap-1.5 px-1 text-xs text-mute">
                  <KeyRound size={13} className="mt-0.5 shrink-0" />
                  <span>
                    Kullanıcı adı ve parola HTTP Basic kimlik doğrulaması olarak, çerez olduğu gibi yalnızca ana
                    adrese gönderilir; ek adreslere gitmez. Bilgiler bu bilgisayarda, indirme kaydıyla
                    birlikte saklanır.
                  </span>
                </p>
              </div>
            </div>
          )}
        </div>

        <div className="shrink-0 px-6 pb-4">
          <button
            type="submit"
            disabled={!parsed || busy}
            className="flex h-[52px] w-full items-center justify-center gap-2 rounded-full bg-accent text-base font-semibold text-on-accent transition-all enabled:hover:brightness-110 enabled:active:scale-[0.99] disabled:opacity-40"
          >
            <Download size={18} /> İndir
          </button>
          <p className="mt-2 text-center text-xs text-mute">Esc kapatır</p>
        </div>
      </form>
    </div>
  )
}
