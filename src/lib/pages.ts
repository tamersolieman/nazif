export const pages = ['home', 'cleanup', 'privacy', 'performance', 'apps', 'files', 'space', 'tools', 'history'] as const
export type Page = (typeof pages)[number] | 'settings'
