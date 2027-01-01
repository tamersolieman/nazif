<script module lang="ts">
  import { installedPrograms, type Program } from './backend'

  /** Windows' installed programs, kept while other tabs are open. */
  class Programs {
    list = $state<Program[] | null>(null)
    busy = $state(false)
    failed = $state(false)
    async load() {
      if (this.busy) return
      this.busy = true
      this.failed = false
      try { this.list = await installedPrograms() } catch { this.failed = true; this.list = [] }
      this.busy = false
    }
  }
  export const programs = new Programs()
</script>

<script lang="ts">
  import Confirm from './Confirm.svelte'
  import Scanner from './Scanner.svelte'
  import { uninstallProgram, type Uninstalled } from './backend'
  import { fill, isolate, leftovers, size } from './scan.svelte'
  import { t } from './prefs.svelte'

  let { onleftovers }: { onleftovers: () => void } = $props()
  let query = $state('')
  let asking = $state<Program | null>(null)
  let working = $state<string | null>(null)
  let result = $state<{ name: string; state: Uninstalled | 'failed' } | null>(null)
  const shown = $derived((programs.list ?? []).filter((p) => `${p.name} ${p.publisher}`.toLowerCase().includes(query.trim().toLowerCase())))

  async function uninstall(program: Program) {
    working = program.name
    result = null
    const state = await uninstallProgram(program.id).catch(() => 'failed' as const)
    result = { name: program.name, state }
    if (state === 'gone') leftovers.reset()
    await programs.load()
    working = null
  }
</script>

{#if working !== null}
  <div class="scroll busy"><Scanner small kind="apps" title={fill('programs.running', { name: isolate(working) })} cleaning /></div>
{:else if programs.busy || !programs.list}
  <div class="scroll busy"><Scanner small kind="apps" title={t('scan.doing')} /></div>
{:else}
  {#if result}
    <p class="note" role="status">
      {fill(`programs.${result.state}`, { name: isolate(result.name) })}
      {#if result.state === 'gone'}<button class="pill" onclick={onleftovers}>{t('programs.leftovers')}</button>{/if}
    </p>
  {/if}
  {#if programs.failed}<p class="note" role="alert">{t('scan.failed')}</p>{/if}
  <input type="search" bind:value={query} aria-label={t('programs.search')} placeholder={t('programs.search')} />
  <div class="scroll">
    {#each shown as program (program.id)}
      <div class="item">
        <span class="grow"><strong><bdi>{program.name}</bdi></strong><small><bdi>{[program.publisher, program.version].filter(Boolean).join(' · ')}</bdi></small></span>
        {#if program.bytes}<b dir="ltr">{size(program.bytes)}</b>{/if}
        <button class="pill" onclick={() => (asking = program)}>{t('uninstall.action')}</button>
      </div>
    {:else}
      <p class="note">{t('uninstall.empty')}</p>
    {/each}
  </div>
{/if}
{#if asking}
  <Confirm title={fill('uninstall.ask', { name: isolate(asking.name) })} lines={[t('programs.ask.detail')]} danger={true} action={t('uninstall.action')}
    oncancel={() => (asking = null)} onconfirm={() => { const program = asking!; asking = null; uninstall(program) }} />
{/if}

<style>
  .busy { position: relative; }
  input { flex: none; height: 34px; margin: 0 20px 10px; padding: 0 16px; border-radius: 99px; border: 1px solid var(--edge); background: var(--glass); }
  input::placeholder { color: var(--tx3); }
</style>
