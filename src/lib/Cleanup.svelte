<script lang="ts">
  import Card from './Card.svelte'
  import Celebrate from './Celebrate.svelte'
  import EmptyTrash from './EmptyTrash.svelte'
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Footer from './Footer.svelte'
  import Hero from './Hero.svelte'
  import Icon from './Icon.svelte'
  import Orb from './Orb.svelte'
  import Review from './Review.svelte'
  import Scanner from './Scanner.svelte'
  import SelectAll from './SelectAll.svelte'
  import { areaIcon, looksIn } from './looks'
  import { cleanup, fill, junkAreas, size, total, type Area, type Item } from './scan.svelte'
  import { t, type Key } from './prefs.svelte'

  let { focus, onlog }: { focus: Area; onlog: () => void } = $props()
  let area = $state<Area>('junk')
  let detail = $state(false)
  let open = $state<string[]>([])
  let asking = $state(false)
  // Asking for one category goes straight to its list.
  $effect(() => { area = focus; detail = focus !== 'junk' })

  const inArea = (a: Area) => cleanup.items.filter((i) => i.area === a)
  const rules = $derived([...new Set(inArea(area).map((i) => i.rule))].map((rule) => ({ rule, items: inArea(area).filter((i) => i.rule === rule) })))
  const chosen = $derived(cleanup.chosen)
  const trashed = $derived(total(chosen.filter((i) => i.area !== 'trash')))
  const permanent = $derived(total(chosen.filter((i) => i.area === 'trash')))
  const set = (items: Item[], on: boolean) => { for (const i of items) i.selected = on }
  const all = (items: Item[]) => items.length > 0 && items.every((i) => i.selected)
  const some = (items: Item[]) => !all(items) && items.some((i) => i.selected)
  const cat = (a: Area) => t(`cat.${a}` as Key)
  const confirmLines = $derived([
    ...(trashed ? [fill('confirm.trash', { size: size(trashed) })] : []),
    ...(permanent ? [fill('confirm.permanent', { size: size(permanent) })] : []),
  ])
  const spans = junkAreas.length === 3 ? [[6, 2], [6, 1], [6, 1]] : [[6, 2], [6, 1], [3, 1], [3, 1]]
  const show = (a: Area) => { area = a; detail = true }
</script>

