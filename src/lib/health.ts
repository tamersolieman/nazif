// The verdict rules for the health view. The verdict is the worst of the checks.
export type Level = 'good' | 'look' | 'act'
export type Check = 'storage' | 'backup' | 'battery' | 'memory' | 'disk' | 'uptime'
export type Health = {
  model: string | null
  chip: string | null
  macos: string | null
  storage: { name: string; free: number; total: number; purgeable: boolean; trend: [number, number][] } | null
  battery: { capacity: number | null; cycles: number | null } | null
  memory: { pressure: Level; used: number; total: number; heaviest: [string, number][] } | null
  backup: { state: 'done'; days: number } | { state: 'none' | 'unknown' }
  disk: boolean | null
  uptime_days: number | null
  cleared: { since: number | null; cleanup: number; apps: number; files: number; trash: number }
}

/** One entry per check this Mac has; `null` means it could not be read. */
export function checks(h: Health): [Check, Level | null][] {
  const free = h.storage ? h.storage.free / h.storage.total : null
  const all: [Check, Level | null][] = [
    ['storage', free === null ? null : free >= 0.2 ? 'good' : free >= 0.1 ? 'look' : 'act'],
    ['backup', h.backup.state === 'unknown' ? null : h.backup.state !== 'done' ? 'look' : h.backup.days <= 7 ? 'good' : h.backup.days <= 30 ? 'look' : 'act'],
    ['memory', h.memory?.pressure ?? null],
    ['disk', h.disk === null ? null : h.disk ? 'good' : 'act'],
    ['uptime', h.uptime_days === null ? null : h.uptime_days <= 14 ? 'good' : 'look'],
  ]
  // A Mac without a battery has no battery check.
  if (h.battery) all.splice(2, 0, ['battery', h.battery.capacity === null ? null : h.battery.capacity >= 80 ? 'good' : 'look'])
  return all
}

export function verdict(list: [Check, Level | null][]): Level | null {
  const levels = list.map(([, l]) => l).filter((l) => l !== null)
  return !levels.length ? null : levels.includes('act') ? 'act' : levels.includes('look') ? 'look' : 'good'
}
