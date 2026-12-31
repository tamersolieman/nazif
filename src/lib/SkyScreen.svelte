<script lang="ts">
  import type { Snippet } from 'svelte'
  import Scenery from './Scenery.svelte'
  let { title, lead, actions, aside }: { title: string; lead: string; actions?: Snippet; aside?: Snippet } = $props()
</script>

<div class="sky" data-tauri-drag-region>
  <Scenery />
  <div class="text">
    <h1>{title}</h1>
    <p>{lead}</p>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
  {#if aside}<div class="aside">{@render aside()}</div>{/if}
</div>

<style>
  .sky { position: absolute; inset: 0; color: var(--sky-fg); overflow: hidden; }
  .text { position: absolute; inset-inline-start: 72px; top: 150px; width: 470px; display: flex; flex-direction: column; align-items: flex-start; gap: 14px; }
  h1 { font-size: 52px; white-space: pre-line; }
  p { font-size: 18px; color: var(--sky-sub); }
  .actions { display: flex; flex-wrap: wrap; gap: 12px; margin-top: 10px; }
  .aside { position: absolute; inset-inline-end: 72px; top: 140px; width: 440px; background: var(--panel); border: 1px solid var(--sky-line); border-radius: 24px; padding: 12px 24px; }
</style>
