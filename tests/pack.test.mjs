import test from 'node:test'
import assert from 'node:assert/strict'
import { pack } from '../src/lib/pack.ts'

const inside = (circles, w, h) => circles.every((c) => [c.x, c.y, c.r].every(Number.isFinite) && c.x - c.r >= -1e-6 && c.x + c.r <= w + 1e-6 && c.y - c.r >= -1e-6 && c.y + c.r <= h + 1e-6)

test('circles stay inside the space, also for zero and equal values', () => {
  for (const values of [[5, 3, 1], [0, 0, 0], [7, 7, 7, 7], [1], [100, 0, 0]]) assert.ok(inside(pack(values, 600, 300), 600, 300), String(values))
  assert.deepEqual(pack([], 600, 300), [])
  assert.deepEqual(pack([1], 0, 300), [{ x: 0, y: 0, r: 0 }])
})
