export type Circle = { x: number; y: number; r: number }

/** Packs circles, biggest first, with areas that follow the values, and fits them into width by height. */
export function pack(values: number[], width: number, height: number): Circle[] {
  if (!values.length || width <= 0 || height <= 0) return values.map(() => ({ x: 0, y: 0, r: 0 }))
  const top = Math.max(...values) || 1
  // A floor keeps small folders large enough to read and press.
  const radii = values.map((v) => Math.max(Math.sqrt(v / top), 0.24))
  const order = radii.map((_, i) => i).sort((a, b) => radii[b] - radii[a])
  const placed: (Circle & { i: number })[] = []
  const gap = 0.03
  const stretch = (height / width) ** 2
  for (const i of order) {
    const r = radii[i]
    const tries: [number, number][] = placed.length ? [] : [[0, 0]]
    for (const a of placed) {
      // Around each circle, then tight into the space between two.
      for (let k = 0; k < 24; k++) { const d = a.r + r + gap; tries.push([a.x + d * Math.cos((k * Math.PI) / 12), a.y + d * Math.sin((k * Math.PI) / 12)]) }
      for (const b of placed) {
        if (a === b) continue
        const da = a.r + r + gap, db = b.r + r + gap, dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy)
        if (!d || d > da + db) continue
        const along = (da * da - db * db + d * d) / (2 * d), off = Math.sqrt(Math.max(0, da * da - along * along))
        tries.push([a.x + (along * dx - off * dy) / d, a.y + (along * dy + off * dx) / d])
      }
    }
    let best: [number, number] = tries[0], score = Infinity
    for (const [x, y] of tries) {
      const value = x * x * stretch + y * y
      if (value < score && placed.every((p) => Math.hypot(p.x - x, p.y - y) >= p.r + r + gap - 1e-9)) { best = [x, y]; score = value }
    }
    placed.push({ i, x: best[0], y: best[1], r })
  }
  const left = Math.min(...placed.map((p) => p.x - p.r)), right = Math.max(...placed.map((p) => p.x + p.r))
  const up = Math.min(...placed.map((p) => p.y - p.r)), down = Math.max(...placed.map((p) => p.y + p.r))
  const scale = Math.min(width / (right - left), height / (down - up))
  const out: Circle[] = []
  for (const p of placed) out[p.i] = { x: (p.x - (left + right) / 2) * scale + width / 2, y: (p.y - (up + down) / 2) * scale + height / 2, r: p.r * scale }
  return out
}
