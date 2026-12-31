import { appPermissions, startupItems, type Permission, type Startup } from './backend'
import { cleanup } from './scan.svelte'

/** Smart Care: one scan of the essentials. It only looks. */
class Smart {
  stage = $state<'idle' | 'scanning' | 'done'>('idle')
  step = $state(0)
  startup = $state<Startup | null>(null)
  permissions = $state<Permission[] | null>(null)

  async scan() {
    if (this.stage === 'scanning') return
    this.stage = 'scanning'
    this.step = 0
    cleanup.reset()
    await cleanup.scan()
    this.step = 1
    this.startup = await startupItems().catch(() => null)
    this.step = 2
    this.permissions = await appPermissions().catch(() => null)
    this.stage = 'done'
  }
}

export const smart = new Smart()
