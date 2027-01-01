export const pages = ['home', 'cleanup', 'privacy', 'performance', 'apps', 'files', 'organize', 'space', 'tools', 'history'] as const
export type Page = (typeof pages)[number] | 'settings'
