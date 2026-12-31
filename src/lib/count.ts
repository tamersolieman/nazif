import { size } from './scan.svelte'

/** Writes a size into the element, counting up to it. */
export const count = (bytes: number) => (node: HTMLElement) => {
  if (document.hidden || matchMedia('(prefers-reduced-motion: reduce)').matches) { node.textContent = size(bytes); return }
  let frame = 0
  const start = performance.now()
  const step = (now: number) => {
    const k = Math.max(0, Math.min(1, (now - start) / 1100))
    node.textContent = size(bytes * (1 - (1 - k) ** 3))
    if (k < 1) frame = requestAnimationFrame(step)
  }
  step(start)
  return () => cancelAnimationFrame(frame)
}
