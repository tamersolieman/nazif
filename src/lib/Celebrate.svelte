<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import Icon from './Icon.svelte'
  import type { Kind } from './art'
  import { burst } from './fx'
  let { title, lead, kind = 'home', party = true, children }: { title: string; lead: string; kind?: Kind; party?: boolean; children?: Snippet } = $props()
  let art: HTMLDivElement
  onMount(() => {
    if (!party) return
    const timer = setTimeout(() => { const r = art.getBoundingClientRect(); burst(r.left + r.width / 2, r.top + r.height / 2) }, 250)
    return () => clearTimeout(timer)
  })
</script>

<div class="center">
  <div class="art in" bind:this={art}><Icon {kind} /></div>
  <h1 class="in" style="--i:2">{title}</h1>
  <p class="lead in" style="--i:3" role="status">{lead}</p>
  <div class="in" style="--i:4">{@render children?.()}</div>
</div>

<style>
  .center { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; overflow: auto; }
  .art { flex: none; width: 240px; height: 240px; }
  h1 { font-size: 46px; }
  .lead { max-width: 640px; }
</style>
