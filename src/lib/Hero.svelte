<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Kind } from './art'
  import Icon from './Icon.svelte'
  import Orb from './Orb.svelte'

  type Feature = { icon: Kind; title: string; text: string }
  let { kind, title, lead, features = [], action, actions, aside }: {
    kind: Kind; title: string; lead: string; features?: Feature[]
    action?: { label: string; disabled?: boolean; onclick: () => void }; actions?: Snippet; aside?: Snippet
  } = $props()
</script>

<div class="stage" data-tauri-drag-region>
  <div class="hero">
    <h1 class="in">{title}</h1>
    <p class="lead in" style="--i:1">{lead}</p>
    {#each features as f, i}
      <div class="feat in" style="--i:{i + 2}"><Icon kind={f.icon} /><div><b>{f.title}</b><span>{f.text}</span></div></div>
    {/each}
    {#if actions}<div class="actions in" style="--i:{features.length + 2}">{@render actions()}</div>{/if}
  </div>
  {#if aside}
    <div class="aside panel in" style="--i:2">{@render aside()}</div>
  {:else}
    <div class="big in" style="--i:2">
      <div class="float"><Icon {kind} /></div>
      {#each [[5, 8, 46], [88, 2, 26], [91, 70, 58], [2, 76, 22], [48, -4, 16]] as [x, y, s], i}
        <i style="left:{x}%;top:{y}%;width:{s}px;height:{s}px;animation-delay:{-i}s"></i>
      {/each}
    </div>
  {/if}
  {#if action}<Orb label={action.label} disabled={action.disabled} onclick={action.onclick} />{/if}
</div>

<style>
  .stage { position: absolute; inset: 0; }
  .hero { position: absolute; inset-inline-start: 80px; top: 40px; width: 450px; display: flex; flex-direction: column; gap: 16px; }
  h1 { font-size: 46px; white-space: pre-line; }
  .feat { display: flex; align-items: center; gap: 14px; }
  .feat :global(.obj) { flex: none; width: 44px; height: 44px; }
  .feat b { display: block; font-size: 17px; }
  .feat span { display: block; font-size: 14px; color: var(--tx2); }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; margin-top: 6px; }
  .big { position: absolute; inset-inline-end: 9%; top: 30px; width: 370px; height: 370px; }
  .float { position: absolute; inset: 0; animation: float 5.5s ease-in-out infinite alternate; }
  .big i { position: absolute; border-radius: 50%; background: radial-gradient(circle at 32% 28%, rgba(255, 255, 255, .85), rgba(255, 255, 255, .14) 30%, rgba(255, 255, 255, .05) 62%, rgba(255, 255, 255, .32)); animation: float 4s ease-in-out infinite alternate; }
  .aside { position: absolute; inset-inline-end: 64px; top: 40px; width: 440px; padding: 14px 24px; }
</style>
