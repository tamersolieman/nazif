import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const load = (l) => JSON.parse(readFileSync(new URL(`../src/locales/${l}.json`, import.meta.url)))

test('Arabic and English have the same, non-empty labels', () => {
  const en = load('en'), ar = load('ar')
  assert.deepEqual(Object.keys(ar).sort(), Object.keys(en).sort())
  for (const v of [...Object.values(en), ...Object.values(ar)]) assert.ok(v.trim())
})
