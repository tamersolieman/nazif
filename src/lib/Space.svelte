<script lang="ts">
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import EmptyTrash from './EmptyTrash.svelte'
  import SelectAll from './SelectAll.svelte'
  import Hero from './Hero.svelte'
  import Icon from './Icon.svelte'
  import Scanner from './Scanner.svelte'
  import { reveal } from './backend'
  import { fill, isolate, size } from './scan.svelte'
  import { t } from './prefs.svelte'
  import { space } from './lens.svelte'
  import { pack } from './pack'
  import { looksIn } from './looks'
  import type { Kind } from './art'

  let { onlog }: { onlog: () => void } = $props()
  let asking = $state(false)
  let selected = $state<number[]>([])
  const view = $derived(space.view)
  // Ticks belong to one listing only.
  $effect(() => { view; selected = [] })
  const items = $derived(view?.items ?? [])
  const chosen = $derived(items.filter((i) => selected.includes(i.id)))
  const tickable = $derived(items.filter((i) => i.note !== 'protected'))
  const chosenBytes = $derived(chosen.reduce((n, i) => n + i.bytes, 0))

  let width = $state(0)
  let height = $state(0)
  const hues: Kind[] = ['tools', 'privacy', 'apps', 'files', 'cleanup', 'performance', 'space', 'history', 'home']
  const bubbles = $derived.by(() => {
    const big = items.slice(0, 9).filter((i) => view && i.bytes > view.total / 200)
    const rest = (view?.total ?? 0) - big.reduce((n, i) => n + i.bytes, 0)
    const list = big.map((item) => ({ item: item as (typeof items)[number] | null, bytes: item.bytes }))
    if (view && rest > view.total / 100) list.push({ item: null, bytes: rest })
    // Room is left around the edge for the gentle bobbing.
    const circles = pack(list.map((l) => l.bytes), width - 24, height - 24)
    return list.map((l, i) => ({ ...l, ...circles[i] }))
  })
  let hover = $state<number | null>(null)
  const open = (id: number, rule: string) => { if (rule === 'folder') space.go('open', id) }
</script>

