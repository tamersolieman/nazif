import { lensView, removeItems, type LensView } from './backend'

/** Space Lens keeps its place while other screens are open. */
class Space {
  view = $state<LensView | null>(null)
  busy = $state(false)
  failed = $state(false)
  moved = $state<{ bytes: number; skipped: number } | null>(null)

  async go(action: 'scan' | 'refresh' | 'open' | 'up', index = 0) {
    if (this.busy) return
    this.busy = true
    this.failed = false
    if (action === 'scan') this.moved = null
    try {
      this.view = await lensView(action, index)
    } catch {
      this.failed = true
    }
    this.busy = false
  }

  /** Call only after the person has confirmed. */
  async remove(ids: number[]) {
    if (this.busy || !this.view) return
    const picked = this.view.items.filter((i) => ids.includes(i.id))
    this.busy = true
    try {
      const done = await removeItems([{ area: 'lens', ids }], false)
      const removed = picked.filter((i) => done.some((d) => d.removed && d.id === i.id))
      this.busy = false
      await this.go('refresh')
      this.moved = { bytes: removed.reduce((n, i) => n + i.bytes, 0), skipped: picked.length - removed.length }
    } catch {
      this.failed = true
      this.busy = false
    }
  }
}

export const space = new Space()
