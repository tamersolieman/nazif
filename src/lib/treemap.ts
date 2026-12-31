export type Box = { x: number; y: number; w: number; h: number }

/** Splits a box into areas proportional to the values (biggest first). Units are percent. */
export function treemap(values: number[], box: Box = { x: 0, y: 0, w: 100, h: 100 }, ratio = 1.6): Box[] {
  if (values.length < 2) return values.map(() => box)
  const sum = values.reduce((a, b) => a + b, 0)
  let cut = 1, first = values[0]
  while (cut < values.length - 1 && Math.abs(sum / 2 - (first + values[cut])) < Math.abs(sum / 2 - first)) first += values[cut++]
  const share = sum ? first / sum : cut / values.length
  // Cut across the longer side; `ratio` is how much wider than tall the whole map is.
  const wide = box.w * ratio >= box.h
  const a = wide ? { ...box, w: box.w * share } : { ...box, h: box.h * share }
  const b = wide ? { ...box, x: box.x + a.w, w: box.w - a.w } : { ...box, y: box.y + a.h, h: box.h - a.h }
  return [...treemap(values.slice(0, cut), a, ratio), ...treemap(values.slice(cut), b, ratio)]
}
