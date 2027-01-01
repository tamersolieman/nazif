import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const load = (l) => JSON.parse(readFileSync(new URL(`../src/locales/${l}.json`, import.meta.url)))

test('Arabic and English have the same, non-empty labels', () => {
  const en = load('en'), ar = load('ar')
  assert.deepEqual(Object.keys(ar).sort(), Object.keys(en).sort())
  for (const v of [...Object.values(en), ...Object.values(ar)]) assert.ok(v.trim())
})

test('Windows replacements exist in both languages and only for real labels', () => {
  const base = load('en'), en = load('windows.en'), ar = load('windows.ar')
  assert.deepEqual(Object.keys(ar).sort(), Object.keys(en).sort())
  for (const [k, v] of [...Object.entries(en), ...Object.entries(ar)]) {
    assert.ok(k in base, k)
    assert.ok(v.trim())
    // The same blanks to fill in as the label it replaces.
    assert.deepEqual(v.match(/\{\w+\}/g), base[k].match(/\{\w+\}/g), k)
  }
})
