<script lang="ts">
  import Confirm from './Confirm.svelte'
  import SkyScreen from './SkyScreen.svelte'
  import { cleanup, fill, size, total } from './scan.svelte'
  import { t } from './prefs.svelte'
  import { smart } from './smart.svelte'

  let { access, onaccess, oncleanup, onstartup, onprivacy }: { access: boolean; onaccess: () => void; oncleanup: () => void; onstartup: () => void; onprivacy: () => void } = $props()
  let asking = $state(false)
  // Safe means ticked by a cleaning rule and going to the Trash. Emptying the Trash is never included.
  const safe = $derived(cleanup.items.filter((i) => i.selected && i.area !== 'trash' && i.area !== 'ai'))
  const startupOn = $derived(smart.startup ? smart.startup.background.filter((i) => i.on).length + (smart.startup.login?.length ?? 0) : null)
  const gone = $derived(smart.startup?.background.filter((i) => i.leftover).length ?? 0)
  const review = $derived(smart.permissions?.filter((p) => p.review).length ?? null)
  const summary = $derived(smart.stage === 'done' && cleanup.stage === 'review')
  const rows = ['cleanup', 'startup', 'privacy'] as const
</script>

{#if smart.stage === 'scanning'}
  <SkyScreen title={t('smart.scanning')} lead={t('scan.lead')}>
    {#snippet aside()}
      {#each rows as row, n}
        <div class="feature" role="status"><strong>{t(`smart.${row}`)}</strong><span>{t(n < smart.step ? 'scan.done' : n === smart.step ? 'scan.doing' : 'scan.waiting')}</span></div>
      {/each}
    {/snippet}
  </SkyScreen>
{:else if summary}
  <SkyScreen title={t('smart.title')} lead={fill('smart.lead', { size: size(total(safe)) })}>
    {#snippet actions()}
      <button class="btn" disabled={!safe.length} onclick={() => (asking = true)}>{t('smart.clear')}</button>
      <button class="btn secondary" onclick={() => smart.scan()}>{t('smart.again')}</button>
    {/snippet}
    {#snippet aside()}
      <div class="stat">
        <div><strong>{t('smart.cleanup')}</strong><span>{fill('smart.cleanup.detail', { size: size(total(cleanup.items)) })}</span></div>
        <b dir="ltr">{size(total(safe))}</b><button class="pill" onclick={oncleanup}>{t('smart.review')}</button>
      </div>
      <div class="stat">
        <div><strong>{t('smart.startup')}</strong><span>{startupOn === null ? t('smart.failed') : fill('smart.startup.detail', { n: gone })}</span></div>
        <b>{startupOn ?? '–'}</b><button class="pill" onclick={onstartup}>{t('smart.review')}</button>
      </div>
      <div class="stat">
        <div><strong>{t('smart.privacy')}</strong><span>{t(review === null ? 'smart.failed' : 'smart.privacy.detail')}</span></div>
        <b>{review ?? '–'}</b><button class="pill" onclick={onprivacy}>{t('smart.review')}</button>
      </div>
    {/snippet}
  </SkyScreen>
{:else}
  <SkyScreen title={t('home.title')} lead={t('home.lead')}>
    {#snippet actions()}
      <button class="btn" disabled={cleanup.stage === 'scanning' || cleanup.stage === 'working'} onclick={() => smart.scan()}>{t('home.scan')}</button>
      <span class={['status', { ok: access }]} role="status"><i aria-hidden="true">{access ? '✓' : '!'}</i>{t(access ? 'home.access.on' : 'home.access.off')}</span>
      {#if !access}<button class="btn secondary" onclick={onaccess}>{t('home.access.fix')}</button>{/if}
    {/snippet}
  </SkyScreen>
{/if}
{#if asking}
  <Confirm title={fill('confirm.title', { total: size(total(safe)) })} lines={[fill('confirm.items', { n: safe.length }), fill('confirm.trash', { size: size(total(safe)) })]}
    danger={false} action={t('confirm.move')} oncancel={() => (asking = false)}
    onconfirm={() => { asking = false; const picked = $state.snapshot(safe); oncleanup(); cleanup.remove(picked) }} />
{/if}

<style>
  /* A plain line of text, so it does not pass for a button. */
  .status { display: inline-flex; align-items: center; gap: 10px; min-height: 52px; font-weight: 700; color: var(--sky-sub); }
  .status i { flex: none; width: 22px; height: 22px; border-radius: 999px; display: flex; align-items: center; justify-content: center; font-style: normal; font-size: 13px; font-weight: 900; background: var(--amb); color: #142f3f; }
  .status.ok i { background: var(--ok); color: var(--bg); }
  .stat { display: flex; align-items: center; gap: 14px; min-height: 92px; border-bottom: 1px solid var(--sky-line); }
  .stat:last-child { border-bottom: 0; }
  .stat div { flex: 1; min-width: 0; }
  .stat strong { display: block; font-size: 17px; }
  .stat span { display: block; font-size: 13px; color: var(--sky-sub); }
  .stat b { font-size: 26px; font-weight: 900; }
</style>
