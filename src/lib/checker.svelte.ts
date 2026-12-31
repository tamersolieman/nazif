import { checkUpdates, type Updates } from './backend'

class Checker {
  data = $state<Updates | null>(null)
  busy = $state(false)
  failed = $state(false)
  states = $state<Record<number, 'running' | 'done' | 'failed'>>({})

  async check() {
    if (this.busy || Object.values(this.states).includes('running')) return
    this.busy = true
    this.failed = false
    this.states = {}
    try { this.data = await checkUpdates() } catch { this.failed = true; this.data = null }
    this.busy = false
  }
}

export const updates = new Checker()
