// One main colour per section, from the Tamer Solieman design system.
// rose, indigo, teal, cocoa and violet are additions chosen to sit beside it.
export const MAIN = {
  home: '#2e739e', // blue-600
  cleanup: '#3f9d6d', // success
  privacy: '#a8567a', // rose
  performance: '#d99a3e', // amber-500
  apps: '#5468a8', // indigo
  files: '#2f8a8f', // teal
  organize: '#8c6a52', // cocoa
  space: '#7562a3', // violet
  tools: '#5a6873', // neutral-600
  history: '#b97b28', // amber-600
} as const
export type Section = keyof typeof MAIN

const INK = '#14181b' // neutral-950
const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))
/** `from` moved `amount` (0 to 1) of the way towards `to`. */
export function mix(from: string, to: string, amount: number) {
  const b = rgb(to)
  return '#' + rgb(from).map((v, i) => Math.round(v + (b[i] - v) * amount).toString(16).padStart(2, '0')).join('')
}
const light = (hex: string) => {
  const [r, g, b] = rgb(hex).map((v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
export const contrast = (a: string, b: string) => {
  const [hi, lo] = [light(a), light(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}
// Dark enough to carry white text, and to be read as text on the pale sky.
const deepen = (hex: string, on: string) => {
  let out = hex
  while (contrast(out, on) < 4.5) out = mix(out, '#000000', 0.04)
  return out
}

// Sky colours: [deep, mid, glow, glow, action light, action deep]
const dark = (m: string) => [mix(m, INK, 0.82), mix(m, INK, 0.5), mix(m, INK, 0.25), mix(m, INK, 0.45), mix(m, '#ffffff', 0.52), mix(m, INK, 0.22)]
const pale = (m: string) => {
  const sky = mix(m, '#ffffff', 0.83)
  return [sky, mix(m, '#ffffff', 0.96), mix(m, '#ffffff', 0.62), mix(m, '#ffffff', 0.74), mix(m, '#ffffff', 0.22), deepen(m, sky)]
}
const each = (tones: (m: string) => string[]) => Object.fromEntries(Object.entries(MAIN).map(([k, m]) => [k, tones(m)])) as Record<Section, string[]>

export const SKY = { dark: each(dark), light: each(pale) }
