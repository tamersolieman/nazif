<script lang="ts">
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import SelectAll from './SelectAll.svelte'
  import SkyScreen from './SkyScreen.svelte'
  import { reveal } from './backend'
  import { fill, isolate, size } from './scan.svelte'
  import { t } from './prefs.svelte'
  import { space } from './lens.svelte'
  import { treemap } from './treemap'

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

  const blocks = $derived.by(() => {
    const big = items.slice(0, 8).filter((i) => view && i.bytes > view.total / 200)
    const rest = (view?.total ?? 0) - big.reduce((n, i) => n + i.bytes, 0)
    const list = big.map((item) => ({ item: item as (typeof items)[number] | null, bytes: item.bytes }))
    if (view && rest > view.total / 100) list.push({ item: null, bytes: rest })
    list.sort((a, b) => b.bytes - a.bytes)
    const boxes = treemap(list.map((l) => l.bytes))
    return list.map((l, i) => ({ ...l, box: boxes[i] }))
  })
  const open = (id: number, rule: string) => { if (rule === 'folder') space.go('open', id) }
</script>

{#if !view}
  <SkyScreen title={t('space.title')} lead={space.failed ? t('scan.failed') : t('space.lead')}>
    {#snippet actions()}<button class="btn" disabled={space.busy} onclick={() => space.go('scan')}>{t(space.busy ? 'scan.doing' : 'scan.start')}</button>{/snippet}
    {#snippet aside()}
      <div class="feature"><strong>{t('space.map')}</strong><span>{t('space.map.detail')}</span></div>
      <div class="feature"><strong>{t('space.readonly')}</strong><span>{t('space.readonly.detail')}</span></div>
    {/snippet}
  </SkyScreen>
{:else}
  <div class="sheet">
    <header>
      <div><h1>{t('space.title')}</h1><p>{fill('space.used', { used: size(view.disk[1]), total: size(view.disk[0]) })}</p></div>
      {#if space.moved}<button class="pill" onclick={onlog}>{t('done.log')}</button>{/if}
      <button class="pill" disabled={space.busy} onclick={() => space.go('scan')}>{t('scan.again')}</button>
    </header>
    <nav class="crumbs" dir="ltr">
      {#each view.crumbs as crumb, n}
        {#if n}<span>/</span>{/if}
        <button disabled={n === view.crumbs.length - 1 || space.busy} onclick={() => space.go('up', n)}><bdi>{crumb}</bdi></button>
      {/each}
      <b>{size(view.total)}</b>
    </nav>
    {#if space.moved}
      <p class="moved" role="status">{fill('done.moved', { size: size(space.moved.bytes) })}{#if space.moved.skipped} · {t('done.skipped')}: {space.moved.skipped}{/if}</p>
    {/if}
    {#if space.failed}<p class="moved" role="alert">{t('scan.failed')}</p>{/if}
    <div class="columns" aria-busy={space.busy}>
      <div class="map">
        {#each blocks as { item, bytes, box }, n (item?.id ?? -1)}
          <button class="c{n % 4}" style="inset-inline-start: {box.x}%; top: {box.y}%; width: {box.w}%; height: {box.h}%"
            disabled={item?.rule !== 'folder' || space.busy} onclick={() => item && open(item.id, item.rule)}>
            <strong><bdi>{item?.name ?? t('space.other')}</bdi></strong><span dir="ltr">{size(bytes)}</span>
          </button>
        {/each}
      </div>
      <div class="side">
        <SelectAll count={tickable.length} picked={chosen.length} onchange={(on) => (selected = on ? tickable.map((i) => i.id) : [])} />
        <div class="scroll">
        {#each items as item (item.id)}
          <div class="item">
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
      </div>
    </div>
    <footer>
      <div>
        <strong>{fill('review.selected', { total: size(chosenBytes) })}</strong>
        <span dir="ltr">{chosen.length === 1 ? chosen[0].path : ''}</span>
      </div>
      <button class="pill" disabled={chosen.length !== 1} onclick={() => reveal('lens', chosen[0].id)}>{t('space.reveal')}</button>
      <button class="pill main" disabled={!chosen.length || space.busy} onclick={() => (asking = true)}>{t('confirm.move')}</button>
    </footer>
  </div>
  {#if asking}
    <Confirm title={fill('confirm.title', { total: size(chosenBytes) })}
      lines={[...chosen.slice(0, 5).map((i) => isolate(i.path)), ...(chosen.length > 5 ? [fill('confirm.items', { n: chosen.length })] : []), fill('confirm.trash', { size: size(chosenBytes) })]}
      danger={false} action={t('confirm.move')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; space.remove([...selected]) }} />
  {/if}
{/if}

<style>
  .crumbs { display: flex; align-items: center; gap: 8px; min-height: 36px; font-size: 14px; color: var(--tx3); }
  .crumbs button { padding: 0; border: 0; background: none; color: var(--ac); }
  .crumbs button:disabled { color: var(--tx); font-weight: 800; cursor: default; }
  .crumbs b { margin-left: auto; color: var(--tx2); }
  .moved { padding-bottom: 8px; color: var(--tx2); }
  .columns { flex: 1; min-height: 0; display: flex; gap: 24px; padding-bottom: 12px; }
  .columns[aria-busy='true'] { opacity: .5; }
  .map { position: relative; flex: 1; min-width: 0; }
  .map button { position: absolute; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 10px; overflow: hidden; border: 2px solid var(--bg); border-radius: 12px; text-align: start; }
  .map button:disabled { cursor: default; }
  .map strong { font-size: 14px; font-weight: 800; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .map span { font-size: 13px; }
  .c0 { background: var(--ac); color: var(--on); }
  .c1 { background: color-mix(in srgb, var(--ac) 45%, var(--bg)); color: var(--tx); }
  .c2 { background: color-mix(in srgb, var(--ac) 24%, var(--bg)); color: var(--tx); }
  .c3 { background: var(--line); color: var(--tx); }
  .side { flex: none; width: 330px; min-height: 0; display: flex; flex-direction: column; }
  .item { min-height: 48px; }
  .item i { width: 22px; font-style: normal; font-size: 12px; text-align: center; }
  .name { flex: 1; min-width: 0; padding: 0; border: 0; background: none; text-align: start; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .name:disabled { cursor: default; }
  footer { display: flex; align-items: center; gap: 12px; padding: 14px 0 24px; border-top: 1px solid var(--line); }
  footer div { flex: 1; min-width: 0; }
  footer strong { display: block; font-size: 24px; font-weight: 900; }
  footer span { display: block; min-height: 20px; font-size: 13px; color: var(--tx3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .main { background: var(--tx); border-color: var(--tx); color: var(--bg); }
</style>
