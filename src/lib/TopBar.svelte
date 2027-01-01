<script lang="ts">
  import Icon from './Icon.svelte'
  import { apply, prefs, t } from './prefs.svelte'
  import { pages, type Page } from './pages'

  let { page = $bindable(), rings, badges, onpick }: { page: Page; rings: Partial<Record<Page, number>>; badges: Page[]; onpick: () => void } = $props()
  const at = $derived((pages as readonly string[]).indexOf(page))
  const flip = (change: () => void) => { change(); apply() }
</script>

<div class="bar" data-tauri-drag-region>
  <nav aria-label={t('nav.label')}>
    {#if at >= 0}<i class="slide" style="--at:{at}" aria-hidden="true"></i>{/if}
    {#each pages as p}
      <button class="tab" aria-current={page === p ? 'page' : undefined} onclick={() => { page = p; onpick() }}>
        <Icon kind={p} /><span>{t(`nav.${p}`)}</span>
        {#if rings[p] !== undefined}<i class="ring" style="--p:{rings[p]}"></i>{:else if badges.includes(p)}<i class="badge"></i>{/if}
      </button>
    {/each}
  </nav>
  <div class="switches">
    <button aria-label={t('top.lang')} onclick={() => flip(() => (prefs.lang = prefs.lang === 'ar' ? 'en' : 'ar'))}>{prefs.lang === 'ar' ? 'EN' : 'ع'}</button>
    <button aria-label={t('top.theme')} onclick={() => flip(() => (prefs.look = prefs.theme === 'dark' ? 'light' : 'dark'))}>{prefs.theme === 'dark' ? '☀︎' : '☾'}</button>
    <button aria-label={t('nav.settings')} aria-current={page === 'settings' ? 'page' : undefined} onclick={() => (page = 'settings')}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h10M18 7h2M4 17h2M10 17h10" /><circle cx="16" cy="7" r="2.5" /><circle cx="8" cy="17" r="2.5" /></svg>
    </button>
  </div>
</div>

<style>
  .bar { position: absolute; top: 0; left: 0; right: 0; height: 92px; display: flex; align-items: center; justify-content: center; z-index: 5; }
  nav { position: relative; display: flex; gap: 2px; padding: 6px; border-radius: 22px; background: var(--glass); border: 1px solid var(--edge); box-shadow: 0 10px 30px var(--shadow); }
  .slide { position: absolute; top: 6px; inset-inline-start: 6px; width: 72px; height: 62px; border-radius: 17px; background: var(--glass2); box-shadow: inset 0 1px 0 var(--edge); transform: translateX(calc(var(--at) * 74px)); transition: transform .45s cubic-bezier(.3, 1.35, .5, 1); }
  :global([dir='rtl']) .slide { transform: translateX(calc(var(--at) * -74px)); }
  .tab { position: relative; width: 72px; height: 62px; padding: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; border: 0; border-radius: 17px; background: none; font-size: 12px; font-weight: 700; color: var(--tx2); }
  .tab[aria-current] { color: var(--tx); font-weight: 900; }
  .tab :global(.obj) { width: 34px; height: 34px; transition: transform .3s cubic-bezier(.3, 1.6, .5, 1); }
  .tab:hover :global(.obj) { transform: translateY(-3px) scale(1.14); }
  /* Small icons hold still; only the page you are on moves. */
  .tab:not([aria-current]) :global(.obj *) { animation: none; }
  .badge, .ring { position: absolute; top: 3px; inset-inline-end: 10px; border-radius: 50%; }
  .badge { width: 12px; height: 12px; background: #f0b45a; border: 2px solid #fff; animation: pop .5s cubic-bezier(.3, 1.8, .5, 1); }
  .ring { width: 16px; height: 16px; background: conic-gradient(var(--tx) calc(var(--p) * 1%), var(--glass2) 0); }
  .switches { position: absolute; inset-inline-end: 16px; top: 36px; display: flex; gap: 6px; }
  .switches button { height: 32px; min-width: 32px; padding: 0 10px; display: flex; align-items: center; justify-content: center; border-radius: 16px; background: var(--glass); border: 1px solid var(--edge); font-weight: 800; font-size: 13px; }
  .switches button[aria-current] { background: var(--btn); color: var(--btnTx); }
  svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.9; stroke-linecap: round; stroke-linejoin: round; }
</style>
