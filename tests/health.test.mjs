import test from 'node:test'
import assert from 'node:assert/strict'
import { checks, verdict } from '../src/lib/health.ts'

const mac = (over = {}) => ({ storage: { free: 20, total: 100 }, battery: { capacity: 80, cycles: 1 }, memory: { pressure: 'good' }, backup: { state: 'done', days: 7 }, disk: true, uptime_days: 14, ...over })
const level = (name, over) => checks(mac(over)).find(([c]) => c === name)?.[1]

test('each check changes colour at its limit', () => {
  assert.equal(verdict(checks(mac())), 'good')
  assert.deepEqual([19, 10, 9].map((free) => level('storage', { storage: { free, total: 100 } })), ['look', 'look', 'act'])
  assert.deepEqual([8, 30, 31].map((days) => level('backup', { backup: { state: 'done', days } })), ['look', 'look', 'act'])
  assert.equal(level('backup', { backup: { state: 'none' } }), 'look')
  assert.equal(level('battery', { battery: { capacity: 79 } }), 'look')
  assert.equal(level('uptime', { uptime_days: 15 }), 'look')
  assert.equal(level('disk', { disk: false }), 'act')
  assert.equal(verdict(checks(mac({ memory: { pressure: 'act' } }))), 'act')
})

test('what cannot be read is left out of the verdict, and no battery means no check', () => {
  const list = checks(mac({ backup: { state: 'unknown' }, battery: null, storage: null }))
  assert.equal(list.length, 5)
  assert.equal(verdict(list), 'good')
})
