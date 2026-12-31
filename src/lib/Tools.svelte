<script module lang="ts">
  export type Tool = 'ai' | 'leftovers' | 'duplicates' | 'permissions' | 'snapshots'
</script>

<script lang="ts">
  import { t, type Key } from './prefs.svelte'
  let { onopen }: { onopen: (tool: Tool) => void } = $props()
  let query = $state('')
  const open: string[] = ['ai', 'leftovers', 'duplicates', 'permissions', 'snapshots']
  const tools = ['ai', 'leftovers', 'duplicates', 'permissions', 'snapshots', 'screen', 'updates', 'menubar', 'assistant']
  const shown = $derived(tools.filter((id) => (t(`tool.${id}` as Key) + t(`tool.${id}.detail` as Key)).toLowerCase().includes(query.trim().toLowerCase())))
</script>

<div class="page">
  <header>
    <div><h1>{t('tools.title')}</h1><p>{t('tools.lead')}</p></div>
    <input type="search" bind:value={query} aria-label={t('tools.search')} placeholder={t('tools.search')} />
  </header>
  <div class="grid">
    {#each shown as id}
      <section>
        <strong>{t(`tool.${id}` as Key)}</strong>
        <p>{t(`tool.${id}.detail` as Key)}</p>
        {#if open.includes(id)}<button onclick={() => onopen(id as Tool)}>{t('tools.open')}</button>{:else}<em>{t('tools.later')}</em>{/if}
      </section>
    {/each}
  </div>
</div>

<style>
  .page { position: absolute; top: 58px; bottom: 0; left: 56px; right: 56px; overflow: auto; padding-bottom: 24px; }
  header { display: flex; align-items: flex-end; gap: 16px; padding: 22px 0 16px; }
  header div { flex: 1; }
  h1 { font-size: 40px; }
  p { color: var(--tx2); }
  input { width: 240px; min-height: 42px; padding: 0 16px; border-radius: 999px; border: 1px solid var(--line2); background: var(--card); color: var(--tx); font: inherit; }
  .grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0 32px; }
  section { display: flex; flex-direction: column; align-items: flex-start; gap: 6px; min-height: 160px; padding: 18px 0; border-top: 1px solid var(--line); }
  strong { font-size: 17px; }
  section p { font-size: 13px; color: var(--tx3); }
  button { margin-top: auto; min-height: 40px; padding: 0 20px; border-radius: 999px; border: 1px solid var(--line2); background: transparent; font-weight: 800; }
  em { margin-top: auto; font-style: normal; font-size: 12px; font-weight: 800; color: var(--am); }
</style>
