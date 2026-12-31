<script lang="ts">
  import Card from './Card.svelte'
  import Confirm from './Confirm.svelte'
  import Hero from './Hero.svelte'
  import Orb from './Orb.svelte'
  import Scanner from './Scanner.svelte'
  import { looksIn } from './looks'
  import { cleanup, fill, junkAreas, size, total } from './scan.svelte'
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
</script>

{#if smart.stage === 'scanning'}
  <Scanner kind="home" title={t('smart.scanning')} steps={[t('smart.cleanup'), t('smart.startup'), t('smart.privacy')]} step={smart.step}
    paths={[junkAreas.flatMap((a) => looksIn[a]), looksIn.startup, looksIn.privacy]} />
{:else if summary}
  <div class="head in">
    <h1>{t('smart.found')}</h1>
    <button class="pill" onclick={() => smart.scan()}>{t('smart.again')}</button>
  </div>
  <div class="bento">
    <Card icon="cleanup" name={t('smart.cleanup')} bytes={total(safe)} sub={fill('smart.cleanup.detail', { size: size(total(cleanup.items)) })} i={1} span={4} review={oncleanup} label={t('smart.review')} />
    <Card icon="performance" name={t('smart.startup')} value={startupOn ?? '–'} sub={startupOn === null ? t('smart.failed') : fill('smart.startup.detail', { n: gone })} i={2} span={4} review={onstartup} label={t('smart.review')} />
    <Card icon="privacy" name={t('smart.privacy')} value={review ?? '–'} sub={t(review === null ? 'smart.failed' : 'smart.privacy.detail')} i={3} span={4} review={onprivacy} label={t('smart.review')} />
  </div>
  <Orb label={t('smart.clear')} disabled={!safe.length} onclick={() => (asking = true)} />
{:else}
  <Hero kind="home" title={t('home.title')} lead={t('home.lead')}
    features={[
      { icon: 'cleanup', title: t('nav.cleanup'), text: t('cleanup.lead') },
      { icon: 'privacy', title: t('nav.privacy'), text: t('privacy.lead') },
      { icon: 'performance', title: t('nav.performance'), text: t('perf.lead') },
    ]}
    action={{ label: t('home.scan'), disabled: cleanup.stage === 'scanning' || cleanup.stage === 'working', onclick: () => smart.scan() }}>
    {#snippet actions()}
      <span class={['status', { ok: access }]} role="status"><i aria-hidden="true">{access ? '✓' : '!'}</i>{t(access ? 'home.access.on' : 'home.access.off')}</span>
      {#if !access}<button class="pill" onclick={onaccess}>{t('home.access.fix')}</button>{/if}
    {/snippet}
  </Hero>
{/if}
{#if asking}
  <Confirm title={fill('confirm.title', { total: size(total(safe)) })} lines={[fill('confirm.items', { n: safe.length }), fill('confirm.trash', { size: size(total(safe)) })]}
    danger={false} action={t('confirm.move')} oncancel={() => (asking = false)}
    onconfirm={() => { asking = false; const picked = $state.snapshot(safe); oncleanup(); cleanup.remove(picked) }} />
{/if}

<style>
  .bento { bottom: 210px; }
  /* A plain line of text, so it does not pass for a button. */
  .status { display: inline-flex; align-items: center; gap: 10px; min-height: 38px; font-weight: 700; color: var(--tx2); }
  .status i { flex: none; width: 22px; height: 22px; border-radius: 999px; display: flex; align-items: center; justify-content: center; font-style: normal; font-size: 13px; font-weight: 900; background: #f0b45a; color: #142f3f; }
  .status.ok i { background: var(--ok); color: var(--c0); }
</style>
