import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { FolderOpen, Puzzle, RefreshCw, RotateCcw, Search } from 'lucide-react'
import clsx from 'clsx'
import { getVersion } from '@tauri-apps/api/app'
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart'
import { api } from '../lib/api'
import { SETTING_PARTS, searchSettings, type SettingEntry } from '../lib/settingsSearch'
import { SETTINGS_TABS } from '../lib/settingsTabs'
import { checkForUpdatesNow, useUpdate } from '../lib/updater'
import { useStore } from '../store'
import type { SettingsTab } from '../types'
import { ReleaseHistory } from './ReleaseHistory'
import { SettingsPreview, type Description } from './SettingsPreview'
import { SpeedTest } from './SpeedTest'
import { WindowControls } from './TitleBar'

const CONNECTION_OPTIONS = [1, 2, 4, 8, 16, 32]
const CONCURRENT_OPTIONS = [1, 2, 3, 4, 5, 8]
const SPREAD_OPTIONS = [1, 2, 3, 4, 6, 8]
const SPEED_LIMITS = [
  { kbps: 0, label: 'Sınırsız' },
  { kbps: 256, label: '256 KB/sn' },
  { kbps: 512, label: '512 KB/sn' },
  { kbps: 1024, label: '1 MB/sn' },
  { kbps: 2048, label: '2 MB/sn' },
  { kbps: 5120, label: '5 MB/sn' },
  { kbps: 10240, label: '10 MB/sn' },
  { kbps: 25600, label: '25 MB/sn' },
]

const toTime = (min: number) => `${String(Math.floor(min / 60)).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`
const fromTime = (v: string) => {
  const [h, m] = v.split(':').map(Number)
  return Number.isFinite(h) && Number.isFinite(m) ? h * 60 + m : 0
}

/** Açık alt kategori; yalnızca adı eşleşen kart çizilir. */
const ActivePart = createContext('')

/** Bir alt kategorinin kartı; içindeki satırlar ince çizgiyle ayrılır. */
function Card({ title, children }: { title: string; children: ReactNode }) {
  if (useContext(ActivePart) !== title) return null
  return (
    <section data-setting={title}>
      <div className="divide-y divide-edge rounded-xl border border-edge bg-panel px-4">{children}</div>
    </section>
  )
}

/** Üzerine gelinen (ya da odaklanılan) ayarın açıklamasını sağdaki panele yollar. */
const Describe = createContext<(d: Description) => void>(() => {})

/** `showHint`: durum bildiren ya da tek içeriği açıklama olan satırlarda yazı satırda kalır. */
function Row({
  title,
  hint,
  children,
  stacked,
  showHint,
}: {
  title: string
  hint?: string
  children?: ReactNode
  stacked?: boolean
  showHint?: boolean
}) {
  const describe = useContext(Describe)
  const show = () => hint && !showHint && describe({ title, hint })
  return (
    <div
      data-setting={title}
      onMouseEnter={show}
      onFocus={show}
      className={clsx('py-3.5', stacked ? 'space-y-3' : 'flex items-center gap-4')}
    >
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium">{title}</div>
        {hint && <p className={showHint ? 'mt-0.5 text-xs leading-relaxed text-mute' : 'sr-only'}>{hint}</p>}
      </div>
      {children}
    </div>
  )
}

function SwitchRow({
  checked,
  onChange,
  title,
  hint,
  disabled,
}: {
  checked: boolean
  onChange: () => void
  title: string
  hint: string
  disabled?: boolean
}) {
  const describe = useContext(Describe)
  const show = () => describe({ title, hint })
  return (
    // Kapalı (disabled) düğme fare olayı vermez; açıklaması yine görünsün diye sarmalayıcı dinler.
    <div onMouseEnter={show} onFocus={show}>
      <button
        type="button"
        role="switch"
        data-setting={title}
        aria-checked={checked}
        disabled={disabled}
        onClick={onChange}
        className="flex w-full items-center gap-4 py-3.5 text-left disabled:cursor-not-allowed disabled:opacity-40"
      >
        <span className="min-w-0 flex-1">
          <span className="block text-sm font-medium">{title}</span>
          <span className="sr-only">{hint}</span>
        </span>
        <span className={clsx('relative h-6 w-11 shrink-0 rounded-full transition-colors', checked ? 'bg-accent' : 'bg-fill-hover')}>
          <span className={clsx('absolute top-0.5 h-5 w-5 rounded-full bg-white shadow transition-all', checked ? 'left-[22px]' : 'left-0.5')} />
        </span>
      </button>
    </div>
  )
}

