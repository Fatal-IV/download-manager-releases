import test from 'node:test'
import assert from 'node:assert/strict'
import { classify, normalizeKey, addCapture, parseSize } from './sniffer.js'

test('HLS uzantısı sorgu parametresiyle de hls sayılır', () => {
  assert.equal(classify('https://a.com/x.m3u8?t=1', '', -1), 'hls')
})
test('mpd dash sayılır', () => {
  assert.equal(classify('https://a.com/x.mpd', '', -1), 'dash')
})
test('büyük mp4 dosya sayılır', () => {
  assert.equal(classify('https://a.com/x.mp4', '', 5_000_000), 'file')
})
test('100 KB altı mp4 elenir', () => {
  assert.equal(classify('https://a.com/x.mp4', '', 50_000), null)
})
test('boyutu bilinmeyen mp4 elenmez', () => {
  assert.equal(classify('https://a.com/x.mp4', '', -1), 'file')
})
test('ts ve m4s parçaları elenir', () => {
  assert.equal(classify('https://a.com/seg1.ts', 'video/mp2t', 9_000_000), null)
  assert.equal(classify('https://a.com/seg1.m4s', 'video/mp4', 9_000_000), null)
  assert.equal(classify('https://a.com/a.aac', 'audio/aac', 9_000_000), null)
})
test('blob ve data adresleri elenir', () => {
  assert.equal(classify('blob:https://a.com/uuid', 'video/mp4', 9_000_000), null)
  assert.equal(classify('data:video/mp4;base64,AAAA', 'video/mp4', -1), null)
})
test('uzantısız adres Content-Type ile yakalanır', () => {
  assert.equal(classify('https://a.com/stream/123', 'video/mp4', 9_000_000), 'file')
  assert.equal(classify('https://a.com/s', 'application/vnd.apple.mpegurl', -1), 'hls')
  assert.equal(classify('https://a.com/s', 'application/x-mpegURL; charset=utf-8', -1), 'hls')
  assert.equal(classify('https://a.com/s', 'application/dash+xml', -1), 'dash')
})
test('ilgisiz içerik elenir', () => {
  assert.equal(classify('https://a.com/index.html', 'text/html', 9_000_000), null)
})

const cap = (url, size = 1_000_000) => ({ url, kind: 'file', size, tabId: 1, frameUrl: '', pageTitle: '', time: 0 })
test('aynı yol farklı sorgu tek kayıt olur ve en yeni URL kalır', () => {
  let l = addCapture([], cap('https://a.com/v.mp4?token=1', 100))
  l = addCapture(l, cap('https://a.com/v.mp4?token=2', 900))
  assert.equal(l.length, 1)
  assert.equal(l[0].url, 'https://a.com/v.mp4?token=2')
  assert.equal(l[0].size, 900)
})
test('farklı yol ayrı kayıt olur', () => {
  let l = addCapture([], cap('https://a.com/v.mp4'))
  l = addCapture(l, cap('https://a.com/w.mp4'))
  assert.equal(l.length, 2)
})
test('normalizeKey sorguyu atar', () => {
  assert.equal(normalizeKey('https://a.com/v.mp4?x=1'), 'a.com/v.mp4')
})

test('parseSize Content-Range toplamını tercih eder', () => {
  assert.equal(parseSize([{ name: 'content-range', value: 'bytes 0-99/5000000' }, { name: 'Content-Length', value: '100' }]), 5000000)
})
test('parseSize yalnız Content-Length', () => {
  assert.equal(parseSize([{ name: 'CONTENT-LENGTH', value: '123' }]), 123)
})
test('parseSize başlık yoksa -1', () => {
  assert.equal(parseSize([]), -1)
})

import { primaryCaptures } from './sniffer.js'
const hls = (u) => ({ url: u, kind: 'hls', size: -1, tabId: 1, frameUrl: '', pageTitle: '', time: 0 })
const B = 'https://srv12.cdn.shop/hls/film.mp4/txt/'

test('master varsa sublist_* varyantları gizlenir', () => {
  const l = [hls(B + 'master.txt'), hls(B + 'sublist_2.txt'), hls(B + 'sublist_aud1.txt')]
  assert.deepEqual(primaryCaptures(l).map((c) => c.url), [B + 'master.txt'])
})
test('yalnız varyant yakalandıysa gösterilir', () => {
  const l = [hls(B + 'sublist_2.txt')]
  assert.equal(primaryCaptures(l).length, 1)
})
test('aynı klasördeki iki ayrı bölüm gizlenmez', () => {
  const l = [hls('https://a.com/hls/ep1.m3u8'), hls('https://a.com/hls/ep2.m3u8')]
  assert.equal(primaryCaptures(l).length, 2)
})
test('farklı klasörlerdeki listeler birbirini gizlemez', () => {
  const l = [hls('https://a.com/x/master.m3u8'), hls('https://a.com/y/chunklist_1.m3u8')]
  assert.equal(primaryCaptures(l).length, 2)
})
test('dosya türündeki kayıtlar etkilenmez', () => {
  const f = { ...hls('https://a.com/v/sublist_1.mp4'), kind: 'file' }
  assert.equal(primaryCaptures([hls('https://a.com/v/master.m3u8'), f]).length, 2)
})
