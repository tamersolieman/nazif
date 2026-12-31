import { invoke, isTauri } from '@tauri-apps/api/core'

export type LogEntry = { time: number; path: string; bytes: number; mode: 'trash' | 'permanent'; outcome: 'started' | 'removed' | 'failed' | 'restored'; files: string[]; trashed?: string }
export type Found = { id: number; rule: string; name: string; path: string; bytes: number; files: number; days: number; selected: boolean; group: number; label: string; note: string }
export type LensView = { crumbs: string[]; total: number; disk: [number, number]; items: Found[] }
export type Done = { area: string; id: number; removed: boolean; running: boolean }
export type Pick = { area: string; ids: number[] }

// Outside the app (plain browser preview) the calls return harmless defaults,
// and in development some made-up results so the screens can be looked at.
const sample = async (area: string): Promise<Found[]> => (import.meta.env.DEV ? (await import('./sample')).sample(area) : [])

export const hasFullDiskAccess = async () => (isTauri() ? invoke<boolean>('has_full_disk_access') : false)
export const openFullDiskAccessSettings = async () => { if (isTauri()) await invoke('open_full_disk_access_settings') }
export const protectedFolders = async () => (isTauri() ? invoke<string[]>('protected_folders') : [])
export const removalLog = async (): Promise<LogEntry[]> => (isTauri() ? invoke<LogEntry[]>('removal_log') : import.meta.env.DEV ? (await import('./sample')).history() : [])
export const scanArea = async (area: string) => (isTauri() ? invoke<Found[]>('scan_area', { area }) : sample(area))
export const removeItems = async (picks: Pick[], permanentConfirmed: boolean) =>
  isTauri()
    ? invoke<Done[]>('remove_items', { picks, permanentConfirmed })
    : picks.flatMap((p) => p.ids.map((id): Done => ({ area: p.area, id, removed: true, running: false })))
export const lensView = async (action: 'scan' | 'refresh' | 'open' | 'up', index = 0): Promise<LensView> =>
  isTauri() || !import.meta.env.DEV ? invoke<LensView>('lens_view', { action, index }) : (await import('./sample')).lens(action, index)
export const reveal = async (area: string, id: number) => { if (isTauri()) await invoke('reveal', { area, id }) }

export type Background = { id: number | null; label: string; folder: string; on: boolean; leftover: boolean }
export type Startup = { login: { name: string }[] | null; background: Background[] }
export type Permission = { name: string; services: string[]; review: '' | 'missing' | 'unused' }
export type TaskResult = 'done' | 'cancelled' | 'failed'
// Only for looking at the screens during development; the built app never loads it.
const made = async () => {
  if (!import.meta.env.DEV) throw new Error('not inside the app')
  return (await import('./sample')).system
}

export const startupItems = async (): Promise<Startup> => (isTauri() ? invoke<Startup>('startup_items') : (await made()).startup())
export const setStartupItem = async (id: number, on: boolean) => { if (isTauri()) await invoke('set_startup_item', { id, on }) }
export const appPermissions = async (): Promise<Permission[]> => (isTauri() ? invoke<Permission[]>('app_permissions') : (await made()).permissions())
export const openPane = async (pane: string) => { if (isTauri()) await invoke('open_privacy_pane', { pane }) }
export const snapshots = async (): Promise<string[]> => (isTauri() ? invoke<string[]>('snapshots') : (await made()).snapshots())
export const deleteSnapshots = async (dates: string[]) => (isTauri() ? invoke<number>('delete_snapshots', { dates, permanentConfirmed: true }) : dates.length)
export const runMaintenance = async (task: string): Promise<TaskResult> => (isTauri() ? invoke<TaskResult>('run_maintenance', { task }) : 'done')

export type Trace = { id: number; source: string; kind: string; bytes: number; open: boolean }
export type Update = { id: number; name: string; from: string; to: string; by: 'brew' | 'feed' }
export type Updates = { found: Update[]; brew: boolean; store: number }
export const privacyTraces = async (): Promise<{ traces: Trace[]; wifi: number }> => (isTauri() ? invoke('privacy_traces') : (await made()).traces())
export const clearTraces = async (ids: number[]) => (isTauri() ? invoke<number>('clear_traces', { ids, permanentConfirmed: true }) : ids.length)
export const thumbnail = async (id: number) => (isTauri() ? invoke<string>('thumbnail', { id }) : (await made()).thumbnail(id))
export const checkUpdates = async (): Promise<Updates> => (isTauri() ? invoke<Updates>('check_updates') : (await made()).updates())
export const updateApp = async (id: number) => { if (isTauri()) await invoke('update_app', { id }) }
export const setMenuBar = async (labels: Record<string, string> | null) => { if (isTauri()) await invoke('set_menu_bar', { labels }) }
export const restoreItem = async (time: number, path: string) => { if (isTauri()) await invoke('restore_item', { time, path }) }
export const exportLog = async () => { if (isTauri()) await invoke('export_log') }
/** A newer version of Nazif, if the release file names one. Failing to check is not an error. */
export const appUpdate = async (): Promise<string | null> => (isTauri() ? invoke<string | null>('app_update').catch(() => null) : null)
export const openAppUpdate = async () => { if (isTauri()) await invoke('open_app_update') }
