<script lang="ts">
  import { onMount } from 'svelte'
  import Hero from './Hero.svelte'
  import Icon from './Icon.svelte'
  import Review from './Review.svelte'
  import Scanner from './Scanner.svelte'
  import { windows } from './platform'
  import { openPane, runMaintenance, setStartupItem, startupItems, type Startup, type TaskResult } from './backend'
  import { t } from './prefs.svelte'

  type Tab = 'tasks' | 'startup'
  let { tab = $bindable(), started = $bindable() }: { tab: Tab; started: boolean } = $props()
  type Task = 'dns' | 'spotlight' | 'memory' | 'disk' | 'files' | 'optimize'
  const tasks: Task[] = windows ? ['dns', 'disk', 'files', 'optimize'] : ['dns', 'spotlight', 'memory', 'disk']
  // The ones that need an administrator.
  const admin = (task: Task) => (windows ? task !== 'dns' : task !== 'disk')
  let states = $state<Partial<Record<Task, TaskResult | 'running'>>>({})
  let data = $state<Startup | null>(null)
  let failed = $state(false)
  let busy = $state(false)
  const running = $derived(Object.values(states).includes('running'))

  async function load() { data = await startupItems().catch(() => null) }
  onMount(load)

  async function run(task: Task) {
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
  <Hero kind="performance" title={t('perf.title')} lead={t('perf.lead')}
    features={[
      { icon: 'tools', title: t('perf.tasks'), text: t('perf.tasks.detail') },
      { icon: 'performance', title: t('perf.startup'), text: t('perf.startup.detail') },
    ]}
    action={{ label: t('tools.open'), onclick: () => (started = true) }} />
{:else}
  <Review>
    {#snippet side()}
      <button class="cat" aria-pressed={tab === 'tasks'} onclick={() => (tab = 'tasks')}><Icon kind="tools" /><b>{t('perf.tasks')}</b></button>
      <button class="cat" aria-pressed={tab === 'startup'} onclick={() => (tab = 'startup')}><Icon kind="performance" /><b>{t('perf.startup')}</b></button>
    {/snippet}
    <header>
      <div><h1>{t(`perf.${tab}`)}</h1><p>{t(tab === 'tasks' ? 'tasks.lead' : 'startup.lead')}</p></div>
      {#if tab === 'startup'}<button class="pill" disabled={busy} onclick={load}>{t('scan.again')}</button>{/if}
    </header>
    <div class="scroll">
      {#if tab === 'tasks'}
        {#each tasks as task}
          <div class="item">
            <span class="grow"><strong>{t(`task.${task}`)}</strong><small>{t(`task.${task}.detail`)}</small></span>
            {#if admin(task)}<span class="chip">{t('task.admin')}</span>{/if}
            {#if states[task]}<span role="status" class={['chip', { ok: states[task] === 'done' }]}>{t(`task.${states[task]}`)}</span>{/if}
            <button class="pill" disabled={running} onclick={() => run(task)}>{t('task.run')}</button>
          </div>
        {/each}
      {:else if !data}
        <div class="busy"><Scanner small kind="performance" title={t('scan.doing')} /></div>
      {:else}
        {#if failed}<p class="note" role="alert">{t('startup.failed')}</p>{/if}
        {#if !windows}
        <h2>{t('startup.login')}</h2>
        {#each data.login ?? [] as item}
          <div class="item">
            <span class="grow"><strong><bdi>{item.name}</bdi></strong></span>
            <button class="pill" onclick={() => openPane('login')}>{t('settings.change')}</button>
          </div>
        {:else}
          <p class="note">{t(data.login ? 'startup.login.none' : 'startup.login.failed')}</p>
        {/each}
        {/if}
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
  </Review>
{/if}

<style>
  .item strong[dir='ltr'], .item small[dir='ltr'] { text-align: left; }
  .busy { position: relative; height: 260px; }
  .switch { flex: none; width: 44px; height: 26px; padding: 2px; display: flex; border: 0; border-radius: 999px; background: var(--hair); }
  .switch i { width: 22px; height: 22px; border-radius: 999px; background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, .3); }
  .switch[aria-checked='true'] { background: var(--c5); justify-content: flex-end; }
  .switch:disabled { opacity: .5; }
</style>
