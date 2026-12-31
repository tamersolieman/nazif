import type { Kind } from './art'
import type { Area } from './scan.svelte'

/** The icon that stands for each kind of thing. */
export const areaIcon: Record<Area, Kind> = { junk: 'cleanup', ai: 'space', mail: 'apps', trash: 'files', downloads: 'apps', large: 'space', dupes: 'files', similar: 'home', apps: 'apps', leftovers: 'cleanup' }

/** Where each step of a scan looks. Shown while it runs. */
export const looksIn: Record<'junk' | 'ai' | 'mail' | 'trash' | 'startup' | 'privacy' | 'home', string[]> = {
  junk: ['~/Library/Caches', '~/Library/Logs', '~/Library/Developer/Xcode/DerivedData', '~/Downloads'],
  ai: ['~/Library/Caches', '~/Library/Application Support', '~/.cache'],
  mail: ['~/Library/Containers/com.apple.mail'],
  trash: ['~/.Trash'],
  startup: ['~/Library/LaunchAgents', '/Library/LaunchAgents', '/Library/LaunchDaemons'],
  privacy: ['/Library/Application Support/com.apple.TCC'],
  home: ['~/Library', '~/Documents', '~/Downloads', '~/Movies', '~/Pictures'],
}
