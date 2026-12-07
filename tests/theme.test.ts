import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const css = readFileSync(new URL('../src/index.css', import.meta.url), 'utf8')

function tokens(opening: string): Record<string, string> {
  const start = css.indexOf(opening)
  const block = css.slice(start, css.indexOf('}', start))
  return Object.fromEntries([...block.matchAll(/--color-([\w-]+):\s*(#[0-9a-f]{6})\b/gi)].map((m) => [m[1], m[2].toLowerCase()]))
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}

for (const [name, opening, accent] of [
  ['koyu', '@theme {', '#5ea2ff'],
  ['açık', ":root[data-theme='light'] {", '#0a5fd6'],
]) {
  test(`${name} tema: vurgu rengi ve metin karşıtlığı`, () => {
    const t = tokens(opening)
    assert.equal(t.accent, accent)
    const pairs = ['ink', 'mute', 'ok', 'warn', 'bad', 'accent'].flatMap((fg) => [[fg, 'bg'], [fg, 'panel']])
    pairs.push(['on-accent', 'accent'])
    for (const [fg, bg] of pairs) {
      assert.ok(t[fg] && t[bg], `${fg}/${bg} tanımlı değil`)
      assert.ok(contrast(t[fg], t[bg]) >= 4.5, `${fg} / ${bg} = ${contrast(t[fg], t[bg]).toFixed(2)}`)
    }
  })
}
