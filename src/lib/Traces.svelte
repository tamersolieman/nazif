<script lang="ts">
  import { onMount } from 'svelte'
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Footer from './Footer.svelte'
  import SelectAll from './SelectAll.svelte'
  import { clearTraces, openPane, privacyTraces, type Trace } from './backend'
  import { fill, size } from './scan.svelte'
  import { t, type Key } from './prefs.svelte'

  let traces = $state<Trace[] | null>(null)
  let wifi = $state(0)
  let chosen = $state<number[]>([])
  let result = $state<{ n: number; total: number } | null>(null)
  let failed = $state(false)
  let busy = $state(false)
  let asking = $state(false)

  async function load() {
    chosen = []
    traces = null
    failed = false
    try { ({ traces, wifi } = await privacyTraces()) } catch { failed = true; traces = [] }
  }
  onMount(load)

  const open = $derived((traces ?? []).filter((i) => !i.open))
  const picked = $derived(open.filter((i) => chosen.includes(i.id)))
  const bytes = $derived(picked.reduce((n, i) => n + i.bytes, 0))
  const source = (s: string) => (s === 'recent' ? t('trace.recent') : s)

  async function clear() {
    busy = true
    const ids = picked.map((i) => i.id)
    try {
      result = { n: await clearTraces(ids), total: ids.length }
      await load()
    } catch { failed = true }
    busy = false
  }
</script>

{#if result}<p class="result" role="status">{fill('trace.done', { n: result.n, total: result.total })}</p>{/if}
{#if failed}<p class="result" role="alert">{t('scan.failed')}</p>{/if}
<SelectAll count={open.length} picked={picked.length} onchange={(on) => (chosen = on ? open.map((i) => i.id) : [])} />
<div class="scroll">
  {#if busy || !traces}
    <p class="note" role="status">{t(busy ? 'working' : 'scan.doing')}</p>
  {:else}
    {#each traces as item (item.id)}
      <div class="item">
        {#if item.open}
          <i></i>
        {:else}
          <Check on={chosen.includes(item.id)} label={`${source(item.source)} ${t(`trace.${item.kind}` as Key)}`}
            onchange={(on) => (chosen = on ? [...chosen, item.id] : chosen.filter((i) => i !== item.id))} />
        {/if}
        <span class="grow"><strong><bdi>{source(item.source)}</bdi></strong><small>{t(`trace.${item.kind}` as Key)}</small></span>
        {#if item.open}<span class="chip">{t('trace.open')}</span>{/if}
        <b dir="ltr">{size(item.bytes)}</b>
      </div>
    {:else}
      <p class="note">{t('trace.empty')}</p>
    {/each}
    {#if wifi}
      <div class="item">
        <i></i>
        <span class="grow"><strong>{t('trace.wifi')}</strong><small>{fill('trace.wifi.detail', { n: wifi })}</small></span>
        <button class="pill" onclick={() => openPane('wifi')}>{t('settings.change')}</button>
      </div>
    {/if}
  {/if}
</div>
<Footer summary={fill('review.selected', { total: size(bytes) })} note={t('trace.note')} action={t('trace.clear')} disabled={busy || !picked.length} onclick={() => { result = null; asking = true }} />
{#if asking}
  <Confirm title={fill('trace.ask', { total: size(bytes) })} lines={[t('trace.note'), ...(picked.some((i) => i.kind === 'cookies') ? [t('trace.signout')] : [])]}
    danger={true} action={t('trace.clear')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; clear() }} />
{/if}

<style>
  i { width: 24px; }
  .result { padding: 0 20px 10px; color: var(--tx2); }
</style>
