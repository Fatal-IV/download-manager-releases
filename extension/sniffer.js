// Ağ yanıtlarından video akışlarını ayıklayan saf mantık (DOM/chrome API'si kullanmaz).

const MIN_BYTES = 102400
const SEGMENT_EXT = new Set(['ts', 'm4s', 'aac'])
const FILE_EXT = new Set(['mp4', 'webm', 'mkv', 'mov', 'flv', 'm4v'])
const HLS_TYPES = ['application/vnd.apple.mpegurl', 'application/x-mpegurl']

function pathOf(url) {
  try {
    const u = new URL(url)
    return { host: u.host, path: u.pathname }
  } catch {
    return null
  }
}

/** @returns {'hls'|'dash'|'file'|null} */
export function classify(url, contentType, size) {
  if (/^(blob|data):/i.test(url)) return null
  const p = pathOf(url)
  if (!p) return null
  const ext = (p.path.match(/\.([a-z0-9]+)$/i)?.[1] || '').toLowerCase()
  if (SEGMENT_EXT.has(ext)) return null
  const type = (contentType || '').split(';')[0].trim().toLowerCase()

  let kind = null
  if (ext === 'm3u8' || HLS_TYPES.includes(type)) kind = 'hls'
  else if (ext === 'mpd' || type === 'application/dash+xml') kind = 'dash'
  else if (FILE_EXT.has(ext) || type.startsWith('video/') || type.startsWith('audio/')) kind = 'file'
  if (!kind) return null

  if (kind === 'file' && size >= 0 && size < MIN_BYTES) return null
  return kind
}

export function normalizeKey(url) {
  const p = pathOf(url)
  return p ? p.host + p.path : url
}

export function addCapture(list, c) {
  const key = normalizeKey(c.url)
  const i = list.findIndex((x) => normalizeKey(x.url) === key)
  if (i < 0) return [...list, c]
  const old = list[i]
  const next = [...list]
  next[i] = { ...old, ...c, size: Math.max(old.size, c.size) }
  return next
}

/** Content-Range toplamı varsa onu, yoksa Content-Length'i döndürür; bilinmiyorsa -1. */
export function parseSize(headers) {
  const get = (n) => headers.find((h) => h.name.toLowerCase() === n)?.value
  const total = get('content-range')?.match(/\/(\d+)\s*$/)?.[1]
  if (total) return Number(total)
  const len = get('content-length')
  return len && /^\d+$/.test(len) ? Number(len) : -1
}

// Master listenin altındaki kalite/ses varyantı adları (sublist_2, chunklist_w1, index_1080p, 720p, audio_en...).
const VARIANT_NAME = /^(sublist|chunklist|variant|media|playlist_?\d|index_?\d|stream_?\d|aud|audio|vid|video)[_\-\d.]|^\d{3,4}p\b/i

function dirAndName(url) {
  try {
    const { host, pathname } = new URL(url)
    const i = pathname.lastIndexOf('/')
    return { dir: host + pathname.slice(0, i), name: pathname.slice(i + 1) }
  } catch {
    return { dir: url, name: url }
  }
}

/**
 * Kullanıcıya gösterilecek kayıtlar. Aynı klasörde master benzeri bir HLS/DASH listesi varken onun
 * varyantlarını (yalnız görüntü ya da yalnız ses) gizler: tek başına indirilirse sesi eksik olur.
 */
export function primaryCaptures(list) {
  const adaptive = (c) => c.kind === 'hls' || c.kind === 'dash'
  const hasMaster = new Set()
  for (const c of list) {
    const { dir, name } = dirAndName(c.url)
    if (adaptive(c) && !VARIANT_NAME.test(name)) hasMaster.add(dir)
  }
  return list.filter((c) => {
    if (!adaptive(c)) return true
    const { dir, name } = dirAndName(c.url)
    return !(VARIANT_NAME.test(name) && hasMaster.has(dir))
  })
}