{#if !view}
  {#if space.busy}
    <Scanner kind="space" title={t('scan.doing')} steps={[t('space.map')]} paths={[looksIn.home]} />
  {:else}
    <Hero kind="space" title={t('space.title')} lead={space.failed ? t('scan.failed') : t('space.lead')}
      features={[{ icon: 'space', title: t('space.map'), text: t('space.map.detail') }, { icon: 'privacy', title: t('space.readonly'), text: t('space.readonly.detail') }]}
      action={{ label: t('scan.start'), onclick: () => space.go('scan') }} />
  {/if}
{:else}
  <div class="wrap">
    <aside class="side panel in">
      <header>
        <div><h1>{t('space.title')}</h1><p>{fill('space.used', { used: size(view.disk[1]), total: size(view.disk[0]) })}</p></div>
        <button class="pill" disabled={space.busy} onclick={() => space.go('scan')}>{t('scan.again')}</button>
      </header>
      <div class="meter" aria-hidden="true"><i style="width:{view.disk[0] ? (view.disk[1] / view.disk[0]) * 100 : 0}%"></i></div>
      <SelectAll count={tickable.length} picked={chosen.length} onchange={(on) => (selected = on ? tickable.map((i) => i.id) : [])} />
      <div class="scroll">
        {#each items as item (item.id)}
          <div class={['item', { lit: hover === item.id }]} role="presentation" onpointerenter={() => (hover = item.id)} onpointerleave={() => (hover = null)}>
            {#if item.note === 'protected'}
              <i aria-hidden="true">🔒</i>
            {:else}
              <Check on={selected.includes(item.id)} label={item.name} onchange={(on) => (selected = on ? [...selected, item.id] : selected.filter((i) => i !== item.id))} />
            {/if}
            <button class="name" disabled={item.rule !== 'folder' || space.busy} onclick={() => open(item.id, item.rule)}><bdi>{item.name}</bdi></button>
            {#if item.note === 'protected'}<span class="chip">{t('space.protected')}</span>{/if}
            <b dir="ltr">{size(item.bytes)}</b>
          </div>
        {:else}
          <p class="note">{t('space.empty')}</p>
        {/each}
      </div>
    </aside>
    <section class="main">
      <nav class="crumbs" dir="ltr">
        {#each view.crumbs as crumb, n}
          {#if n}<span>/</span>{/if}
          <button disabled={n === view.crumbs.length - 1 || space.busy} onclick={() => space.go('up', n)}><bdi>{crumb}</bdi></button>
        {/each}
        <b>{size(view.total)}</b>
        {#if space.moved}<button class="pill" onclick={onlog}>{t('done.log')}</button>{/if}
      </nav>
      {#if space.moved}
        <p class="moved" role="status">{fill('done.moved', { size: size(space.moved.bytes) })}{#if space.moved.skipped} · {t('done.skipped')}: {space.moved.skipped}{/if}</p>
        <div class="empty"><EmptyTrash /></div>
      {/if}
      {#if space.failed}<p class="moved" role="alert">{t('scan.failed')}</p>{/if}
      <div class="map" dir="ltr" aria-busy={space.busy} bind:clientWidth={width} bind:clientHeight={height}>
        {#key view.crumbs.join('/')}
          {#each bubbles as b, n (b.item?.id ?? -1)}
            <div class="seat" style="left:{b.x + 12 - b.r}px;top:{b.y + 12 - b.r}px;width:{b.r * 2}px;height:{b.r * 2}px;--i:{n}">
              <button class={['ball', `h${n % hues.length}`, { lit: b.item && hover === b.item.id, ticked: b.item && selected.includes(b.item.id) }]}
                disabled={b.item?.rule !== 'folder' || space.busy} onclick={() => b.item && open(b.item.id, b.item.rule)}
                onpointerenter={() => (hover = b.item?.id ?? null)} onpointerleave={() => (hover = null)}>
                {#if b.r > 58}<span class="art"><Icon kind={hues[n % hues.length]} /></span>{/if}
                {#if b.item?.note === 'protected'}<span aria-hidden="true">🔒</span>{/if}
                <strong><bdi>{b.item?.name ?? t('space.other')}</bdi></strong>
                {#if b.r > 36}<span>{size(b.bytes)}</span>{/if}
              </button>
            </div>
          {/each}
        {/key}
      </div>
      <footer class="panel">
        <div>
          <strong>{fill('review.selected', { total: size(chosenBytes) })}</strong>
          <span dir="ltr">{chosen.length === 1 ? chosen[0].path : ''}</span>
        </div>
        <button class="pill" disabled={chosen.length !== 1} onclick={() => reveal('lens', chosen[0].id)}>{t('space.reveal')}</button>
        <button class="pill solid" disabled={!chosen.length || space.busy} onclick={() => (asking = true)}>{t('confirm.move')}</button>
      </footer>
    </section>
  </div>
  {#if asking}
    <Confirm title={fill('confirm.title', { total: size(chosenBytes) })}
      lines={[...chosen.slice(0, 5).map((i) => isolate(i.path)), ...(chosen.length > 5 ? [fill('confirm.items', { n: chosen.length })] : []), fill('confirm.trash', { size: size(chosenBytes) }), ...(chosen.some((i) => i.label === 'synced') ? [t('confirm.synced')] : [])]}
      danger={false} action={t('confirm.move')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; space.remove([...selected]) }} />
  {/if}
{/if}

<style>
  .empty { display: flex; justify-content: center; flex: none; }
  .wrap { position: absolute; top: 6px; bottom: 24px; left: 40px; right: 40px; display: flex; gap: 16px; }
  .side { flex: none; width: 360px; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
  header { display: flex; align-items: center; gap: 10px; padding: 14px 20px 8px; }
  header div { flex: 1; min-width: 0; }
  header h1 { font-size: 24px; }
  header p { font-size: 13px; color: var(--tx2); }
  .meter { flex: none; height: 8px; margin: 0 20px 6px; border-radius: 9px; background: var(--hair); overflow: hidden; }
  .meter i { display: block; height: 100%; border-radius: 9px; background: var(--c4); }
  .item { min-height: 48px; }
  .item.lit { background: var(--glass2); }
  .item i { width: 24px; font-style: normal; font-size: 12px; text-align: center; }
  .name { flex: 1; min-width: 0; padding: 0; border: 0; background: none; text-align: start; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name:disabled { cursor: default; }
  .main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 6px; }
  .crumbs { flex: none; display: flex; align-items: center; gap: 8px; min-height: 40px; font-size: 14px; color: var(--tx2); }
  .crumbs > button:not(.pill) { padding: 0; border: 0; background: none; text-decoration: underline; }
  .crumbs button:disabled { color: var(--tx); font-weight: 900; text-decoration: none; cursor: default; }
  .crumbs b { margin-left: auto; color: var(--tx); }
  .moved { color: var(--tx2); }
  .map { position: relative; flex: 1; min-height: 0; }
  .map[aria-busy='true'] { opacity: .5; }
  .seat { position: absolute; animation: blow .7s cubic-bezier(.3, 1.5, .5, 1) backwards, bob 4.5s ease-in-out infinite alternate; animation-delay: calc(var(--i) * 60ms), calc(var(--i) * -700ms); }
  .seat:hover { z-index: 2; }
  .ball { width: 100%; height: 100%; padding: 4px; display: flex; flex-direction: column; align-items: center; justify-content: center; overflow: hidden; border-radius: 50%; border: 1px solid var(--edge); --hue: var(--c4); background: radial-gradient(circle at 34% 24%, rgba(255, 255, 255, .55), rgba(255, 255, 255, .08) 34%, transparent 60%), radial-gradient(circle at 50% 60%, color-mix(in srgb, var(--hue) 20%, transparent) 40%, var(--hue)); box-shadow: 0 16px 36px var(--shadow); transition: scale .25s cubic-bezier(.3, 1.8, .5, 1); }
  .ball:disabled { cursor: default; }
  .ball.lit { scale: 1.08; }
  .ball.ticked { border: 3px solid var(--tx); }
  .h1 { --hue: #a8567a; } .h2 { --hue: #5468a8; } .h3 { --hue: #2f8a8f; } .h4 { --hue: #3f9d6d; } .h5 { --hue: #d99a3e; } .h6 { --hue: #7562a3; } .h7 { --hue: #b97b28; } .h8 { --hue: #2e739e; }
  .h0 { --hue: #5a6873; }
  .art { width: 40%; height: 40%; }
  .ball strong { max-width: 90%; font-size: 14px; font-weight: 900; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ball span { font-size: 12px; }
  footer { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; padding: 10px 18px; }
  footer div { flex: 1; min-width: 180px; }
  footer strong { display: block; font-size: 22px; font-weight: 900; white-space: nowrap; }
  footer span { display: block; min-height: 18px; font-size: 12px; color: var(--tx3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  @keyframes blow { from { opacity: 0; transform: scale(.2); } }
  @keyframes bob { from { transform: translateY(-5px); } to { transform: translateY(6px); } }
</style>
