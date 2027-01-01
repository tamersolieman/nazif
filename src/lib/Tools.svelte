<script module lang="ts">
  export type Tool = 'ai' | 'leftovers' | 'duplicates' | 'permissions' | 'snapshots' | 'screen' | 'updates' | 'menubar'
</script>

<script lang="ts">
  import Icon from './Icon.svelte'
  import type { Kind } from './art'
  import { windows } from './platform'
  import { t, type Key } from './prefs.svelte'
  let { onopen }: { onopen: (tool: Tool) => void } = $props()
  let query = $state('')
  // Time Machine is the Mac's, and the icon by the clock is not built for Windows yet.
  const tools: Tool[] = (['ai', 'leftovers', 'duplicates', 'permissions', 'snapshots', 'screen', 'updates', 'menubar'] as const).filter((id) => !windows || (id !== 'snapshots' && id !== 'menubar'))
  const icons: Record<Tool, Kind> = { ai: 'cleanup', leftovers: 'apps', duplicates: 'files', permissions: 'privacy', snapshots: 'history', screen: 'home', updates: 'performance', menubar: 'tools' }
  const shown = $derived(tools.filter((id) => (t(`tool.${id}` as Key) + t(`tool.${id}.detail` as Key)).toLowerCase().includes(query.trim().toLowerCase())))
</script>

<div class="head in">
  <h1>{t('tools.lead')}</h1>
  <input type="search" bind:value={query} aria-label={t('tools.search')} placeholder={t('tools.search')} />
</div>
<div class="grid">
  {#each shown as id, i (id)}
    <button class="card in" style="--i:{i}" onclick={() => onopen(id)}>
      <span class="art"><Icon kind={icons[id]} /></span>
      <strong>{t(`tool.${id}` as Key)}</strong>
      <span class="sub">{t(`tool.${id}.detail` as Key)}</span>
    </button>
  {/each}
</div>

<style>
  input { width: 260px; height: 36px; padding: 0 16px; border-radius: 99px; border: 1px solid var(--edge); background: var(--glass); }
  input::placeholder { color: var(--tx3); }
  .grid { position: absolute; left: 56px; right: 56px; top: 104px; bottom: 34px; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-auto-rows: minmax(0, 1fr); gap: 16px; }
  .card { display: flex; flex-direction: column; justify-content: flex-end; align-items: flex-start; gap: 2px; padding: 18px 20px; text-align: start; }
  .art { position: absolute; inset-inline-end: -10px; top: -10px; width: 116px; height: 116px; animation: float 5s ease-in-out infinite alternate; }
  strong { font-size: 19px; font-weight: 900; }
  .sub { font-size: 13px; color: var(--tx2); }
</style>
