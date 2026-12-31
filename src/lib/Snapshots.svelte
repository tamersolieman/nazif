<script lang="ts">
  import { onMount } from 'svelte'
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Footer from './Footer.svelte'
  import Icon from './Icon.svelte'
  import Review from './Review.svelte'
  import SelectAll from './SelectAll.svelte'
  import { deleteSnapshots, snapshots } from './backend'
  import { fill } from './scan.svelte'
  import { prefs, t } from './prefs.svelte'

  let { onback }: { onback: () => void } = $props()
  let dates = $state<string[] | null>(null)
  let chosen = $state<string[]>([])
  let deleted = $state<number | null>(null)
  let failed = $state(false)
  let busy = $state(false)
  let asking = $state(false)

  async function load() {
    chosen = []
    failed = false
    try { dates = await snapshots() } catch { failed = true; dates = [] }
  }
  onMount(load)

  async function remove() {
    busy = true
    const picked = $state.snapshot(chosen)
    try {
      deleted = await deleteSnapshots(picked)
      await load()
    } catch { failed = true }
    busy = false
  }

  const when = (d: string) => new Intl.DateTimeFormat(prefs.lang === 'ar' ? 'ar-u-nu-latn' : 'en', { dateStyle: 'long', timeStyle: 'short' })
    .format(new Date(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10), +d.slice(11, 13), +d.slice(13, 15)))
</script>

<Review>
  {#snippet side()}
    <button class="pill back" onclick={onback}>{t('back')}</button>
    <div class="cat current"><Icon kind="history" /><b>{t('snap.title')}</b></div>
  {/snippet}
  <header>
    <div><h1>{t('snap.title')}</h1><p>{failed ? t('scan.failed') : t('snap.lead')}</p></div>
    <button class="pill" disabled={busy} onclick={() => { deleted = null; load() }}>{t('scan.again')}</button>
  </header>
  {#if deleted !== null}<p class="note" role="status">{fill('snap.done', { n: deleted })}</p>{/if}
  <SelectAll count={dates?.length ?? 0} picked={chosen.length} onchange={(on) => (chosen = on ? [...(dates ?? [])] : [])} />
  <div class="scroll">
    {#if busy || !dates}
      <p class="note" role="status">{t(busy ? 'working' : 'scan.doing')}</p>
    {:else}
      {#each dates as date (date)}
        <div class="item">
          <Check on={chosen.includes(date)} label={when(date)} onchange={(on) => (chosen = on ? [...chosen, date] : chosen.filter((d) => d !== date))} />
          <span class="grow"><strong>{when(date)}</strong><small>{t('snap.local')}</small></span>
        </div>
      {:else}
        <p class="note">{t('snap.empty')}</p>
      {/each}
    {/if}
  </div>
  <Footer summary={fill('snap.selected', { n: chosen.length })} note={t('snap.note')} action={t('snap.delete')} disabled={busy || !chosen.length} onclick={() => (asking = true)} />
</Review>
{#if asking}
  <Confirm title={fill('snap.ask', { n: chosen.length })} lines={[t('snap.note')]} danger={true} action={t('snap.delete')}
    oncancel={() => (asking = false)} onconfirm={() => { asking = false; remove() }} />
{/if}

<style>
  .back { align-self: flex-start; margin-bottom: 4px; }
</style>
