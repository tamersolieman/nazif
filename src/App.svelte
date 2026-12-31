<script lang="ts">
  import { onMount } from 'svelte'
  import { hasFullDiskAccess, openFullDiskAccessSettings } from './lib/backend'
  import { apply, prefs, t } from './lib/prefs.svelte'
  import type { Page } from './lib/pages'
  import Choices from './lib/Choices.svelte'
  import Cleanup from './lib/Cleanup.svelte'
  import Apps from './lib/Apps.svelte'
  import Files from './lib/Files.svelte'
  import Space from './lib/Space.svelte'
  import Tools from './lib/Tools.svelte'
  import { cleanup, leftovers, uninstaller, type Area } from './lib/scan.svelte'
  import { space } from './lib/lens.svelte'
  import Settings from './lib/Settings.svelte'
  import SkyScreen from './lib/SkyScreen.svelte'
  import TopBar from './lib/TopBar.svelte'

  let step = $state<'welcome' | 'permission' | 'app'>(prefs.onboarded ? 'app' : 'welcome')
  let page = $state<Page>('home')
  let access = $state(false)
  let focus = $state<Area>('junk')
  let filesTab = $state<'downloads' | 'large' | 'dupes'>('downloads')
  let appsTab = $state<'uninstaller' | 'leftovers'>('uninstaller')
  const sheet = $derived(
    page === 'settings' || page === 'files' || page === 'tools' || (page === 'cleanup' && cleanup.stage === 'review') ||
    (page === 'space' && space.view !== null) || (page === 'apps' && (uninstaller.stage !== 'idle' || leftovers.stage !== 'idle')),
  )
  const onSky = $derived(!sheet)

  function openTool(tool: 'ai' | 'leftovers' | 'duplicates') {
    if (tool === 'ai') return openCleanup('ai')
    if (tool === 'duplicates') { filesTab = 'dupes'; page = 'files' }
    else { appsTab = 'leftovers'; page = 'apps'; if (leftovers.stage === 'idle') leftovers.scan() }
  }

  // The removal log lives in Settings.
  const showLog = () => (page = 'settings')
  function openCleanup(area: Area = 'junk') {
    focus = area
    page = 'cleanup'
    if (cleanup.stage !== 'review') cleanup.scan()
  }

  apply()

  function finish() {
    prefs.onboarded = true
    apply()
    step = 'app'
  }

  onMount(() => {
    const check = async () => {
      if (document.hidden) return
      access = await hasFullDiskAccess()
      if (access && step === 'permission') finish()
    }
    check()
    // Only poll while waiting for the permission; otherwise a focus check is enough.
    const timer = setInterval(() => { if (step === 'permission') check() }, 2000)
    window.addEventListener('focus', check)
    return () => { clearInterval(timer); window.removeEventListener('focus', check) }
  })
</script>

<main>
  <div class="drag" data-tauri-drag-region></div>
  {#if step === 'welcome'}
    <SkyScreen title={t('welcome.title')} lead={t('welcome.lead')}>
      {#snippet actions()}<button class="btn" onclick={() => (step = 'permission')}>{t('welcome.continue')}</button>{/snippet}
      {#snippet aside()}<Choices />{/snippet}
    </SkyScreen>
  {:else if step === 'permission'}
    <SkyScreen title={t('perm.title')} lead={t('perm.lead')}>
      {#snippet actions()}
        <button class="btn" onclick={openFullDiskAccessSettings}>{t('perm.open')}</button>
        <button class="btn secondary" onclick={finish}>{t('perm.later')}</button>
      {/snippet}
      {#snippet aside()}
        <ol>
          {#each [1, 2, 3] as const as n}
            <li><b>{n}</b><div><strong>{t(`perm.step${n}`)}</strong><span>{t(`perm.step${n}.detail`)}</span></div></li>
          {/each}
        </ol>
      {/snippet}
    </SkyScreen>
  {:else}
    {#if page === 'home'}
      <SkyScreen title={t('home.title')} lead={t('home.lead')}>
        {#snippet actions()}
          <button class="btn" onclick={() => openCleanup()}>{t('home.scan')}</button>
          <span class={['status', { ok: access }]} role="status"><i aria-hidden="true">{access ? '✓' : '!'}</i>{t(access ? 'home.access.on' : 'home.access.off')}</span>
          {#if !access}<button class="btn secondary" onclick={() => (step = 'permission')}>{t('home.access.fix')}</button>{/if}
        {/snippet}
      </SkyScreen>
    {:else if page === 'cleanup'}
      <Cleanup {focus} onlog={showLog} />
    {:else if page === 'files'}
      <Files bind:tab={filesTab} onlog={showLog} />
    {:else if page === 'apps'}
      <Apps bind:tab={appsTab} onlog={showLog} />
    {:else if page === 'space'}
      <Space onlog={showLog} />
    {:else if page === 'tools'}
      <Tools onopen={openTool} />
    {:else if page === 'settings'}
      <Settings />
    {:else}
      <SkyScreen title={t('soon.title')} lead={t('soon.lead')} />
    {/if}
    <TopBar bind:page {onSky} />
  {/if}
</main>

<style>
  main { position: relative; height: 100%; }
  .drag { position: absolute; top: 0; left: 0; right: 0; height: 40px; z-index: 1; }
  ol { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: 16px; min-height: 80px; border-bottom: 1px solid var(--sky-line); }
  li:last-child { border-bottom: 0; }
  b { flex: none; width: 36px; height: 36px; border-radius: 999px; display: flex; align-items: center; justify-content: center; background: var(--sky-ac); color: var(--sky-on); }
  li strong { display: block; font-size: 17px; }
  li span { font-size: 14px; color: var(--sky-sub); }
  /* A plain line of text, so it does not pass for a button. */
  .status { display: inline-flex; align-items: center; gap: 10px; min-height: 52px; font-weight: 700; color: var(--sky-sub); }
  .status i { flex: none; width: 22px; height: 22px; border-radius: 999px; display: flex; align-items: center; justify-content: center; font-style: normal; font-size: 13px; font-weight: 900; background: var(--amb); color: #142f3f; }
  .status.ok i { background: var(--ok); color: var(--bg); }
</style>
