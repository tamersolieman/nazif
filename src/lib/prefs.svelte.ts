import en from '../locales/en.json'
import ar from '../locales/ar.json'
import winEn from '../locales/windows.en.json'
import winAr from '../locales/windows.ar.json'
import { windows } from './platform'

export type Lang = 'en' | 'ar'
export type Look = 'light' | 'dark' | 'system'
export type Key = keyof typeof en

// On Windows, the labels that name Mac things are replaced.
const messages: Record<Lang, Record<Key, string>> = windows ? { en: { ...en, ...winEn }, ar: { ...ar, ...winAr } } : { en, ar }
const systemDark = window.matchMedia('(prefers-color-scheme: dark)')

export const prefs = $state({
  lang: (localStorage.getItem('lang') ?? (navigator.language.startsWith('ar') ? 'ar' : 'en')) as Lang,
  look: (localStorage.getItem('look') ?? 'system') as Look,
  onboarded: localStorage.getItem('onboarded') === '1',
  menubar: localStorage.getItem('menubar') === '1',
  /** What the look works out to right now. */
  theme: 'light' as 'light' | 'dark',
})

export const t = (key: Key) => messages[prefs.lang][key]

export function apply() {
  const root = document.documentElement
  root.lang = prefs.lang
  root.dir = prefs.lang === 'ar' ? 'rtl' : 'ltr'
  const theme = prefs.look === 'system' ? (systemDark.matches ? 'dark' : 'light') : prefs.look
  prefs.theme = theme
  root.dataset.theme = theme
  localStorage.setItem('lang', prefs.lang)
  localStorage.setItem('look', prefs.look)
  localStorage.setItem('onboarded', prefs.onboarded ? '1' : '0')
  localStorage.setItem('menubar', prefs.menubar ? '1' : '0')
}
systemDark.addEventListener('change', apply)
