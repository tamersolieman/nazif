<script lang="ts">
  import type { Kind } from './art'
  import Icon from './Icon.svelte'
  import { count } from './count'

  let { icon, name, bytes, value, sub, i, span, rows = 1, review, label }: {
    icon: Kind; name: string; bytes?: number; value?: string | number; sub: string; i: number
    span: number; rows?: number; review?: () => void; label?: string
  } = $props()
</script>

<article class={['card', 'in', { narrow: span < 4 }]} style="--i:{i};grid-column:span {span};grid-row:span {rows}">
  <div class="art"><Icon kind={icon} /></div>
  <div class="name">{name}</div>
  <div class="row">
    <div>
      <div class="num">{#if bytes !== undefined}<bdi dir="ltr" {@attach count(bytes)}></bdi>{:else}<bdi dir="ltr">{value}</bdi>{/if}</div>
      <div class="sub">{sub}</div>
    </div>
    {#if review}<button class="pill" onclick={review}>{label}</button>{/if}
  </div>
</article>

<style>
  article { display: flex; flex-direction: column; justify-content: flex-end; padding: 20px 22px; min-height: 0; }
  .art { position: absolute; inset-inline-end: -14px; top: -14px; width: 132px; height: 132px; animation: float 5s ease-in-out infinite alternate; }
  .narrow .art { width: 84px; height: 84px; }
  .narrow .pill { padding: 0 12px; }
  .narrow .name { inset-inline-end: 72px; }
  .name { position: absolute; top: 18px; inset-inline-start: 22px; font-weight: 800; color: var(--tx2); }
  .num { font-size: clamp(28px, 3.1vw, 40px); font-weight: 900; line-height: 1.15; white-space: nowrap; }
  .sub { color: var(--tx2); font-size: 14px; }
  .row { position: relative; display: flex; align-items: flex-end; justify-content: space-between; gap: 10px; }
  /* A short window: smaller art, clear of the button below it. */
  @media (max-height: 760px) {
    .art { width: 84px; height: 84px; }
    .name { inset-inline-end: 72px; }
  }
</style>
