import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { SETTING_ENTRIES, searchSettings } from '../src/lib/settingsSearch.ts'

test('boş arama sonuç vermez', () => assert.deepEqual(searchSettings('  '), []))
test('Türkçe büyük harfle bulur', () => assert.equal(searchSettings('VİRÜS TARAMASI')[0].title, 'Bitince virüs taraması'))
test('sonuç doğru sekmeyi gösterir', () => assert.equal(searchSettings('hız sınırı')[0].tab, 'transfer'))
test('eşleşme yoksa boş', () => assert.deepEqual(searchSettings('qqqq'), []))
test('listedeki her başlık ayar ekranında var', () => {
  const screen = readFileSync(new URL('../src/components/SettingsDialog.tsx', import.meta.url), 'utf8')
  for (const e of SETTING_ENTRIES) assert.ok(screen.includes(e.title), e.title)
})
test('sonuç doğru alt kategoriyi gösterir', () => assert.equal(searchSettings('windows ile')[0].part, 'Başlangıç'))
test('Windows bildirimi yeni adıyla bulunur', () =>
  assert.equal(searchSettings('tamamlandığında')[0]?.title, 'İndirme tamamlandığında bildirim göster'))
test('gelişmiş seçenekler anahtarı Bağlantılar altında bulunur', () =>
  assert.equal(searchSettings('gelişmiş seçenekler')[0]?.part, 'Bağlantılar'))
