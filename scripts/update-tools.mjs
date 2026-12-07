// yt-dlp ve ffmpeg için sabitlenmiş sürüm/adres/SHA-256 bilgisini `tools.json` dosyasına yazar.
// Kullanım: node scripts/update-tools.mjs [--check]
//   (bayraksız) en son sürümleri indirir, özetleri çıkarır, kaynaklar birbiriyle uyuşmazsa durur.
//   --check     yalnızca tools.json'daki sürümlerin hâlâ en son sürüm olup olmadığını söyler.
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const out = fileURLToPath(new URL('../tools.json', import.meta.url))
const ua = { 'User-Agent': 'IndirmeYoneticisi-update-tools' }

async function json(url) {
  const r = await fetch(url, { headers: ua })
  if (!r.ok) throw new Error(`${url}: ${r.status}`)
  return r.json()
}
async function bytes(url, ms = 300_000) {
  const r = await fetch(url, { headers: ua, signal: AbortSignal.timeout(ms) })
  if (!r.ok) throw new Error(`${url}: ${r.status}`)
  return Buffer.from(await r.arrayBuffer())
}
const sha = (b) => createHash('sha256').update(b).digest('hex')

const ytRel = await json('https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest')
const ffRel = await json('https://api.github.com/repos/GyanD/codexffmpeg/releases/latest')
const ytVer = ytRel.tag_name
const ffAsset = ffRel.assets.find((a) => a.name.endsWith('essentials_build.zip'))
if (!ffAsset) throw new Error('ffmpeg essentials zip bulunamadı')
const ffVer = ffRel.tag_name

if (process.argv.includes('--check')) {
  const cur = JSON.parse(readFileSync(out, 'utf8'))
  const old = []
  if (cur.ytdlp.version !== ytVer) old.push(`yt-dlp ${cur.ytdlp.version} -> ${ytVer}`)
  if (cur.ffmpeg.version !== ffVer) old.push(`ffmpeg ${cur.ffmpeg.version} -> ${ffVer}`)
  console.log(old.length ? `Güncel değil: ${old.join(', ')}` : 'tools.json güncel.')
  process.exit(old.length ? 1 : 0)
}

// yt-dlp: indirilen dosyanın özeti, yayıncının SHA2-256SUMS dosyasıyla eşleşmeli.
const ytUrl = `https://github.com/yt-dlp/yt-dlp/releases/download/${ytVer}/yt-dlp.exe`
const yt = await bytes(ytUrl)
const sums = (await bytes(`https://github.com/yt-dlp/yt-dlp/releases/download/${ytVer}/SHA2-256SUMS`)).toString()
const listed = sums.split('\n').map((l) => l.trim().split(/\s+/)).find((p) => p[1]?.replace('*', '') === 'yt-dlp.exe')?.[0]
if (listed !== sha(yt)) throw new Error(`yt-dlp özeti SHA2-256SUMS ile uyuşmuyor (${listed} / ${sha(yt)})`)

// ffmpeg: GitHub yansısı ile gyan.dev'deki sürümlü dosya aynı özeti vermeli.
const ffUrls = [
  ffAsset.browser_download_url,
  `https://www.gyan.dev/ffmpeg/builds/packages/${ffAsset.name}`,
]
const first = await bytes(ffUrls[0])
const hashes = [sha(first)]
const size = first.length
// Yedek kaynak yavaş olabilir; ulaşılamazsa uyarı verilir, ama ulaşılıp uyuşmazsa durulur.
try {
  hashes.push(sha(await bytes(ffUrls[1], 240_000)))
} catch (e) {
  console.warn(`UYARI: yedek kaynak doğrulanamadı (${e.message}); yalnızca GitHub kaynağına güveniliyor.`)
}
if (new Set(hashes).size !== 1) throw new Error(`ffmpeg kaynakları uyuşmuyor: ${hashes.join(' / ')}`)

const tools = {
  ytdlp: { version: ytVer, url: ytUrl, sha256: sha(yt), size: yt.length },
  ffmpeg: { version: ffVer, urls: ffUrls, sha256: hashes[0], size },
}
writeFileSync(out, JSON.stringify(tools, null, 2) + '\n')
console.log(`yazıldı: yt-dlp ${ytVer}, ffmpeg ${ffVer}`)
