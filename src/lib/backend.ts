import { invoke, isTauri } from '@tauri-apps/api/core'

export type LogEntry = { time: number; path: string; bytes: number; mode: 'trash' | 'permanent'; outcome: 'started' | 'removed' | 'failed'; files: string[] }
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
export const removalLog = async () => (isTauri() ? invoke<LogEntry[]>('removal_log') : [])
export const scanArea = async (area: string) => (isTauri() ? invoke<Found[]>('scan_area', { area }) : sample(area))
export const removeItems = async (picks: Pick[], permanentConfirmed: boolean) =>
  isTauri()
    ? invoke<Done[]>('remove_items', { picks, permanentConfirmed })
    : picks.flatMap((p) => p.ids.map((id): Done => ({ area: p.area, id, removed: true, running: false })))
export const lensView = async (action: 'scan' | 'refresh' | 'open' | 'up', index = 0): Promise<LensView> =>
  isTauri() ? invoke<LensView>('lens_view', { action, index }) : (await import('./sample')).lens(action, index)
export const reveal = async (area: string, id: number) => { if (isTauri()) await invoke('reveal', { area, id }) }
