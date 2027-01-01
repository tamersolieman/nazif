<script lang="ts">
  import { onMount } from 'svelte'
  import Hero from './Hero.svelte'
  import Icon from './Icon.svelte'
  import Review from './Review.svelte'
  import Scanner from './Scanner.svelte'
  import Traces from './Traces.svelte'
  import { appPermissions, openPane, type Permission } from './backend'
  import { windows } from './platform'
  import { t, type Key } from './prefs.svelte'

  let { started = $bindable(), tab = $bindable() }: { started: boolean; tab: 'permissions' | 'items' } = $props()
  let list = $state<Permission[] | null>(null)
  let failed = $state(false)
  // Windows lists these itself, so each Settings page is just a shortcut there.
  const hidden = windows ? ['camera', 'microphone', 'location', 'files'] : ['camera', 'microphone', 'location', 'folders']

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
  <Hero kind="privacy" title={t('privacy.title')} lead={t('privacy.lead')}
    features={[
      { icon: 'privacy', title: t('privacy.feature'), text: t('privacy.feature.detail') },
      { icon: 'history', title: t('privacy.items'), text: t('privacy.items.detail') },
    ]}
    action={{ label: t('scan.start'), onclick: start }} />
{:else}
  <Review>
    {#snippet side()}
      <button class="cat" aria-pressed={tab === 'permissions'} onclick={() => (tab = 'permissions')}><Icon kind="privacy" /><b>{t('privacy.feature')}</b></button>
      <button class="cat" aria-pressed={tab === 'items'} onclick={() => (tab = 'items')}><Icon kind="history" /><b>{t('privacy.items')}</b></button>
    {/snippet}
    <header>
      <div><h1>{t(tab === 'items' ? 'privacy.items' : 'perm.list.title')}</h1><p>{t(tab === 'items' ? 'traces.lead' : 'perm.list.lead')}</p></div>
      {#if tab === 'permissions'}<button class="pill" disabled={!list && !failed} onclick={load}>{t('scan.again')}</button>{/if}
    </header>
    {#if tab === 'items'}
      <Traces />
    {:else}
    <div class="scroll">
      {#if failed}
        <p class="note" role="alert">{t('perm.failed')}</p>
      {:else if !list}
        <div class="busy"><Scanner small kind="privacy" title={t('scan.doing')} /></div>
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
  </Review>
{/if}

<style>
  footer { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 12px 20px; border-top: 1px solid var(--edge); }
  .busy { position: relative; height: 260px; }
  footer span { width: 100%; font-size: 13px; color: var(--tx3); }
</style>
