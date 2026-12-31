<script lang="ts">
  import type { Snippet } from 'svelte'
  let { side, children }: { side: Snippet; children: Snippet } = $props()
</script>

<div class="review">
  <aside class="side panel in">{@render side()}</aside>
  <section class="list panel in" style="--i:1">{@render children()}</section>
</div>

<style>
  .review { position: absolute; top: 6px; bottom: 24px; left: 40px; right: 40px; display: flex; gap: 16px; }
  .side { flex: none; width: 280px; min-height: 0; overflow: auto; padding: 12px; display: flex; flex-direction: column; gap: 4px; }
  .list { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
</style>
