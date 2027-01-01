<script lang="ts">
  import Card from './Card.svelte'
  import Confirm from './Confirm.svelte'
  import Health from './Health.svelte'
  import Orb from './Orb.svelte'
  import Scanner from './Scanner.svelte'
  import { looksIn } from './looks'
  import { cleanup, fill, junkAreas, size, total } from './scan.svelte'
  import { t } from './prefs.svelte'
  import { smart } from './smart.svelte'

  let { access, onaccess, oncleanup, onstartup, onprivacy, onspace, onfiles, onlog }: { access: boolean; onaccess: () => void; oncleanup: () => void; onstartup: () => void; onprivacy: () => void; onspace: () => void; onfiles: () => void; onlog: () => void } = $props()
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
  <Health {access} {onaccess} {onspace} {onfiles} {onlog} />
{/if}
{#if asking}
  <Confirm title={fill('confirm.title', { total: size(total(safe)) })} lines={[fill('confirm.items', { n: safe.length }), fill('confirm.trash', { size: size(total(safe)) })]}
    danger={false} action={t('confirm.move')} oncancel={() => (asking = false)}
    onconfirm={() => { asking = false; const picked = $state.snapshot(safe); oncleanup(); cleanup.remove(picked) }} />
{/if}

<style>
  .bento { bottom: 210px; }
</style>
