<script lang="ts">
  import { onMount } from 'svelte'
  import SkyScreen from './SkyScreen.svelte'
  import { openPane, runMaintenance, setStartupItem, startupItems, type Startup, type TaskResult } from './backend'
  import { t } from './prefs.svelte'

  type Tab = 'tasks' | 'startup'
  let { tab = $bindable(), started = $bindable() }: { tab: Tab; started: boolean } = $props()
  const tasks = ['dns', 'spotlight', 'memory', 'disk'] as const
  let states = $state<Partial<Record<(typeof tasks)[number], TaskResult | 'running'>>>({})
  let data = $state<Startup | null>(null)
  let failed = $state(false)
  let busy = $state(false)
  const running = $derived(Object.values(states).includes('running'))

  async function load() { data = await startupItems().catch(() => null) }
  onMount(load)

  async function run(task: (typeof tasks)[number]) {
    states[task] = 'running'
    states[task] = await runMaintenance(task).catch(() => 'failed' as const)
  }

  async function flip(id: number, on: boolean) {
    busy = true
    failed = false
    try { await setStartupItem(id, on) } catch { failed = true }
    await load()
    busy = false
  }
</script>

{#if !started}
  <SkyScreen title={t('perf.title')} lead={t('perf.lead')}>
    {#snippet actions()}<button class="btn" onclick={() => (started = true)}>{t('tools.open')}</button>{/snippet}
    {#snippet aside()}
      <div class="feature"><strong>{t('perf.tasks')}</strong><span>{t('perf.tasks.detail')}</span></div>
      <div class="feature"><strong>{t('perf.startup')}</strong><span>{t('perf.startup.detail')}</span></div>
    {/snippet}
  </SkyScreen>
{:else}
  <div class="sheet">
    <header>
      <div><h1>{t(`perf.${tab}`)}</h1><p>{t(tab === 'tasks' ? 'tasks.lead' : 'startup.lead')}</p></div>
      {#if tab === 'startup'}<button class="pill" disabled={busy} onclick={load}>{t('scan.again')}</button>{/if}
    </header>
    <nav class="tabs" aria-label={t('tabs.label')}>
      {#each ['tasks', 'startup'] as const as id}<button aria-pressed={tab === id} onclick={() => (tab = id)}>{t(`perf.${id}`)}</button>{/each}
    </nav>
    <div class="scroll">
      {#if tab === 'tasks'}
        {#each tasks as task}
          <div class="item">
            <span class="grow"><strong>{t(`task.${task}`)}</strong><small>{t(`task.${task}.detail`)}</small></span>
            {#if task !== 'disk'}<span class="chip">{t('task.admin')}</span>{/if}
            {#if states[task]}<span role="status" class={['chip', { ok: states[task] === 'done' }]}>{t(`task.${states[task]}`)}</span>{/if}
            <button class="pill" disabled={running} onclick={() => run(task)}>{t('task.run')}</button>
          </div>
        {/each}
      {:else if !data}
        <p class="note" role="status">{t('scan.doing')}</p>
      {:else}
        {#if failed}<p class="note" role="alert">{t('startup.failed')}</p>{/if}
        <h2>{t('startup.login')}</h2>
        {#each data.login ?? [] as item}
          <div class="item">
            <span class="grow"><strong><bdi>{item.name}</bdi></strong></span>
            <button class="pill" onclick={() => openPane('login')}>{t('settings.change')}</button>
          </div>
        {:else}
          <p class="note">{t(data.login ? 'startup.login.none' : 'startup.login.failed')}</p>
        {/each}
        <h2>{t('startup.background')}</h2>
        {#each data.background as item (item.folder + item.label)}
          <div class="item">
            <span class="grow"><strong dir="ltr">{item.label}</strong><small dir="ltr">{item.folder}</small></span>
            {#if item.leftover}<span class="chip">{t('startup.leftover')}</span>{/if}
            {#if item.id === null}
              <small>{t(item.on ? 'startup.on' : 'startup.off')}</small>
              <button class="pill" onclick={() => openPane('login')}>{t('settings.change')}</button>
            {:else}
              <button class="switch" role="switch" aria-checked={item.on} aria-label={item.label} disabled={busy} onclick={() => flip(item.id!, !item.on)}><i></i></button>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  </div>
{/if}

<style>
  .item strong[dir='ltr'], .item small[dir='ltr'] { text-align: left; }
  .switch { flex: none; width: 44px; height: 26px; padding: 2px; display: flex; border: 0; border-radius: 999px; background: var(--line2); }
  .switch i { width: 22px; height: 22px; border-radius: 999px; background: var(--card); }
  .switch[aria-checked='true'] { background: var(--ac); justify-content: flex-end; }
  .switch:disabled { opacity: .5; }
</style>
