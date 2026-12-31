<script lang="ts">
  import { onMount } from 'svelte'
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Footer from './Footer.svelte'
  import { downloads, fill, size, total } from './scan.svelte'
  import { t } from './prefs.svelte'

  let { onlog }: { onlog: () => void } = $props()
  let asking = $state(false)
  const chosen = $derived(downloads.chosen)
  onMount(() => { if (downloads.stage === 'idle') downloads.scan() })
</script>

<div class="page">
  <header>
    <div><h1>{t('downloads.title')}</h1><p>{downloads.failed ? t('scan.failed') : t('downloads.lead')}</p></div>
    {#if downloads.stage === 'done'}<button class="pill" onclick={onlog}>{t('done.log')}</button>{/if}
    <button class="pill" disabled={downloads.stage === 'scanning' || downloads.stage === 'working'} onclick={() => downloads.scan()}>{t('scan.again')}</button>
  </header>
  <div class="list">
    {#if downloads.stage === 'scanning' || downloads.stage === 'working'}
      <p class="empty" role="status">{t(downloads.stage === 'scanning' ? 'scan.doing' : 'working')}</p>
    {:else if downloads.stage === 'done'}
      <p class="empty" role="status">{fill('done.moved', { size: size(downloads.result.moved) })}
        {#if downloads.result.skipped}· {t('done.skipped')}: {downloads.result.skipped}{/if}</p>
    {:else}
      {#each downloads.items as item (item.id)}
        <div class="row">
          <Check on={item.selected} label={item.name} onchange={(on) => (item.selected = on)} />
          <span><strong><bdi>{item.name}</bdi></strong><small>{fill('downloads.changed', { n: item.days })}</small></span>
          <b dir="ltr">{size(item.bytes)}</b>
        </div>
      {:else}
        <p class="empty">{t('review.empty')}</p>
      {/each}
    {/if}
  </div>
  <Footer summary={fill('review.selected', { total: size(total(chosen)) })} note={t('downloads.note')} action={t('confirm.move')}
    disabled={downloads.stage !== 'review' || !chosen.length} onclick={() => (asking = true)} />
</div>
{#if asking}
  <Confirm title={fill('confirm.title', { total: size(total(chosen)) })} lines={[fill('confirm.trash', { size: size(total(chosen)) })]} danger={false}
    action={t('confirm.move')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; downloads.remove() }} />
{/if}

<style>
  .page { position: absolute; top: 58px; bottom: 0; left: 56px; right: 56px; display: flex; flex-direction: column; }
  header { display: flex; align-items: flex-end; gap: 10px; padding: 22px 0 16px; }
  header div { flex: 1; }
  h1 { font-size: 40px; }
  header p { color: var(--tx2); }
  .pill { min-height: 42px; padding: 0 20px; border-radius: 999px; border: 1px solid var(--line2); background: transparent; font-weight: 800; }
  .list { flex: 1; min-height: 0; overflow: auto; }
  .row { display: flex; align-items: center; gap: 12px; min-height: 64px; border-bottom: 1px solid var(--line); }
  .row span { flex: 1; min-width: 0; }
  strong { display: block; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { font-size: 13px; color: var(--tx3); }
  b { font-weight: 500; font-size: 14px; color: var(--tx2); }
  .empty { padding: 24px 0; color: var(--tx2); }
</style>
