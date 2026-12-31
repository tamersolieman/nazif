export const pages = ['home', 'cleanup', 'privacy', 'performance', 'apps', 'files', 'space', 'tools'] as const
export type Page = (typeof pages)[number] | 'assistant' | 'settings'
