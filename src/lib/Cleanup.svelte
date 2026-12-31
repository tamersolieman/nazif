<script lang="ts">
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Footer from './Footer.svelte'
  import SelectAll from './SelectAll.svelte'
  import SkyScreen from './SkyScreen.svelte'
  import { cleanup, fill, junkAreas, size, total, type Area, type Item } from './scan.svelte'
  import { t, type Key } from './prefs.svelte'

  let { focus, onlog }: { focus: Area; onlog: () => void } = $props()
  let area = $state<Area>('junk')
  let open = $state<string[]>([])
  let asking = $state(false)
  $effect(() => { area = focus })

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
</script>

{#if cleanup.stage === 'idle'}
  <SkyScreen title={t('nav.cleanup')} lead={cleanup.failed ? t('scan.failed') : t('cleanup.lead')}>
    {#snippet actions()}<button class="btn" onclick={() => cleanup.scan()}>{t('scan.start')}</button>{/snippet}
    {#snippet aside()}
      {#each junkAreas as a}<div class="feature"><strong>{cat(a)}</strong><span>{t(`cat.${a}.detail` as Key)}</span></div>{/each}
    {/snippet}
  </SkyScreen>
{:else if cleanup.stage === 'scanning' || cleanup.stage === 'working'}
  <SkyScreen title={t('scan.title')} lead={cleanup.stage === 'working' ? t('working') : t('scan.lead')}>
    {#snippet aside()}
      {#each junkAreas as a, n}
        <div class="feature" role="status"><strong>{cat(a)}</strong>
          <span>{cleanup.stage === 'working' ? t('working') : t(n < cleanup.step ? 'scan.done' : n === cleanup.step ? 'scan.doing' : 'scan.waiting')}</span></div>
      {/each}
    {/snippet}
  </SkyScreen>
{:else if cleanup.stage === 'done'}
  <SkyScreen title={t('done.title')} lead={[cleanup.result.freed ? fill('done.freed', { size: size(cleanup.result.freed) }) : '', cleanup.result.moved ? fill('done.moved', { size: size(cleanup.result.moved) }) : ''].join(' ')}>
    {#snippet actions()}
      <button class="btn" onclick={() => cleanup.reset()}>{t('done.close')}</button>
      <button class="btn secondary" onclick={onlog}>{t('done.log')}</button>
    {/snippet}
    {#snippet aside()}
      {#each cleanup.result.rows as [key, bytes]}<div class="line"><strong>{t(key)}</strong><b dir="ltr">{size(bytes)}</b></div>{/each}
      {#if cleanup.result.skipped}<div class="line"><strong>{t('done.skipped')}</strong><b>{cleanup.result.skipped}</b></div>{/if}
    {/snippet}
  </SkyScreen>
{:else}
  <div class="page">
    <header>
      <h1 dir="ltr">{size(total(chosen))}</h1>
      <p>{fill('review.of', { total: size(total(cleanup.items)) })}</p>
      <button class="pill" onclick={() => cleanup.scan()}>{t('scan.again')}</button>
    </header>
    <div class="bar" aria-hidden="true">
      {#each junkAreas as a, n}<span class="c{n}" style="flex: {total(inArea(a).filter((i) => i.selected))}"></span>{/each}
      <span class="rest" style="flex: {total(cleanup.items) - total(chosen) || (cleanup.items.length ? 0 : 1)}"></span>
    </div>
    <div class="columns">
      <div class="cats">
        <SelectAll count={cleanup.items.length} picked={chosen.length} onchange={(on) => set(cleanup.items, on)} />
        {#each junkAreas as a}
          <div class={['cat', { current: area === a }]}>
            <Check on={all(inArea(a))} mixed={some(inArea(a))} label={cat(a)} onchange={(on) => set(inArea(a), on)} />
            <button class="name" aria-pressed={area === a} onclick={() => (area = a)}><span>{cat(a)}</span><b dir="ltr">{size(total(inArea(a)))}</b></button>
          </div>
        {/each}
      </div>
      <div class="list">
        {#each rules as { rule, items } (area + rule)}
          <div class="row">
            <Check on={all(items)} mixed={some(items)} label={t(`rule.${rule}` as Key)} onchange={(on) => set(items, on)} />
            <button class="name" aria-expanded={open.includes(area + rule)} onclick={() => (open = open.includes(area + rule) ? open.filter((k) => k !== area + rule) : [...open, area + rule])}>
              <span><strong>{t(`rule.${rule}` as Key)}</strong><small>{fill('review.items', { n: items.length })} · {t('review.show')}</small></span>
              {#if rule === 'installers' || rule === 'aiModels'}<em>{t('review.check')}</em>{/if}
              <b dir="ltr">{size(total(items))}</b>
            </button>
          </div>
          {#if open.includes(area + rule)}
            {#each items as item (item.id)}
              <div class="row sub">
                <Check on={item.selected} label={item.name} onchange={(on) => (item.selected = on)} />
                <code dir="ltr">{item.path}</code>
                <b dir="ltr">{size(item.bytes)}</b>
              </div>
            {/each}
          {/if}
        {:else}
          <p class="empty">{t('review.empty')}</p>
        {/each}
      </div>
    </div>
    <Footer summary={fill('review.selected', { total: size(total(chosen)) })} note={t('review.note')} action={t('clean')} disabled={!chosen.length} onclick={() => (asking = true)} />
  </div>
  {#if asking}
    <Confirm title={fill('confirm.title', { total: size(total(chosen)) })} lines={confirmLines} danger={permanent > 0}
      action={t(permanent ? 'confirm.go' : 'confirm.move')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; cleanup.remove() }} />
  {/if}
{/if}

<style>
  .feature { min-height: 66px; display: flex; flex-direction: column; justify-content: center; border-bottom: 1px solid var(--sky-line); }
  .line { min-height: 52px; display: flex; align-items: center; justify-content: space-between; gap: 12px; border-bottom: 1px solid var(--sky-line); }
  .feature:last-child, .line:last-child { border-bottom: 0; }
  .feature strong { font-size: 17px; }
  .feature span { font-size: 14px; color: var(--sky-sub); }
  .page { position: absolute; top: 58px; bottom: 0; left: 56px; right: 56px; display: flex; flex-direction: column; }
  header { display: flex; align-items: flex-end; gap: 16px; padding: 20px 0 14px; }
  h1 { font-size: 64px; line-height: 1; }
  header p { flex: 1; font-size: 16px; color: var(--tx2); }
  .pill { min-height: 42px; padding: 0 20px; border-radius: 999px; border: 1px solid var(--line2); background: transparent; font-weight: 800; }
  .bar { display: flex; gap: 4px; height: 10px; margin-bottom: 14px; }
  .bar span { border-radius: 999px; min-width: 0; }
  .c0 { background: var(--ac); } .c1 { background: var(--tx3); } .c2 { background: var(--tx); } .c3 { background: var(--amb); }
  .rest { background: var(--line); }
  .columns { flex: 1; min-height: 0; display: flex; gap: 48px; }
  .cats { width: 320px; flex: none; }
  .list { flex: 1; min-width: 0; overflow: auto; }
  .cat, .row { display: flex; align-items: center; gap: 12px; border-bottom: 1px solid var(--line); }
  .cat { min-height: 68px; }
  .row { min-height: 64px; }
  .sub { min-height: 40px; padding-inline-start: 34px; }
  .name { flex: 1; min-width: 0; display: flex; align-items: center; gap: 12px; border: 0; background: none; padding: 0; text-align: start; }
  .name span { flex: 1; min-width: 0; }
  .name b { font-size: 14px; font-weight: 500; color: var(--tx2); }
  .cat .name b { font-size: 21px; font-weight: 900; color: var(--tx); }
  .current .name span { font-weight: 800; }
  small { display: block; font-size: 12px; color: var(--tx3); }
  strong { display: block; font-weight: 500; }
  em { font-style: normal; font-size: 12px; font-weight: 800; color: var(--am); }
  code { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--tx2); user-select: text; -webkit-user-select: text; }
  .sub b { font-size: 13px; font-weight: 500; color: var(--tx2); }
  .empty { padding: 24px 0; color: var(--tx3); }
</style>
