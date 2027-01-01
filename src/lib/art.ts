// Original dimensional icons, drawn in SVG so they stay sharp and light.
import { MAIN, mix, type Section } from './sky'

export type Kind = Section
// Each icon shades from a pale to a deep tone of its section's colour.
const hues = (m: string) => [mix(m, '#ffffff', 0.55), m, mix(m, '#000000', 0.4)]

const BASE = {
  orb: '<circle cx="100" cy="96" r="74"/>',
  tile: '<rect x="30" y="26" width="140" height="140" rx="44"/>',
  shield: '<path d="M100 20 L166 44 V96 C166 138 138 164 100 178 C62 164 34 138 34 96 V44 Z" stroke-width="10" stroke-linejoin="round"/>',
  hex: '<path d="M100 22 L164 59 V133 L100 170 L36 133 V59 Z" stroke-width="18" stroke-linejoin="round"/>',
}
const star = (x: number, y: number, r: number) => `<path class="spark" fill="#ffd27a" d="M${x} ${y - r}Q${x + r * .16} ${y - r * .16} ${x + r} ${y}Q${x + r * .16} ${y + r * .16} ${x} ${y + r}Q${x - r * .16} ${y + r * .16} ${x - r} ${y}Q${x - r * .16} ${y - r * .16} ${x} ${y - r}Z"/>`
const SWEEP = 'M252 468C206 650 322 802 506 802C708 802 808 610 786 326C752 340 736 362 738 396C750 566 668 682 520 682C372 682 282 594 278 472Q266 452 252 468Z'
const GLYPH: Record<Kind, () => string> = {
  home: () => `<g transform="translate(-4 -6) scale(.202)"><path d="${SWEEP}" fill="#fff" stroke="#fff" stroke-width="30" stroke-linejoin="round"/><circle cx="508" cy="456" r="70" fill="#fff"/></g>${star(146, 50, 24)}`,
  cleanup: () => `<g fill="#fff"><path d="M132 46l12 8-34 52-14-9z"/><path d="M86 94l34 22c4 16-2 34-14 46l-12-12-4 16-14-9-2 16-24-18c14-10 26-34 36-61z"/></g><circle cx="68" cy="62" r="9" fill="#fff" opacity=".85"/><circle cx="88" cy="46" r="5" fill="#fff" opacity=".7"/>${star(148, 122, 17)}`,
  privacy: () => `<path fill="#fff" d="M100 56a27 27 0 0 1 13 51l8 37H79l8-37a27 27 0 0 1 13-51z"/>${star(140, 56, 13)}`,
  performance: () => `<g class="spin" fill="#fff"><path d="M100 96V38q38 4 36 30z"/><path d="M100 96h58q-4 38-30 36z" opacity=".82"/><path d="M100 96v58q-38-4-36-30z"/><path d="M100 96H42q4-38 30-36z" opacity=".82"/></g><circle cx="100" cy="96" r="10" fill="#ffd27a"/>`,
  apps: () => `<g fill="#fff"><rect x="58" y="54" width="38" height="38" rx="12"/><rect x="106" y="54" width="38" height="38" rx="19" opacity=".8"/><rect x="58" y="102" width="38" height="38" rx="12" opacity=".8"/><rect x="106" y="102" width="38" height="38" rx="12"/></g>`,
  files: () => `<rect x="70" y="50" width="62" height="62" rx="8" fill="#fff" opacity=".55" transform="rotate(-9 100 80)"/><rect x="74" y="56" width="62" height="60" rx="8" fill="#fff" opacity=".8" transform="rotate(7 104 86)"/><path fill="#fff" d="M50 82q0-9 9-9h26l11 11h45q9 0 9 9v40q0 9-9 9H59q-9 0-9-9z"/>`,
  organize: () => `<g fill="#fff"><path d="M52 52q0-8 8-8h20l9 9h23q8 0 8 8v16q0 8-8 8H60q-8 0-8-8z"/><rect x="98" y="102" width="52" height="18" rx="7" opacity=".9"/><rect x="98" y="128" width="52" height="18" rx="7" opacity=".7"/></g><path d="M74 90v47h18M74 111h18" fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>${star(146, 56, 16)}`,
  space: () => `<circle cx="100" cy="96" r="32" fill="#fff"/><ellipse cx="100" cy="100" rx="66" ry="20" fill="none" stroke="#fff" stroke-width="7" opacity=".75" transform="rotate(-18 100 100)"/><g class="orbit"><circle cx="100" cy="42" r="10" fill="#ffd27a"/></g>`,
  tools: () => `<g stroke="#fff" stroke-width="12" stroke-linecap="round"><path d="M62 70h76M62 100h76M62 130h76"/></g><g fill="#ffd27a"><circle cx="118" cy="70" r="13"/><circle cx="80" cy="100" r="13"/><circle cx="108" cy="130" r="13"/></g>`,
  history: () => `<rect x="62" y="48" width="78" height="98" rx="14" fill="#fff"/><g stroke="${MAIN.history}" stroke-width="9" stroke-linecap="round"><path d="M80 76h42M80 98h42M80 120h24"/></g>${star(146, 132, 16)}`,
}
const SHAPE: Record<Kind, keyof typeof BASE> = { home: 'orb', cleanup: 'orb', privacy: 'shield', performance: 'hex', apps: 'hex', files: 'tile', organize: 'tile', space: 'orb', tools: 'tile', history: 'tile' }

let uid = 0
export function draw(kind: Kind) {
  const [a, b, c] = hues(MAIN[kind]), id = 'o' + uid++, shape = BASE[SHAPE[kind]]
  const face = (fill: string, extra = '') => `<g fill="${fill}" stroke="${fill}" ${extra}>${shape}</g>`
  return `<svg viewBox="0 0 200 200" aria-hidden="true"><defs><linearGradient id="${id}f" x1="0" y1="0" x2=".7" y2="1"><stop offset="0" stop-color="${a}"/><stop offset=".62" stop-color="${b}"/><stop offset="1" stop-color="${c}"/></linearGradient><radialGradient id="${id}h" cx=".32" cy=".2" r=".6"><stop offset="0" stop-color="#fff" stop-opacity=".75"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient></defs><ellipse cx="104" cy="188" rx="58" ry="7" fill="#000" opacity=".18"/>${face(c, 'transform="translate(7 9)"')}${face(`url(#${id}f)`)}${face(`url(#${id}h)`)}<g transform="translate(3 5)" opacity=".22" style="filter:brightness(0)">${GLYPH[kind]()}</g>${GLYPH[kind]()}</svg>`
}
