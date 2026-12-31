// Sparks for scanning and cleaning. The canvas exists only while something is flying.
type Part = { x: number; y: number; vx: number; vy: number; tx?: number; ty?: number; life: number; d: number; r: number; c: string; star?: boolean }
const COLOURS = ['#ffffff', '#ffd27a', '#9fe8ff', '#b8f5d2']
const still = () => document.hidden || matchMedia('(prefers-reduced-motion: reduce)').matches
let parts: Part[] = []
let canvas: HTMLCanvasElement | null = null
let frame = 0

function run() {
  if (frame) return
  canvas = document.createElement('canvas')
  canvas.setAttribute('aria-hidden', 'true')
  canvas.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;pointer-events:none;z-index:8'
  canvas.width = innerWidth * devicePixelRatio
  canvas.height = innerHeight * devicePixelRatio
  document.body.append(canvas)
  const cx = canvas.getContext('2d')!
  const step = () => {
    cx.setTransform(devicePixelRatio, 0, 0, devicePixelRatio, 0, 0)
    cx.clearRect(0, 0, innerWidth, innerHeight)
    parts = parts.filter((p) => (p.life -= p.d) > 0)
    for (const p of parts) {
      if (p.tx !== undefined && p.ty !== undefined) {
        p.x += (p.tx - p.x) * 0.075 + (p.ty - p.y) * 0.02
        p.y += (p.ty - p.y) * 0.075 - (p.tx - p.x) * 0.02
      } else {
        p.vx *= 0.97
        p.vy = p.vy * 0.97 + 0.17
        p.x += p.vx
        p.y += p.vy
      }
      cx.globalAlpha = Math.min(1, p.life * 1.6)
      cx.fillStyle = p.c
      cx.beginPath()
      if (p.star) {
        const r = p.r * 2
        cx.moveTo(p.x, p.y - r)
        for (const [x, y] of [[r, 0], [0, r], [-r, 0], [0, -r]]) cx.quadraticCurveTo(p.x, p.y, p.x + x, p.y + y)
      } else cx.arc(p.x, p.y, p.r * p.life, 0, 6.29)
      cx.fill()
    }
    if (parts.length) frame = requestAnimationFrame(step)
    else { canvas?.remove(); canvas = null; frame = 0 }
  }
  frame = requestAnimationFrame(step)
}

/** A star burst. */
export function burst(x: number, y: number, n = 110) {
  if (still()) return
  for (let i = 0; i < n; i++) {
    const a = Math.random() * 6.28, v = 2 + Math.random() * 9
    parts.push({ x, y, vx: Math.cos(a) * v, vy: Math.sin(a) * v - 2, life: 1, d: 0.008 + Math.random() * 0.014, r: 2 + Math.random() * 5, c: COLOURS[i % 4], star: i % 5 === 0 })
  }
  run()
}

/** A few particles pulled inward to a point. */
export function pull(tx: number, ty: number) {
  if (still()) return
  for (let i = 0; i < 4; i++) {
    const a = Math.random() * 6.28, far = 320 + Math.random() * 220
    parts.push({ x: tx + Math.cos(a) * far, y: ty + Math.sin(a) * far * 0.65, vx: 0, vy: 0, tx, ty, life: 1, d: 0.028, r: 2 + Math.random() * 4, c: COLOURS[i % 4] })
  }
  run()
}
