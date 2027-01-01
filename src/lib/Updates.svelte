<script lang="ts">
  import Confirm from './Confirm.svelte'
  import { updateApp, type Update } from './backend'
  import { updates } from './checker.svelte'
  import { fill, isolate } from './scan.svelte'
  import { t } from './prefs.svelte'

  let asking = $state<Update | null>(null)

  async function update(item: Update) {
    if (item.by === 'feed') return updateApp(item.id).catch(() => {})
    updates.states[item.id] = 'running'
    try {
      await updateApp(item.id)
      updates.states[item.id] = 'done'
    } catch { updates.states[item.id] = 'failed' }
  }
  const running = $derived(Object.values(updates.states).includes('running'))
</script>

<div class="scroll">
  {#if updates.busy}
    <p class="note" role="status">{t('updates.checking')}</p>
  {:else if updates.data}
    {#if !updates.data.brew}<p class="note">{t('updates.nobrew')}</p>{/if}
    {#each updates.data.found as item (item.id)}
      <div class="item">
        <span class="grow"><strong><bdi>{item.name}</bdi></strong><small dir="ltr">{item.from} → {item.to}</small></span>
        <span class="chip">{item.by === 'brew' ? 'Homebrew' : item.by === 'winget' ? 'winget' : t('updates.feed')}</span>
        {#if updates.states[item.id] === 'done'}
          <span class="chip ok" role="status">{t('updates.updated')}</span>
        {:else}
          {#if updates.states[item.id] === 'failed'}<small role="alert">{t('updates.failed')}</small>{/if}
          <button class="pill" disabled={running} onclick={() => (item.by === 'feed' ? update(item) : (asking = item))}>
            {t(updates.states[item.id] === 'running' ? 'task.running' : item.by === 'feed' ? 'updates.open' : 'updates.brew')}
          </button>
        {/if}
      </div>
    {:else}
      <p class="note">{t('updates.none')}</p>
    {/each}
    {#if updates.data.store}<p class="note">{fill('updates.store', { n: updates.data.store })}</p>{/if}
  {:else}
    {#if updates.failed}<p class="note">{t('scan.failed')}</p>{/if}
    <button class="pill check" onclick={() => updates.check()}>{t('updates.check')}</button>
  {/if}
</div>
{#if asking}
  <Confirm title={fill('updates.ask', { name: isolate(asking.name) })} lines={[t('updates.ask.detail')]} danger={false} action={t('updates.brew')}
    oncancel={() => (asking = null)} onconfirm={() => { const item = asking!; asking = null; update(item) }} />
{/if}

<style>
  .check { margin: 20px; }
  .item small[dir='ltr'] { text-align: left; }
</style>
