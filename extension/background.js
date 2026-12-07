import { classify, addCapture, parseSize, primaryCaptures } from './sniffer.js'

const APP = 'http://127.0.0.1:38653'
const MAX_RECENT = 5

// POST ile üretilen indirmeler (ör. Google yedek kodları) aynı adrese GET ile yeniden istenemez (405).
// Bu adresleri kısa süre hatırlayıp tarayıcının kendi indirmesine bırakırız.
const postedUrls = new Map()
chrome.webRequest.onBeforeRequest.addListener(
  (d) => {
    if (d.method !== 'GET' && d.method !== 'HEAD') postedUrls.set(d.url, Date.now())
  },
  { urls: ['<all_urls>'] },
)
function wasPosted(...urls) {
  const now = Date.now()
  for (const [u, t] of postedUrls) if (now - t > 60_000) postedUrls.delete(u)
  return urls.some((u) => u && postedUrls.has(u))
}

async function settings() {
  const { enabled = true, minMb = 0 } = await chrome.storage.local.get(['enabled', 'minMb'])
  return { enabled, minBytes: minMb * 1024 * 1024 }
}

async function appRunning() {
  try {
    const r = await fetch(`${APP}/ping`, { signal: AbortSignal.timeout(1500) })
    return r.ok
  } catch {
    return false
  }
}

async function cookieHeader(url) {
  try {
    const cookies = await chrome.cookies.getAll({ url })
    return cookies.map((c) => `${c.name}=${c.value}`).join('; ')
  } catch {
    return ''
  }
}

function nameOf(url, filename) {
  const raw = filename || decodeURIComponent(new URL(url).pathname.split('/').filter(Boolean).pop() || url)
  return raw.split(/[\\/]/).pop()
}

async function remember(url, filename) {
  const { recent = [] } = await chrome.storage.local.get('recent')
  recent.unshift({ name: nameOf(url, filename), url, time: Date.now() })
  await chrome.storage.local.set({ recent: recent.slice(0, MAX_RECENT) })
}

async function send({ url, filename, referrer }) {
  const body = {
    url,
    filename,
    referrer,
    userAgent: navigator.userAgent,
    cookie: await cookieHeader(url),
  }
  const r = await fetch(`${APP}/add`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  })
  if (r.ok) {
    await remember(url, filename)
    chrome.action.setBadgeText({ text: '' })
  }
  return r.ok
}

function flagAppClosed() {
  chrome.action.setBadgeBackgroundColor({ color: '#ff6b6b' })
  chrome.action.setBadgeText({ text: '!' })
}

chrome.downloads.onCreated.addListener(async (item) => {
  try {
    const { enabled, minBytes } = await settings()
    if (!enabled) return
    const url = item.finalUrl || item.url
    if (!/^https?:/.test(url)) return // blob:, data: vb. tarayıcıda kalır
    if (wasPosted(item.url, item.finalUrl)) return
    // Boyut henüz bilinmiyorsa (0 ya da -1) küçük dosya varsayamayız; devral.
    if (minBytes > 0 && item.totalBytes > 0 && item.totalBytes < minBytes) return
    if (!(await appRunning())) {
      flagAppClosed() // uygulama kapalıysa tarayıcı kendi indirsin
      return
    }
    if (await send({ url, referrer: item.referrer })) {
      await chrome.downloads.cancel(item.id)
      await chrome.downloads.erase({ id: item.id })
    }
  } catch (e) {
    console.warn('İndirme devredilemedi', e)
  }
})

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: 'dm-link',
    title: 'İndirme Yöneticisi ile indir',
    contexts: ['link', 'video', 'audio', 'image'],
  })
})

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const url = info.linkUrl || info.srcUrl
  if (!url || !/^https?:/.test(url)) return
  if (!(await appRunning())) {
    flagAppClosed()
    return
  }
  await send({ url, referrer: tab?.url })
})

// ---- Video yakalama ----
// Sekme başına yakalananlar storage.session'da tutulur; eşzamanlı yazımlar sıraya alınır.
const capKey = (tabId) => `caps:${tabId}`
let queue = Promise.resolve()

async function getCaps(tabId) {
  const o = await chrome.storage.session.get(capKey(tabId))
  return o[capKey(tabId)] || []
}

async function showBadge(tabId, n) {
  try {
    await chrome.action.setBadgeBackgroundColor({ color: '#5865f2', tabId })
    await chrome.action.setBadgeText({ text: n ? String(n) : '', tabId })
  } catch {
    /* sekme kapanmış olabilir */
  }
}

function record(details) {
  const kind = classify(
    details.url,
    details.responseHeaders?.find((h) => h.name.toLowerCase() === 'content-type')?.value || '',
    parseSize(details.responseHeaders || []),
  )
  if (!kind) return
  queue = queue
    .then(async () => {
      const tab = await chrome.tabs.get(details.tabId).catch(() => null)
      const list = addCapture(await getCaps(details.tabId), {
        url: details.url,
        kind,
        size: parseSize(details.responseHeaders || []),
        tabId: details.tabId,
        frameUrl: details.documentUrl || details.initiator || '',
        pageTitle: tab?.title || '',
        time: Date.now(),
      })
      await chrome.storage.session.set({ [capKey(details.tabId)]: list })
      await showBadge(details.tabId, primaryCaptures(list).length)
    })
    .catch((e) => console.warn('Yakalama kaydedilemedi', e))
}

chrome.webRequest.onResponseStarted.addListener(
  (d) => {
    if (d.tabId >= 0) record(d)
  },
  { urls: ['<all_urls>'] },
  ['responseHeaders'],
)

function clearTab(tabId) {
  queue = queue.then(async () => {
    await chrome.storage.session.remove(capKey(tabId))
    await showBadge(tabId, 0)
  })
}
chrome.tabs.onRemoved.addListener(clearTab)
chrome.tabs.onUpdated.addListener((tabId, change) => {
  if (change.url) clearTab(tabId)
})

async function downloadCapture(c) {
  if (!(await appRunning())) {
    flagAppClosed()
    return { ok: false, error: 'Uygulama açık değil' }
  }
  try {
    const r = await fetch(`${APP}/add-video`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        url: c.url,
        title: c.pageTitle,
        referrer: c.frameUrl,
        cookie: await cookieHeader(c.url),
        userAgent: navigator.userAgent,
        quality: 'best',
      }),
    })
    if (!r.ok) return { ok: false, error: (await r.text()) || `HTTP ${r.status}` }
    await remember(c.url, c.pageTitle)
    return { ok: true }
  } catch (e) {
    return { ok: false, error: e.message }
  }
}

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  if (msg?.type === 'captures') {
    queue.then(() => getCaps(msg.tabId)).then((l) => reply(primaryCaptures(l)))
    return true
  }
  if (msg?.type === 'download') {
    downloadCapture(msg.capture).then(reply)
    return true
  }
})
