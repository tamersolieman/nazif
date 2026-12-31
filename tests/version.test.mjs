import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), 'utf8')
const { version } = JSON.parse(read('package.json'))

test('the version, the change log and the app notes agree', () => {
  const [latest] = JSON.parse(read('src/changelog.json'))
  assert.equal(latest.version, version)
  assert.equal(latest.en.length, latest.ar.length)
  assert.ok(read('CHANGELOG.md').includes(`## ${version} (${latest.date})`))
  assert.ok(read('src-tauri/Cargo.toml').includes(`\nversion = "${version}"`))
})
