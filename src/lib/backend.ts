import { invoke, isTauri } from '@tauri-apps/api/core'

export type LogEntry = { time: number; path: string; bytes: number; mode: 'trash' | 'permanent'; outcome: 'started' | 'removed' | 'failed' }

// Outside the app (plain browser preview) the calls return harmless defaults.
export const hasFullDiskAccess = async () => (isTauri() ? invoke<boolean>('has_full_disk_access') : false)
export const openFullDiskAccessSettings = async () => { if (isTauri()) await invoke('open_full_disk_access_settings') }
export const protectedFolders = async () => (isTauri() ? invoke<string[]>('protected_folders') : [])
export const removalLog = async () => (isTauri() ? invoke<LogEntry[]>('removal_log') : [])
