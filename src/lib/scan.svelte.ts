import { removeItems, scanArea, type Found, type Pick } from './backend'
import { prefs, t, type Key } from './prefs.svelte'

export const junkAreas = ['junk', 'ai', 'mail', 'trash'] as const
export type Area = (typeof junkAreas)[number] | 'downloads'
export type Item = Found & { area: Area }

export const size = (bytes: number) => {
  // Decimal units, as Finder shows them.
  const units = ['KB', 'MB', 'GB', 'TB']
  let n = bytes / 1000, i = 0
  while (n >= 1000 && i < units.length - 1) { n /= 1000; i++ }
  return `${n.toFixed(n >= 100 || i === 0 ? 0 : 1)} ${units[i]}`
}
/** A number or size stays left to right inside Arabic text. */
export const fill = (key: Key, values: Record<string, string | number>) =>
  Object.entries(values).reduce((s, [k, v]) => s.replace(`{${k}}`, prefs.lang === 'ar' ? `\u2066${v}\u2069` : String(v)), t(key))

export const total = (items: Item[]) => items.reduce((n, i) => n + i.bytes, 0)

class Session {
  items = $state<Item[]>([])
  stage = $state<'idle' | 'scanning' | 'review' | 'working' | 'done'>('idle')
  step = $state(0)
  failed = $state(false)
  result = $state({ freed: 0, moved: 0, skipped: 0, rows: [] as [Key, number][] })

  constructor(readonly areas: readonly Area[]) {}

  get chosen() { return this.items.filter((i) => i.selected) }

  async scan() {
    if (this.stage === 'scanning' || this.stage === 'working') return
    this.stage = 'scanning'
    this.failed = false
    this.items = []
    try {
      const found: Item[] = []
      for (const [n, area] of this.areas.entries()) {
        this.step = n
        found.push(...(await scanArea(area)).map((f) => ({ ...f, area })))
      }
      this.items = found
      this.stage = 'review'
    } catch {
      this.failed = true
      this.stage = 'idle'
    }
  }

  /** Call only after the person has confirmed. */
  async remove() {
    if (this.stage !== 'review') return
    const chosen = this.chosen
    const picks: Pick[] = this.areas.map((area) => ({ area, ids: chosen.filter((i) => i.area === area).map((i) => i.id) })).filter((p) => p.ids.length)
    this.stage = 'working'
    try {
      const done = await removeItems(picks, picks.some((p) => p.area === 'trash'))
      const removed = chosen.filter((i) => done.some((d) => d.removed && d.area === i.area && d.id === i.id))
      const rows = new Map<Key, number>()
      for (const i of removed) rows.set(`rule.${i.rule}` as Key, (rows.get(`rule.${i.rule}` as Key) ?? 0) + i.bytes)
      this.result = {
        freed: total(removed.filter((i) => i.area === 'trash')),
        moved: total(removed.filter((i) => i.area !== 'trash')),
        skipped: chosen.length - removed.length,
        rows: [...rows],
      }
      this.stage = 'done'
    } catch {
      this.failed = true
      this.stage = 'idle'
    }
    this.items = []
  }

  reset() { this.stage = 'idle'; this.items = [] }
}

export const cleanup = new Session(junkAreas)
export const downloads = new Session(['downloads'])
