import { test } from 'node:test'
import assert from 'node:assert/strict'
import { pickFocus } from '../src/lib/focus.ts'
import type { Download, DownloadStatus } from '../src/types.ts'

const dl = (id: string, status: DownloadStatus, addedAt: number) => ({ id, status, addedAt }) as Download
const two = [dl('a', 'downloading', 1), dl('b', 'downloading', 2)]

test('seçim yoksa en yeni inen', () => assert.equal(pickFocus(two, null, 'all')?.id, 'b'))
test('seçilen inen dosya', () => assert.equal(pickFocus(two, 'a', 'all')?.id, 'a'))
test('seçilen artık inmiyorsa inene döner', () =>
  assert.equal(pickFocus([dl('a', 'paused', 1), dl('b', 'downloading', 2)], 'a', 'all')?.id, 'b'))
test('inen yoksa panel yok', () => assert.equal(pickFocus([dl('a', 'completed', 1)], null, 'all'), null))
test('tamamlananlar süzgecinde panel yok', () => assert.equal(pickFocus(two, null, 'completed'), null))
test('boş liste', () => assert.equal(pickFocus([], 'yok', 'active'), null))
