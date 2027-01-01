import { mount } from 'svelte'
import '@fontsource/tajawal/400.css'
import '@fontsource/tajawal/500.css'
import '@fontsource/tajawal/700.css'
import '@fontsource/tajawal/800.css'
import '@fontsource/tajawal/900.css'
import './app.css'
import App from './App.svelte'
import { windows } from './lib/platform'

// Animations stop while the window is hidden.
const syncVisibility = () => document.documentElement.classList.toggle('paused', document.hidden)
document.addEventListener('visibilitychange', syncVisibility)
syncVisibility()

// On Windows the sky holds still on a modest PC, and on any PC while another window is in front.
if (windows) {
  const modest = (navigator.hardwareConcurrency || 8) <= 4
  const calm = (away: boolean) => document.documentElement.classList.toggle('calm', modest || away)
  addEventListener('blur', () => calm(true))
  addEventListener('focus', () => calm(false))
  calm(false)
}

mount(App, { target: document.getElementById('app')! })