function Segmented({
  value,
  options,
  onChange,
  cols,
}: {
  value: number
  options: { value: number; label: string }[]
  onChange: (v: number) => void
  cols: string
}) {
  return (
    <div className={clsx('grid gap-1.5 rounded-2xl bg-inset p-1.5', cols)}>
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          onClick={() => onChange(o.value)}
          aria-pressed={value === o.value}
          className={clsx(
            'h-9 rounded-xl text-sm font-medium tabular-nums transition-all active:scale-95',
            value === o.value ? 'bg-accent text-on-accent shadow-md shadow-accent/30' : 'text-mute hover:bg-fill hover:text-ink',
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}

export function SettingsDialog() {
  const settings = useStore((s) => s.settings)
  const save = useStore((s) => s.saveSettings)
  const tab = useStore((s) => s.settingsTab)
  const closeSettings = useStore((s) => s.closeSettings)
  const setTab = useStore((s) => s.setSettingsTab)
  const meta = SETTINGS_TABS.find((t) => t.id === tab) ?? SETTINGS_TABS[0]

  const inTauri = '__TAURI_INTERNALS__' in window

  // Windows ile başlat: işletim sisteminin kaydı okunur; düz tarayıcıda (simülasyon) gizlenir.
  const [autostart, setAutostart] = useState<boolean | null>(null)
  useEffect(() => {
    if (!inTauri) return
    isEnabled().then(setAutostart).catch(() => {})
  }, [inTauri])
  const toggleAutostart = async () => {
    if (autostart === null) return
    const next = !autostart
    setAutostart(next)
    try {
      await (next ? enable() : disable())
    } catch {
      setAutostart(!next)
    }
  }

  const [extPath, setExtPath] = useState<string | null>(null)
  useEffect(() => {
    api.extensionPath().then(setExtPath).catch(() => {})
  }, [])

  const [appVersion, setAppVersion] = useState('')
  useEffect(() => {
    if (inTauri) getVersion().then(setAppVersion).catch(() => {})
  }, [inTauri])
  const { manual, phase: updatePhase, version: updateVersion } = useUpdate()
  const updateBusy = manual === 'checking' || updatePhase === 'downloading' || updatePhase === 'installing'
  let updateNote = 'Uygulama açıkken her 15 dakikada bir kendiliğinden de denetlenir.'
  if (manual === 'checking') updateNote = 'Denetleniyor…'
  else if (manual === 'latest') updateNote = 'Uygulamanız güncel, yeni sürüm yok.'
  else if (manual === 'failed') updateNote = 'Denetlenemedi. İnternet bağlantınızı kontrol edip yeniden deneyin.'
  else if (updatePhase === 'downloading') updateNote = `v${updateVersion} indiriliyor…`
  else if (updatePhase === 'ready') updateNote = `v${updateVersion} hazır; sağ alttaki "Yenile" düğmesiyle kurabilirsiniz.`

  const [defaultDir, setDefaultDir] = useState('')
  useEffect(() => {
    api.defaultDownloadDir().then(setDefaultDir).catch(() => {})
  }, [])
  const currentDir = settings.downloadDir || defaultDir
  const pickFolder = async () => {
    const dir = await api.pickFolder(currentDir)
    if (dir) save({ downloadDir: dir })
  }

  // Esc ayarlardan çıkar; açık bir iletişim kutusu varsa o önce kapanır.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && document.querySelectorAll('.dialog-overlay').length <= 1) closeSettings()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [closeSettings])

  const [chosen, setChosen] = useState<Partial<Record<SettingsTab, string>>>({})
  // "Başlangıç" yalnızca kurulu uygulamada var.
  const parts = Object.keys(SETTING_PARTS[tab]).filter((p) => p !== 'Başlangıç' || autostart !== null)
  const part = parts.find((p) => p === chosen[tab]) ?? parts[0]
  const [described, setDescribed] = useState<(Description & { page: string }) | null>(null)
  const page = tab + part
  const [query, setQuery] = useState('')
  const results = searchSettings(query)
  // Arama sonucuna gidilen satır; sayaç aynı satırın yeniden seçilebilmesi için.
  const [target, setTarget] = useState<{ title: string; n: number } | null>(null)
  useEffect(() => {
    if (!target) return
    // Satır o an ekranda olmayabilir (ör. zamanlayıcı kapalı); o zaman yalnızca sekme açılır.
    const el = document.querySelector<HTMLElement>(`[data-setting="${target.title}"]`)
    if (!el) return
    el.scrollIntoView({ block: 'center' })
    el.classList.add('setting-found')
    const off = setTimeout(() => el.classList.remove('setting-found'), 1800)
    return () => {
      clearTimeout(off)
      el.classList.remove('setting-found')
    }
  }, [target])
  const goTo = (e: SettingEntry) => {
    setTab(e.tab)
    setChosen((c) => ({ ...c, [e.tab]: e.part }))
    setQuery('')
    setTarget((old) => ({ title: e.title, n: (old?.n ?? 0) + 1 }))
  }

  return (
    <div role="dialog" aria-label="Ayarlar" className="dialog-overlay fixed inset-0 z-30 flex flex-col bg-bg">
      <header data-tauri-drag-region className="flex shrink-0 items-center gap-1 border-b border-edge bg-panel px-3 py-2">
        <nav aria-label="Ayar kategorileri" className="flex min-w-0 gap-1">
          {SETTINGS_TABS.map((t) => {
            const TabIcon = t.icon
            const active = t.id === tab
            return (
              <button
                key={t.id}
                type="button"
                onClick={() => setTab(t.id)}
                aria-pressed={active}
                className={clsx(
                  'flex h-9 items-center gap-2 whitespace-nowrap rounded-[9px] px-3 text-[13.5px] font-medium transition-colors',
                  active ? 'bg-accent text-on-accent' : 'text-mute hover:bg-fill hover:text-ink',
                )}
              >
                <TabIcon size={16} className="shrink-0" />
                {t.label}
              </button>
            )
          })}
        </nav>
        <div data-tauri-drag-region className="h-9 flex-1" />
        <WindowControls onClose={closeSettings} />
      </header>

      <div className="mx-auto flex w-full max-w-[940px] shrink-0 items-center justify-between gap-3 px-6 pb-3 pt-5">
        <div className="min-w-0">
          <h1 className="text-[26px] font-semibold tracking-tight">{meta.title}</h1>
          {meta.hint && <p className="text-xs text-mute">{meta.hint} Değişiklikler anında kaydedilir.</p>}
        </div>
        <div className="relative">
          <label className="flex h-8 w-[220px] items-center gap-2 rounded-[9px] bg-fill px-3 focus-within:ring-2 focus-within:ring-accent">
            <Search size={14} className="shrink-0 text-mute" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && results[0]) goTo(results[0])
                // Dolu aramada Esc yalnızca aramayı temizler, ayarlardan çıkmaz.
                if (e.key === 'Escape' && query) {
                  e.stopPropagation()
                  setQuery('')
                }
              }}
              placeholder="Ayarlarda ara"
              aria-label="Ayarlarda ara"
              className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-mute"
            />
          </label>
          {query.trim() && (
            <ul className="absolute right-0 top-10 z-10 max-h-72 w-[300px] overflow-y-auto rounded-xl border border-edge bg-panel p-1.5 shadow-[0_10px_28px_var(--color-shadow-strong)]">
              {results.map((r) => (
                <li key={r.tab + r.title}>
                  <button
                    type="button"
                    onClick={() => goTo(r)}
                    className="flex w-full justify-between gap-3 rounded-lg px-2.5 py-2 text-left text-[13px] hover:bg-fill"
                  >
                    <span>{r.title}</span>
                    <span className="text-[11px] text-mute">{SETTINGS_TABS.find((t) => t.id === r.tab)?.label}</span>
                  </button>
                </li>
              ))}
              {results.length === 0 && <li className="px-2.5 py-2 text-xs text-mute">Eşleşen ayar yok.</li>}
            </ul>
          )}
        </div>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex w-full max-w-[940px] items-start gap-4 px-6 pb-8">
      <div className="min-w-0 flex-1 space-y-4">
        <div role="tablist" className="flex gap-5 border-b border-edge">
          {parts.map((p) => (
            <button
              key={p}
              type="button"
              role="tab"
              aria-selected={p === part}
              onClick={() => setChosen((c) => ({ ...c, [tab]: p }))}
              className={clsx(
                '-mb-px border-b-2 px-0.5 pb-2 text-[13.5px] transition-colors',
                p === part ? 'border-accent font-semibold text-ink' : 'border-transparent text-mute hover:text-ink',
              )}
            >
              {p}
            </button>
          ))}
        </div>
        <ActivePart.Provider value={part}>
        <Describe.Provider value={(d) => setDescribed({ ...d, page })}>
      <div key={tab + part} className="page-in space-y-4">
        {tab === 'general' && (
          <>
            <Card title="Dosyalar">
              <Row
                stacked
                title="İndirme klasörü"
                hint="Yeni indirmeler buraya kaydedilir. Zaten süren ya da biten indirmeler bulundukları klasörde kalır."
              >
                <div className="flex items-center gap-1.5 rounded-2xl bg-inset p-1.5">
                  <button
                    type="button"
                    onClick={pickFolder}
                    title="Klasör seç"
                    className="flex h-10 min-w-0 flex-1 items-center gap-2.5 rounded-xl px-3 text-left text-sm transition-colors hover:bg-fill"
                  >
                    <FolderOpen size={16} className="shrink-0 text-mute" />
                    <span className="truncate" dir="rtl">
                      <bdi>{currentDir || '…'}</bdi>
                    </span>
                  </button>
                  {settings.downloadDir && (
                    <button
                      type="button"
                      onClick={() => save({ downloadDir: '' })}
                      title="Varsayılana dön"
                      aria-label="Varsayılan klasöre dön"
                      className="grid h-10 w-10 shrink-0 place-items-center rounded-xl text-mute transition-colors hover:bg-fill hover:text-ink"
                    >
                      <RotateCcw size={15} />
                    </button>
                  )}
                </div>
              </Row>
              <SwitchRow
                checked={settings.sortByCategory}
                onChange={() => save({ sortByCategory: !settings.sortByCategory })}
                title="Türüne göre klasörle"
                hint="Yeni indirmeler dosya türüne göre alt klasöre kaydedilir (Video, Müzik, Belgeler, Arşivler…)."
              />
              <SwitchRow
                checked={settings.scanOnComplete}
                onChange={() => save({ scanOnComplete: !settings.scanOnComplete })}
                title="Bitince virüs taraması"
                hint="İndirme tamamlanınca dosya Windows Defender ile taranır. Tehdit bulunursa dosya silinmez, yalnızca uyarılırsınız."
              />
            </Card>

            {autostart !== null && (
              <Card title="Başlangıç">
                <SwitchRow
                  checked={autostart}
                  onChange={toggleAutostart}
                  title="Windows ile başlat"
                  hint="Bilgisayar açıldığında ve oturum başladığında uygulama kendiliğinden açılır; böylece tarayıcı eklentisi hep çalışır durumda olur."
                />
                <SwitchRow
                  checked={settings.startMinimized}
                  onChange={() => save({ startMinimized: !settings.startMinimized })}
                  disabled={!autostart}
                  title="Tepside küçültülmüş başlat"
                  hint="Windows ile açıldığında pencere görünmez, uygulama sistem tepsisinde başlar. Yalnızca “Windows ile başlat” açıkken geçerlidir."
                />
              </Card>
            )}
          </>
        )}

        {tab === 'transfer' && (
          <>
            <Card title="Bağlantılar">
              <Row
                stacked
                title="Varsayılan bağlantı sayısı"
                hint="Her indirme dosyayı bu kadar parçaya bölüp aynı anda indirir. Sunucu çok bağlantıyı reddediyorsa (429 hatası) sayıyı düşürebilirsiniz; uygulama bunu kendisi de yapar. Tarayıcı eklentisinden gelen indirmeler de bu sayıyı kullanır."
              >
                <Segmented
                  cols="grid-cols-6"
                  value={settings.connections}
                  options={CONNECTION_OPTIONS.map((n) => ({ value: n, label: String(n) }))}
                  onChange={(n) => save({ connections: n })}
                />
              </Row>
              <Row
                stacked
                title="Aynı anda indirme sayısı"
                hint={'Bu sayıdan fazla indirme eklenirse "Sırada" durumunda bekler ve biri bitince kendiliğinden başlar.'}
              >
                <Segmented
                  cols="grid-cols-6"
                  value={settings.maxConcurrent}
                  options={CONCURRENT_OPTIONS.map((n) => ({ value: n, label: String(n) }))}
                  onChange={(n) => save({ maxConcurrent: n })}
                />
              </Row>
              <SwitchRow
                checked={settings.spreadIps}
                onChange={() => save({ spreadIps: !settings.spreadIps })}
                title="CDN sunucularına dağıt"
                hint="Büyük siteler aynı adı birden çok sunucuya (IP) çözer. Açıkken bağlantılar bu sunuculara paylaştırılır. Sunucu tek adreste duruyorsa bir fark yaratmaz."
              />
              {settings.spreadIps && (
                <Row
                  stacked
                  title="Kaç sunucuya bölünsün"
                  hint="Bağlantılar en fazla bu kadar farklı sunucuya (IP) paylaştırılır. Sunucu daha az adres veriyorsa o kadarı kullanılır; 1 seçilirse tek sunucu kullanılır."
                >
                  <Segmented
                    cols="grid-cols-6"
                    value={settings.spreadCount}
                    options={SPREAD_OPTIONS.map((n) => ({ value: n, label: String(n) }))}
                    onChange={(n) => save({ spreadCount: n })}
                  />
                </Row>
              )}
              <SwitchRow
                checked={settings.advancedAdd}
                onChange={() => save({ advancedAdd: !settings.advancedAdd })}
                title="Gelişmiş Seçenekler"
                hint="Açıkken indirme penceresinde “Ek indirme adresi” ile “Doğrulama ve giriş bilgisi” bölümleri görünür ve açık gelir."
              />
            </Card>

            <Card title="Hız ve zaman">
              <Row stacked title="Hız sınırı" hint="Tüm indirmelerin toplamı bu hızı aşmaz; internet bağlantınız başka işlere de kalır.">
                <Segmented
                  cols="grid-cols-4"
                  value={settings.speedLimitKbps}
                  options={SPEED_LIMITS.map((o) => ({ value: o.kbps, label: o.label }))}
                  onChange={(n) => save({ speedLimitKbps: n })}
                />
              </Row>
              <SwitchRow
                checked={settings.scheduleEnabled}
                onChange={() => save({ scheduleEnabled: !settings.scheduleEnabled })}
                title="Zamanlayıcı"
                hint="Açıkken indirmeler yalnızca seçtiğin saat aralığında çalışır; dışında bekler, aralık başlayınca kendiliğinden devam eder."
              />
              {settings.scheduleEnabled && (
                <div className="flex items-center gap-3 py-3.5 text-sm">
                  <input
                    type="time"
                    value={toTime(settings.scheduleStart)}
                    onChange={(e) => save({ scheduleStart: fromTime(e.target.value) })}
                    aria-label="Başlangıç saati"
                    className="h-10 flex-1 rounded-xl bg-inset px-3 outline-none"
                  />
                  <span className="text-mute">–</span>
                  <input
                    type="time"
                    value={toTime(settings.scheduleEnd)}
                    onChange={(e) => save({ scheduleEnd: fromTime(e.target.value) })}
                    aria-label="Bitiş saati"
                    className="h-10 flex-1 rounded-xl bg-inset px-3 outline-none"
                  />
                </div>
              )}
            </Card>

            <Card title="Ölçüm">
              <div className="py-3.5">
                <SpeedTest />
              </div>
            </Card>
          </>
        )}

        {tab === 'notifications' && (
          <>
            <Card title="Windows">
              <SwitchRow
                checked={settings.notifyOnComplete}
                onChange={() => save({ notifyOnComplete: !settings.notifyOnComplete })}
                title="İndirme tamamlandığında bildirim göster"
                hint="Bir indirme tamamlandığında Windows bildirimi gelir."
              />
            </Card>
            <Card title="Uygulama içi">
              <div className="py-3.5 text-xs leading-relaxed text-mute">
                Hangi olaylarda toast gösterilip geçmişe kaydedileceğini seçin. Tehdit bulundu ve özet uyuşmuyor uyarıları her zaman gösterilir.
              </div>
              {(
                [
                  ['downloadComplete', 'İndirme tamamlandı', 'Bir indirme bittiğinde bildirim gelir.'],
                  ['downloadFailed', 'İndirme hatası', 'Bir indirme başarısız olduğunda bildirim gelir.'],
                  ['hash', 'SHA-256 özeti', 'Özet hesaplandığında bildirim gelir.'],
                  ['verify', 'Özet doğrulama', 'Verdiğin beklenen özetle eşleşince bildirim gelir.'],
                  ['scan', 'Virüs taraması', 'Tarama temiz çıktığında ya da yapılamadığında bildirim gelir.'],
                ] as const
              ).map(([key, title, hint]) => (
                <SwitchRow
                  key={key}
                  checked={settings.notifyKinds[key]}
                  onChange={() => save({ notifyKinds: { ...settings.notifyKinds, [key]: !settings.notifyKinds[key] } })}
                  title={title}
                  hint={hint}
                />
              ))}
            </Card>
          </>
        )}

        {tab === 'browser' && (
          <>
            <Card title="Tarayıcı eklentisi">
              {extPath ? (
                <Row
                  stacked
                  title="Eklenti klasörü"
                  hint="Eklenti kurulumla birlikte bilgisayarınıza kopyalandı ve uygulama güncellendikçe kendiliğinden güncellenir. Chrome / Edge'e bir kez eklemek için chrome://extensions adresini açın, sağ üstten “Geliştirici modu”nu açın, “Paketlenmemiş öğe yükle”ye basın ve aşağıdaki klasörü seçin."
                >
                  <p className="break-all rounded-lg bg-inset px-2.5 py-1.5 text-xs text-mute select-text" title={extPath}>
                    {extPath}
                  </p>
                  <button
                    type="button"
                    onClick={() => void api.openExtensionFolder()}
                    className="flex h-10 w-full items-center justify-center gap-2 rounded-2xl bg-inset text-sm font-medium transition-colors hover:bg-fill"
                  >
                    <Puzzle size={15} />
                    Eklenti klasörünü aç
                  </button>
                </Row>
              ) : (
                <Row showHint title="Eklenti klasörü" hint="Eklenti klasörü bulunamadı." />
              )}
            </Card>
            <Card title="Ek indirme adresleri">
              <Row
                showHint
                title="Ek indirme adresleri"
                hint={'Aynı dosya başka sitelerde de duruyorsa, İndirme › Bağlantılar altından "Gelişmiş Seçenekler"i açıp indirmeyi eklerken "Ek indirme adresi" bölümünden girebilirsiniz; dosya birden fazla siteden aynı anda indirilir.'}
              />
            </Card>
          </>
        )}

        {tab === 'about' && (
          <>
          <Card title="Güncellemeler">
            <Row
              stacked
              showHint
              title={appVersion ? `Kurulu sürüm: v${appVersion}` : 'İndirme Yöneticisi'}
              hint={inTauri ? updateNote : 'Sürüm bilgisi yalnızca kurulu uygulamada görünür.'}
            >
              {inTauri && (
                <button
                  type="button"
                  disabled={updateBusy}
                  onClick={() => void checkForUpdatesNow()}
                  className="flex h-10 w-full items-center justify-center gap-2 rounded-2xl bg-inset text-sm font-medium transition-colors hover:bg-fill disabled:opacity-60"
                >
                  <RefreshCw size={15} className={clsx(updateBusy && 'animate-spin')} />
                  Güncellemeleri denetle
                </button>
              )}
            </Row>
          </Card>
          <Card title="Sürüm geçmişi">
            <ReleaseHistory currentVersion={appVersion} />
          </Card>
          </>
        )}
      </div>
        </Describe.Provider>
        </ActivePart.Provider>
      </div>
          <SettingsPreview tab={tab} version={appVersion} extPath={extPath} currentDir={currentDir} description={described?.page === page ? described : null} />
        </div>
      </div>
    </div>
  )
}
