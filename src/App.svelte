<script lang="ts">
  import { onMount } from 'svelte'
  import { listen } from '@tauri-apps/api/event'
  import { isTauri } from '@tauri-apps/api/core'
  import { hasFullDiskAccess, openFullDiskAccessSettings, setMenuBar } from './lib/backend'
  import { apply, prefs, t } from './lib/prefs.svelte'
  import type { Page } from './lib/pages'
  import Choices from './lib/Choices.svelte'
  import Cleanup from './lib/Cleanup.svelte'
  import Apps from './lib/Apps.svelte'
  import Files from './lib/Files.svelte'
  import Space from './lib/Space.svelte'
  import Tools, { type Tool } from './lib/Tools.svelte'
  import Home from './lib/Home.svelte'
  import Performance from './lib/Performance.svelte'
  import Privacy from './lib/Privacy.svelte'
  import Snapshots from './lib/Snapshots.svelte'
  import ScreenClean from './lib/ScreenClean.svelte'
  import { smart } from './lib/smart.svelte'
  import { cleanup, leftovers, uninstaller, type Area } from './lib/scan.svelte'
  import { space } from './lib/lens.svelte'
  import Settings from './lib/Settings.svelte'
  import SkyScreen from './lib/SkyScreen.svelte'
  import TopBar from './lib/TopBar.svelte'

  let step = $state<'welcome' | 'permission' | 'app'>(prefs.onboarded ? 'app' : 'welcome')
  let page = $state<Page>('home')
  let access = $state(false)
  let focus = $state<Area>('junk')
  let filesTab = $state<'downloads' | 'large' | 'dupes' | 'similar'>('downloads')
  let appsTab = $state<'uninstaller' | 'leftovers' | 'updates'>('uninstaller')
  let privacyTab = $state<'permissions' | 'items'>('permissions')
  let wiping = $state(false)
  let perfTab = $state<'tasks' | 'startup'>('tasks')
  let perfStarted = $state(false)
  let privacyStarted = $state(false)
  let snapshotsOpen = $state(false)
  const sheet = $derived(
    (page === 'performance' && perfStarted) || (page === 'privacy' && privacyStarted) ||
    page === 'settings' || page === 'files' || page === 'tools' || (page === 'cleanup' && cleanup.stage === 'review') ||
    (page === 'space' && space.view !== null) || (page === 'apps' && (appsTab === 'updates' || uninstaller.stage !== 'idle' || leftovers.stage !== 'idle')),
  )
  const onSky = $derived(!sheet)

  function openTool(tool: Tool) {
    if (tool === 'snapshots') { snapshotsOpen = true; return }
    if (tool === 'permissions') { privacyTab = 'permissions'; privacyStarted = true; page = 'privacy'; return }
    if (tool === 'screen') { wiping = true; return }
    if (tool === 'updates') { appsTab = 'updates'; page = 'apps'; return }
    if (tool === 'menubar') { page = 'settings'; return }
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

  // The menu bar item, in the interface's language.
  $effect(() => {
    const labels = prefs.menubar
      ? { disk: t('menu.disk'), memory: t('menu.memory'), trash: t('menu.trash'), smart: t('menu.smart'), open: t('menu.open'), quit: t('menu.quit') }
      : null
    setMenuBar(labels).catch(() => {})
  })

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
    const stop = isTauri() ? listen('smart', () => { if (step === 'app') { wiping = false; page = 'home'; smart.scan() } }) : null
    // Only poll while waiting for the permission; otherwise a focus check is enough.
    const timer = setInterval(() => { if (step === 'permission') check() }, 2000)
    window.addEventListener('focus', check)
    return () => { clearInterval(timer); window.removeEventListener('focus', check); stop?.then((off) => off()) }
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
      <Home {access} onaccess={() => (step = 'permission')} oncleanup={() => (page = 'cleanup')}
        onstartup={() => { perfTab = 'startup'; perfStarted = true; page = 'performance' }}
        onprivacy={() => { privacyTab = 'permissions'; privacyStarted = true; page = 'privacy' }} />
    {:else if page === 'performance'}
      <Performance bind:tab={perfTab} bind:started={perfStarted} />
    {:else if page === 'privacy'}
      <Privacy bind:started={privacyStarted} bind:tab={privacyTab} />
    {:else if page === 'tools' && snapshotsOpen}
      <Snapshots onback={() => (snapshotsOpen = false)} />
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
    {#if wiping}<ScreenClean onexit={() => (wiping = false)} />{/if}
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
</style>
