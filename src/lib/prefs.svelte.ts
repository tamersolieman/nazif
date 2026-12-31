import en from '../locales/en.json'
import ar from '../locales/ar.json'

export type Lang = 'en' | 'ar'
export type Look = 'light' | 'dark' | 'system'
export type Key = keyof typeof en

const messages: Record<Lang, Record<Key, string>> = { en, ar }
const systemDark = window.matchMedia('(prefers-color-scheme: dark)')

export const prefs = $state({
  lang: (localStorage.getItem('lang') ?? (navigator.language.startsWith('ar') ? 'ar' : 'en')) as Lang,
  look: (localStorage.getItem('look') ?? 'system') as Look,
  onboarded: localStorage.getItem('onboarded') === '1',
  menubar: localStorage.getItem('menubar') === '1',
})

export const t = (key: Key) => messages[prefs.lang][key]

export function apply() {
  const root = document.documentElement
  root.lang = prefs.lang
  root.dir = prefs.lang === 'ar' ? 'rtl' : 'ltr'
  root.dataset.theme = prefs.look === 'system' ? (systemDark.matches ? 'dark' : 'light') : prefs.look
  localStorage.setItem('lang', prefs.lang)
  localStorage.setItem('look', prefs.look)
  localStorage.setItem('onboarded', prefs.onboarded ? '1' : '0')
  localStorage.setItem('menubar', prefs.menubar ? '1' : '0')
}
systemDark.addEventListener('change', apply)
