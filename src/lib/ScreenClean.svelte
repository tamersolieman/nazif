<script lang="ts">
  import { onMount } from 'svelte'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { isTauri } from '@tauri-apps/api/core'
  import { t } from './prefs.svelte'

  let { onexit }: { onexit: () => void } = $props()
  let holding = $state(false)
  let timer: ReturnType<typeof setTimeout>
  const release = () => { holding = false; clearTimeout(timer) }
  const hold = () => { holding = true; timer = setTimeout(onexit, 3000) }

  onMount(() => {
    const full = (on: boolean) => { if (isTauri()) getCurrentWindow().setFullscreen(on).catch(() => {}) }
    const swallow = (e: Event) => { e.preventDefault(); e.stopPropagation() }
    const events = ['keydown', 'keyup', 'keypress', 'contextmenu', 'wheel'] as const
    for (const name of events) window.addEventListener(name, swallow, { capture: true, passive: false })
    full(true)
    return () => {
      for (const name of events) window.removeEventListener(name, swallow, { capture: true })
      clearTimeout(timer)
      full(false)
    }
  })
</script>

<div class="black" role="dialog" aria-modal="true" aria-label={t('screen.title')}>
  <strong>{t('screen.title')}</strong>
  <p>{t('screen.lead')}</p>
  <!-- Only a held pointer leaves, so a wiping cloth or a key cannot. -->
  <button class={{ holding }} onpointerdown={hold} onpointerup={release} onpointerleave={release} onpointercancel={release}>{t('screen.exit')}</button>
  <small>{t('screen.hold')}</small>
</div>

<style>
  .black { position: fixed; inset: 0; z-index: 10; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 16px; background: #000; color: #f7f8f9; text-align: center; }
  strong { font-size: 26px; font-weight: 800; }
  p { max-width: 460px; color: #c7d0d6; }
  button { width: 96px; height: 96px; margin-top: 24px; border-radius: 999px; border: 2px solid #3b8fc4; background: transparent; color: inherit; font-weight: 700; }
  button.holding { background: #3b8fc4; transition: background 3s linear; }
  small { color: #a3b0b9; }
</style>
