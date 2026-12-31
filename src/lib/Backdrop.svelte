<script lang="ts">
  import type { Kind } from './art'
  import { prefs } from './prefs.svelte'
  import { SKY } from './sky'

  let { section }: { section: Kind } = $props()
  let layers = $state<[string, string]>(['', ''])
  let front = $state(0)
  let shown = ''
  // Two layers cross-fade, so only opacity changes while the colours move.
  $effect(() => {
    const colours = SKY[prefs.theme][section]
    const style = colours.map((v, i) => `--c${i}:${v}`).join(';')
    if (style === shown) return
    shown = style
    colours.forEach((v, i) => document.documentElement.style.setProperty(`--c${i}`, v))
    const next = front ? 0 : 1
    layers[next] = style
    front = next
  })
  const stars = Array.from({ length: 34 }, (_, i) => `left:${(i * 197) % 98}%;top:${(i * 89) % 64 + 2}%;animation-delay:${-(i % 7) * 0.5}s`)
</script>

<div class="back" aria-hidden="true">
  {#each layers as style, i}<div class={['layer', { on: front === i }]} {style}></div>{/each}
  <i class="blob" style="left:6%;top:14%"></i><i class="blob" style="left:64%;top:54%;animation-delay:-6s"></i><i class="blob" style="left:34%;top:-12%;animation-delay:-12s"></i>
  {#if prefs.theme === 'dark'}
    {#each stars as style}<i class="star" {style}></i>{/each}
  {:else}
    <i class="cloud" style="top:19%;animation-delay:-20s"></i><i class="cloud small" style="top:43%;animation-delay:-55s;animation-duration:70s"></i>
  {/if}
  <svg class="hills" viewBox="0 0 1280 170" preserveAspectRatio="none"><path d="M0 100C200 40 380 70 560 110s420-60 720-20v80H0Z" /></svg>
  <svg class="hills second" viewBox="0 0 1280 170" preserveAspectRatio="none"><path d="M0 140c220-60 420-10 640 0s420-70 640-30v60H0Z" /></svg>
</div>

<style>
  .back, .layer { position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
  .layer { opacity: 0; transition: opacity .9s ease; background: radial-gradient(900px 620px at 78% 8%, var(--c2), transparent 68%), radial-gradient(760px 520px at 8% 100%, var(--c3), transparent 70%), linear-gradient(160deg, var(--c1), var(--c0)); }
  .layer.on { opacity: 1; }
  .blob { position: absolute; width: 340px; height: 340px; border-radius: 50%; background: radial-gradient(circle, rgba(255, 255, 255, .15), transparent 65%); animation: wander 11s ease-in-out infinite alternate; }
  .star { position: absolute; width: 3px; height: 3px; border-radius: 50%; background: #fff; animation: twinkle 2.6s ease-in-out infinite alternate; }
  .cloud { position: absolute; left: 0; width: 190px; height: 52px; border-radius: 60px; background: rgba(255, 255, 255, .55); animation: cross 48s linear infinite; }
  .cloud::before, .cloud::after { content: ''; position: absolute; border-radius: 50%; background: inherit; }
  .cloud::before { width: 88px; height: 88px; left: 34px; top: -40px; }
  .cloud::after { width: 62px; height: 62px; left: 100px; top: -24px; }
  .cloud.small { scale: .7; }
  .hills { position: absolute; left: -40px; bottom: 0; width: calc(100% + 80px); height: 170px; fill: rgba(255, 255, 255, .07); animation: sea 9s ease-in-out infinite alternate; }
  .hills.second { fill: rgba(255, 255, 255, .09); animation-duration: 7s; animation-direction: alternate-reverse; }
  @keyframes wander { to { transform: translate(120px, -80px) scale(1.25); } }
  @keyframes twinkle { from { opacity: .15; } to { opacity: .85; } }
  @keyframes cross { from { transform: translateX(-260px); } to { transform: translateX(110vw); } }
  @keyframes sea { from { transform: translateX(-32px); } to { transform: translateX(32px); } }
</style>
