<script lang="ts">
  import { onMount } from 'svelte'
  import type { Kind } from './art'
  import Icon from './Icon.svelte'
  import { pull } from './fx'

  let { kind, title, steps = [], step = 0, paths = [], cleaning = false, small = false }: {
    kind: Kind; title: string; steps?: string[]; step?: number; paths?: string[][]; cleaning?: boolean; small?: boolean
  } = $props()
  let tick = $state(0)
  let creep = $state(0)
  let ring: HTMLDivElement
  $effect(() => { step; creep = 0 })
  // Real steps set the number; in between it eases toward the next one without reaching it.
  const percent = $derived(steps.length ? Math.round(((step + creep) / steps.length) * 100) : 0)
  const here = $derived(paths[step] ?? [])

  onMount(() => {
    const timer = setInterval(() => {
      if (document.hidden) return
      tick++
      creep += (0.92 - creep) * 0.04
    }, 220)
    const sparks = cleaning ? setInterval(() => { const r = ring.getBoundingClientRect(); pull(r.left + r.width / 2, r.top + r.height / 2) }, 90) : null
    return () => { clearInterval(timer); if (sparks) clearInterval(sparks) }
  })
</script>

<div class={['center', { small }]} role="status">
  <div class="scanner in" bind:this={ring}>
    <svg class="arc" viewBox="0 0 340 340" aria-hidden="true"><path d="M22 150C12 262 88 328 176 326c96-2 156-86 146-198" /><circle cx="170" cy="14" r="9" /></svg>
    <svg class="arc outer" viewBox="0 0 340 340" aria-hidden="true"><path d="M22 150C12 262 88 328 176 326c96-2 156-86 146-198" /><circle cx="170" cy="14" r="9" /></svg>
    <div class="breathe"><Icon {kind} /></div>
  </div>
  {#if steps.length && !cleaning}<div class="pct" dir="ltr">{percent}%</div>{/if}
  <h2>{title}</h2>
  {#if here.length && !cleaning}<div class="ticker" dir="ltr">{here[Math.floor(tick / 2) % here.length]}</div>{/if}
  {#if steps.length && !cleaning}
    <div class="steps">{#each steps as s, i}<span class={{ now: i === step, done: i < step }}>{i < step ? '✓ ' : ''}{s}</span>{/each}</div>
  {/if}
</div>

<style>
  .center { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; gap: 12px; text-align: center; padding-top: 8px; }
  .scanner { position: relative; width: 300px; height: 300px; margin-bottom: 8px; }
  .breathe { position: absolute; inset: 40px; animation: breathe 1.8s ease-in-out infinite; }
  .arc { position: absolute; inset: 0; width: 100%; height: 100%; animation: spin 1.5s linear infinite; }
  .arc.outer { inset: -18px; width: calc(100% + 36px); height: calc(100% + 36px); animation-duration: 2.6s; animation-direction: reverse; opacity: .45; }
  .arc path { fill: none; stroke: var(--tx); stroke-width: 9; stroke-linecap: round; }
  .arc circle { fill: #f0b45a; }
  .pct { font-size: 40px; font-weight: 900; }
  h2 { margin: 0; font-size: 26px; font-weight: 900; color: var(--tx); white-space: pre-line; }
  .ticker { min-height: 20px; font: 13px ui-monospace, monospace; color: var(--tx3); }
  .steps { display: flex; flex-wrap: wrap; justify-content: center; gap: 10px; margin-top: 6px; }
  .steps span { padding: 6px 16px; border-radius: 99px; background: var(--glass); border: 1px solid var(--edge); font-weight: 700; color: var(--tx3); transition: transform .4s; }
  .steps .now { color: var(--tx); background: var(--glass2); transform: scale(1.07); }
  .steps .done { color: var(--tx); }
  .small { justify-content: center; padding: 0; }
  .small .scanner { width: 150px; height: 150px; }
  .small .breathe { inset: 22px; }
  .small h2 { font-size: 18px; }
  @keyframes breathe { 50% { transform: scale(1.07); } }
</style>