{#if cleanup.stage === 'idle'}
  <Hero kind="cleanup" title={t('nav.cleanup')} lead={cleanup.failed ? t('scan.failed') : t('cleanup.lead')}
    features={junkAreas.map((a) => ({ icon: areaIcon[a], title: cat(a), text: t(`cat.${a}.detail` as Key) }))}
    action={{ label: t('scan.start'), onclick: () => cleanup.scan() }} />
{:else if cleanup.stage === 'scanning'}
  <Scanner kind="cleanup" title={t('scan.title')} steps={junkAreas.map(cat)} step={cleanup.step} paths={junkAreas.map((a) => looksIn[a])} />
{:else if cleanup.stage === 'working'}
  <Scanner kind="cleanup" title={t('working')} cleaning={true} />
{:else if cleanup.stage === 'done'}
  <Celebrate title={t(cleanup.result.removed ? 'done.title' : 'done.none')} party={cleanup.result.removed > 0} lead={[cleanup.result.freed ? fill('done.freed', { size: size(cleanup.result.freed) }) : '', cleanup.result.moved ? fill('done.moved', { size: size(cleanup.result.moved) }) : ''].join(' ')}>
    {#if cleanup.result.rows.length || cleanup.result.skipped}
      <div class="panel result">
        {#each cleanup.result.rows as [key, bytes]}<div class="item"><strong class="grow">{t(key)}</strong><b dir="ltr">{size(bytes)}</b></div>{/each}
        {#if cleanup.result.skipped}<div class="item"><strong class="grow">{t('done.skipped')}</strong><b>{cleanup.result.skipped}</b></div>{/if}
      </div>
    {/if}
    <div class="buttons">
      <EmptyTrash />
      <button class="btn solid" onclick={() => cleanup.reset()}>{t('done.close')}</button>
      <button class="btn" onclick={onlog}>{t('done.log')}</button>
    </div>
  </Celebrate>
{:else if !detail}
  <div class="head in">
    <h1>{fill('review.found', { size: size(total(cleanup.items)) })}</h1>
    <div class="buttons">
      <button class="pill" onclick={() => (detail = true)}>{t('review.all')}</button>
      <button class="pill" onclick={() => cleanup.scan()}>{t('scan.again')}</button>
    </div>
  </div>
  <div class="bento">
    {#each junkAreas as a, n}
      <Card icon={areaIcon[a]} name={cat(a)} bytes={total(inArea(a))} sub={t(`cat.${a}.detail` as Key)} i={n + 1} span={spans[n][0]} rows={spans[n][1]} review={() => show(a)} label={t('smart.review')} />
    {/each}
  </div>
  <Orb label={t('clean')} disabled={!chosen.length} onclick={() => (asking = true)} />
{:else}
  <Review>
    {#snippet side()}
      <button class="pill back" onclick={() => (detail = false)}>{t('back')}</button>
      <SelectAll count={cleanup.items.length} picked={chosen.length} onchange={(on) => set(cleanup.items, on)} />
      {#each junkAreas as a}
        <div class={['cat', { current: area === a }]}>
          <Check on={all(inArea(a))} mixed={some(inArea(a))} label={cat(a)} onchange={(on) => set(inArea(a), on)} />
          <button class="pick" aria-pressed={area === a} onclick={() => (area = a)}><Icon kind={areaIcon[a]} /><b>{cat(a)}</b><bdi dir="ltr">{size(total(inArea(a)))}</bdi></button>
        </div>
      {/each}
    {/snippet}
    <header>
      <div><h1>{cat(area)}</h1><p>{fill('review.of', { total: size(total(cleanup.items)) })}</p></div>
      <button class="pill" onclick={() => cleanup.scan()}>{t('scan.again')}</button>
    </header>
    <div class="scroll">
      {#each rules as { rule, items } (area + rule)}
        <div class="item">
          <Check on={all(items)} mixed={some(items)} label={t(`rule.${rule}` as Key)} onchange={(on) => set(items, on)} />
          <button class="name grow" aria-expanded={open.includes(area + rule)} onclick={() => (open = open.includes(area + rule) ? open.filter((k) => k !== area + rule) : [...open, area + rule])}>
            <strong>{t(`rule.${rule}` as Key)}</strong><small>{fill('review.items', { n: items.length })} · {t('review.show')}</small>
          </button>
          {#if rule === 'installers' || rule === 'aiModels'}<span class="chip">{t('review.check')}</span>{/if}
          <b dir="ltr">{size(total(items))}</b>
        </div>
        {#if open.includes(area + rule)}
          {#each items as item (item.id)}
            <div class="item sub">
              <Check on={item.selected} label={item.name} onchange={(on) => (item.selected = on)} />
              <code class="grow" dir="ltr">{item.path}</code>
              <b dir="ltr">{size(item.bytes)}</b>
            </div>
          {/each}
        {/if}
      {:else}
        <p class="note">{t('review.empty')}</p>
      {/each}
    </div>
    <Footer summary={fill('review.selected', { total: size(total(chosen)) })} note={t('review.note')} action={t('clean')} disabled={!chosen.length} onclick={() => (asking = true)} />
  </Review>
{/if}
{#if asking && cleanup.stage === 'review'}
  <Confirm title={fill('confirm.title', { total: size(total(chosen)) })} lines={confirmLines} danger={permanent > 0}
    action={t(permanent ? 'confirm.go' : 'confirm.move')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; cleanup.remove() }} />
{/if}

<style>
  .buttons { display: flex; justify-content: center; gap: 10px; }
  .result { width: 440px; max-height: 190px; overflow: auto; margin: 0 auto 14px; text-align: start; }
  .result .item { min-height: 40px; }
  .back { align-self: flex-start; margin-bottom: 4px; }
  div.cat { padding-block: 4px; }
  .pick { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; padding: 0; border: 0; background: none; text-align: start; }
  .pick :global(.obj) { width: 34px; height: 34px; }
  .pick b { font-size: 14px; }
  .pick bdi { font-size: 13px; }
  .name { padding: 0; border: 0; background: none; text-align: start; }
  .name strong, .name small { display: block; }
  .sub { min-height: 40px; padding-inline-start: 54px; }
  code { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--tx2); user-select: text; -webkit-user-select: text; text-align: left; }
</style>
