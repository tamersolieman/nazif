<script module lang="ts">
  import { installedPrograms, uninstallProgram, type Program, type Uninstalled } from './backend'
  import { leftovers } from './scan.svelte'

  /** Windows' installed programs, kept while other tabs are open. */
  class Programs {
    list = $state<Program[] | null>(null)
    busy = $state(false)
    failed = $state(false)
    /** The program whose uninstaller is running, and how the last one ended.
        Kept here so switching tabs neither forgets it nor starts a second one. */
    working = $state<string | null>(null)
    result = $state<{ name: string; state: Uninstalled | 'failed' } | null>(null)
    async uninstall(program: Program) {
      if (this.working !== null) return
      this.working = program.name
      this.result = null
      const state = await uninstallProgram(program.id).catch(() => 'failed' as const)
      this.result = { name: program.name, state }
      if (state === 'gone') leftovers.reset()
      await this.load()
      this.working = null
    }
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
  import { fill, isolate, size } from './scan.svelte'
  import { t } from './prefs.svelte'

  let { onleftovers }: { onleftovers: () => void } = $props()
  let query = $state('')
  let asking = $state<Program | null>(null)
  const shown = $derived((programs.list ?? []).filter((p) => `${p.name} ${p.publisher}`.toLowerCase().includes(query.trim().toLowerCase())))
</script>

{#if programs.working !== null}
  <div class="scroll busy"><Scanner small kind="apps" title={fill('programs.running', { name: isolate(programs.working) })} cleaning /></div>
{:else if programs.busy || !programs.list}
  <div class="scroll busy"><Scanner small kind="apps" title={t('scan.doing')} /></div>
{:else}
  {#if programs.result}
    <p class="note" role="status">
      {fill(`programs.${programs.result.state}`, { name: isolate(programs.result.name) })}
      {#if programs.result.state === 'gone'}<button class="pill" onclick={onleftovers}>{t('programs.leftovers')}</button>{/if}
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
    oncancel={() => (asking = null)} onconfirm={() => { const program = asking!; asking = null; programs.uninstall(program) }} />
{/if}

<style>
  .busy { position: relative; }
  input { flex: none; height: 34px; margin: 0 20px 10px; padding: 0 16px; border-radius: 99px; border: 1px solid var(--edge); background: var(--glass); }
  input::placeholder { color: var(--tx3); }
</style>
