<script lang="ts">
  import markLight from '../assets/nazif-mark-light.svg'
  import markDark from '../assets/nazif-mark-dark.svg'
  import { t } from './prefs.svelte'
  import { pages, type Page } from './pages'

  let { page = $bindable(), onSky }: { page: Page; onSky: boolean } = $props()
</script>

<div class="bar" data-tauri-drag-region>
  <nav class={{ onSky }} aria-label={t('nav.label')}>
    <button class="brand" aria-label={t('app.name')} onclick={() => (page = 'home')}>
      <img class="light" src={markLight} alt="" /><img class="dark" src={markDark} alt="" />
    </button>
    {#each pages as p}
      <button aria-current={page === p ? 'page' : undefined} onclick={() => (page = p)}>{t(`nav.${p}`)}</button>
    {/each}
    <button class="icon" aria-label={t('nav.assistant')} aria-current={page === 'assistant' ? 'page' : undefined} onclick={() => (page = 'assistant')}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7.9 20A9 9 0 1 0 4 16.1L2 22Z" /></svg>
    </button>
    <button class="icon" aria-label={t('nav.settings')} aria-current={page === 'settings' ? 'page' : undefined} onclick={() => (page = 'settings')}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h10M18 7h2M4 17h2M10 17h10" /><circle cx="16" cy="7" r="2.5" /><circle cx="8" cy="17" r="2.5" /></svg>
    </button>
  </nav>
</div>

<style>
  .bar { position: absolute; top: 10px; left: 96px; right: 96px; display: flex; justify-content: center; z-index: 2; }
  nav { display: flex; align-items: center; gap: 2px; padding: 2px 14px; border: 1px solid transparent; border-radius: 999px; color: var(--tx3); }
  nav.onSky { background: var(--panel); border-color: var(--sky-line); color: var(--sky-fg); }
  button { min-height: 40px; padding: 0 12px; border: 0; border-bottom: 2px solid transparent; background: none; font-size: 14px; font-weight: 500; }
  button[aria-current] { color: var(--tx); font-weight: 800; border-bottom-color: var(--ac); }
  .onSky button[aria-current] { color: var(--sky-fg); border-bottom-color: var(--sky-ac); }
  .brand { display: flex; align-items: center; padding: 0 8px; }
  img { width: 26px; height: 26px; }
  .dark, :global([data-theme='dark']) .light { display: none; }
  :global([data-theme='dark']) .dark { display: block; }
  .icon { width: 40px; padding: 0; display: flex; align-items: center; justify-content: center; }
  svg { width: 18px; height: 18px; fill: none; stroke: currentColor; stroke-width: 1.75; stroke-linecap: round; stroke-linejoin: round; }
</style>
