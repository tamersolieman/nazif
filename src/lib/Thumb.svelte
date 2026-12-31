<script lang="ts">
  import { onMount } from 'svelte'
  import { thumbnail } from './backend'
  let { id }: { id: number } = $props()
  let src = $state('')
  let box: HTMLDivElement
  // Pictures are made only for the cards scrolled into view.
  onMount(() => {
    const watcher = new IntersectionObserver(async (seen) => {
      if (!seen.some((s) => s.isIntersecting)) return
      watcher.disconnect()
      src = await thumbnail(id).catch(() => '')
    })
    watcher.observe(box)
    return () => watcher.disconnect()
  })
</script>

<div bind:this={box}>{#if src}<img {src} alt="" />{/if}</div>

<style>
  div { height: 130px; background: var(--hair); }
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
