<script lang="ts">
  import { onMount } from 'svelte'
  import SkyScreen from './SkyScreen.svelte'
  import Traces from './Traces.svelte'
  import { appPermissions, openPane, type Permission } from './backend'
  import { t, type Key } from './prefs.svelte'

  let { started = $bindable(), tab = $bindable() }: { started: boolean; tab: 'permissions' | 'items' } = $props()
  let list = $state<Permission[] | null>(null)
  let failed = $state(false)
  const hidden = ['camera', 'microphone', 'location', 'folders']

  async function load() {
    failed = false
    list = null
    try { list = await appPermissions() } catch { failed = true }
  }
  onMount(() => { if (started) load() })
  const start = () => { started = true; load() }
  const name = (service: string) => t(`service.${service}` as Key)
</script>

{#if !started}
  <SkyScreen title={t('privacy.title')} lead={t('privacy.lead')}>
    {#snippet actions()}<button class="btn" onclick={start}>{t('scan.start')}</button>{/snippet}
    {#snippet aside()}
      <div class="feature"><strong>{t('privacy.feature')}</strong><span>{t('privacy.feature.detail')}</span></div>
      <div class="feature"><strong>{t('privacy.items')}</strong><span>{t('privacy.items.detail')}</span></div>
    {/snippet}
  </SkyScreen>
{:else}
  <div class="sheet">
    <header>
      <div><h1>{t(tab === 'items' ? 'privacy.items' : 'perm.list.title')}</h1><p>{t(tab === 'items' ? 'traces.lead' : 'perm.list.lead')}</p></div>
      {#if tab === 'permissions'}<button class="pill" disabled={!list && !failed} onclick={load}>{t('scan.again')}</button>{/if}
    </header>
    <nav class="tabs" aria-label={t('tabs.label')}>
      <button aria-pressed={tab === 'permissions'} onclick={() => (tab = 'permissions')}>{t('privacy.feature')}</button>
      <button aria-pressed={tab === 'items'} onclick={() => (tab = 'items')}>{t('privacy.items')}</button>
    </nav>
    {#if tab === 'items'}
      <Traces />
    {:else}
    <div class="scroll">
      {#if failed}
        <p class="note" role="alert">{t('perm.failed')}</p>
      {:else if !list}
        <p class="note" role="status">{t('scan.doing')}</p>
      {:else}
        {#each list as app}
          <div class="item">
            <span class="grow"><strong><bdi>{app.name}</bdi></strong><small>{app.services.map(name).join(' · ')}</small></span>
            {#if app.review}<span class="chip">{t(`perm.${app.review}`)}</span>{/if}
            <button class="pill" onclick={() => openPane(app.services[0])}>{t('settings.change')}</button>
          </div>
        {:else}
          <p class="note">{t('perm.empty')}</p>
        {/each}
      {/if}
    </div>
    <footer>
      <span>{t('perm.hidden')}</span>
      {#each hidden as service}<button class="pill" onclick={() => openPane(service)}>{name(service)}</button>{/each}
    </footer>
    {/if}
  </div>
{/if}

<style>
  footer { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 14px 0 22px; border-top: 1px solid var(--line); }
  footer span { width: 100%; font-size: 13px; color: var(--tx3); }
</style>
