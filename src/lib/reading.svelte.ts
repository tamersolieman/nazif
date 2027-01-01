import { healthCheck, startupItems, trashInfo } from './backend'
import type { Health } from './health'

/** Kept between visits, so Home shows the last reading while it checks again. */
class Reading {
  data = $state<Health | null>(null)
  trash = $state({ items: 0, bytes: 0 })
  startup = $state<number | null>(null)
  failed = $state(false)
  private turn = 0

  async load() {
    const turn = ++this.turn
    this.failed = false
    // The slower lists fill in on their own, so the checks are not held up.
    trashInfo().then((t) => { if (turn === this.turn) this.trash = t }).catch(() => {})
    startupItems().then((s) => { if (turn === this.turn) this.startup = s.background.filter((i) => i.on).length + (s.login?.length ?? 0) }).catch(() => {})
    try {
      const data = await healthCheck()
      if (turn === this.turn) this.data = data
    } catch {
      if (turn === this.turn) this.failed = true
    }
  }
}

export const reading = new Reading()
