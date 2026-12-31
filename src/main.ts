import { mount } from 'svelte'
import '@fontsource/tajawal/400.css'
import '@fontsource/tajawal/500.css'
import '@fontsource/tajawal/700.css'
import '@fontsource/tajawal/800.css'
import '@fontsource/tajawal/900.css'
import './app.css'
import App from './App.svelte'

// Animations stop while the window is hidden.
const syncVisibility = () => document.documentElement.classList.toggle('paused', document.hidden)
document.addEventListener('visibilitychange', syncVisibility)
syncVisibility()

mount(App, { target: document.getElementById('app')! })
