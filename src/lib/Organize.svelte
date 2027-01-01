<script lang="ts">
  import { onMount, tick } from 'svelte'
  import Celebrate from './Celebrate.svelte'
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Icon from './Icon.svelte'
  import Orb from './Orb.svelte'
  import Scanner from './Scanner.svelte'
  import type { Kind } from './art'
  import { t, type Key } from './prefs.svelte'
  import { fill, isolate, size } from './scan.svelte'
  import { organize as o, type Which } from './organizer.svelte'
  import { windows } from './platform'
  import type { Item } from './sorting'

  let { onlog }: { onlog: () => void } = $props()
  let asking = $state(false)
  let renaming = $state(false)
  let input = $state<HTMLInputElement>()
  onMount(() => { if (o.stage === 'start') o.count() })

  // Names already taken depend on where each thing is going.
  const planned = $derived(JSON.stringify(o.stage === 'review' ? o.moves(o.movable).map((m) => [m.id, m.folder]) : []))
  $effect(() => { planned; if (o.stage === 'review') o.check(o.moves(o.movable)) })

  const standard: { id: Which; icon: Kind }[] = [{ id: 'downloads', icon: 'cleanup' }, { id: 'documents', icon: 'home' }, { id: 'desktop', icon: 'files' }]
  const styles = ['smart', 'type', 'month'] as const
  const slash = windows ? '\\' : '/'
  const folderLabel = $derived(o.folder === 'picked' ? (o.picked?.name ?? '') : t(`organize.${o.folder}`))
  const folderPath = $derived(o.folder === 'picked' ? (o.picked?.path ?? '') : `~${slash}${o.folder[0].toUpperCase()}${o.folder.slice(1)}`)

  const ICONS: Record<string, Kind> = { invoices: 'apps', shots: 'files', images: 'privacy', documents: 'home', installers: 'performance', media: 'history', archives: 'tools', folders: 'cleanup', other: 'tools' }
  const icon = (key: string): Kind => ICONS[key] ?? (key.startsWith('group:') ? 'space' : key.startsWith('month:') ? 'history' : 'organize')

  const clashing = $derived(o.movable.filter((i) => i.id in o.clashes))
  const current = $derived(o.selected === '_stay' || (o.selected === '_clash' && clashing.length) || o.keys.includes(o.selected) ? o.selected : (o.keys[0] ?? '_stay'))
  const real = $derived(!current.startsWith('_'))
  const inside = (key: string) => o.movable.filter((i) => o.keyOf(i) === key)
  const rows = $derived(current === '_stay' ? o.staying : current === '_clash' ? clashing : inside(current))
  const allOn = $derived(rows.length > 0 && rows.every((i) => !o.off.includes(i.id)))
  const tickAll = (on: boolean) => {
    const ids = rows.map((i) => i.id)
    o.off = on ? o.off.filter((id) => !ids.includes(id)) : [...new Set([...o.off, ...ids])]
  }
  const toggle = (list: number[], id: number, on: boolean) => (on ? [...list, id] : list.filter((x) => x !== id))

  const targets = $derived(o.keys.filter((k) => o.moving.some((i) => o.keyOf(i) === k)))
  const stayed = $derived(o.items.filter((i) => !o.moving.includes(i)))
  const ext = (i: Item) => (i.folder ? '▣' : i.name.includes('.') ? i.name.split('.').pop()!.slice(0, 4).toUpperCase() : '·')
  function why(i: Item) {
    if (i.stay) return t(`organize.stay.${i.stay}` as Key)
    if (i.id in o.clashes) return t(o.clashes[i.id] ? 'organize.clash.same' : 'organize.clash.diff')
    const dest = o.suggested.get(i.id)
    if (!dest) return ''
    return dest.why === 'word' ? fill('organize.why.word', { word: dest.word! }) : t(`organize.why.${dest.why}` as Key)
  }
  const named = (key: string) => isolate(o.name(key))

  async function startRename() {
    renaming = true
    await tick()
    input?.select()
  }
  function saveName() {
    if (input) o.rename(current, input.value)
    renaming = false
  }
  function addFolder() {
    o.newFolder((n) => fill('organize.newname', { n }).replace(/[\u2066\u2069]/g, ''))
    startRename()
  }
  const select = (key: string) => { renaming = false; o.selected = key }
</script>

{#snippet seg(label: string, options: { id: string; text: string }[], value: string, pick: (id: string) => void)}
  <div class="seg" role="group" aria-label={label}>
    {#each options as option}<button aria-pressed={value === option.id} onclick={() => pick(option.id)}>{option.text}</button>{/each}
  </div>
{/snippet}

{#snippet grouping()}
  {@render seg(t('organize.group'), styles.map((s) => ({ id: s, text: t(`organize.${s}` as Key) })), o.style, (id) => { renaming = false; o.setStyle(id as (typeof styles)[number]) })}
{/snippet}

{#snippet footer()}
  <span class="grow">{fill('organize.summary', { move: o.moving.length, stay: o.items.length - o.moving.length })}</span>
  <button class="btn solid" disabled={!o.moving.length} onclick={() => (asking = true)}>{t('organize.approve')}</button>
{/snippet}

{#if o.stage === 'start'}
  <div class="hero">
    <h1 class="in">{t('organize.title')}</h1>
    <p class="lead in" style="--i:1">{t('organize.lead')}</p>
    <div class="label in" style="--i:2">{t('organize.which')}</div>
    <div class="folders in" style="--i:2">
      {#each standard as f, n}
        <button class="fold" aria-pressed={o.folder === f.id} onclick={() => { o.folder = f.id; o.error = '' }}>
          <Icon kind={f.icon} /><span><b>{t(`organize.${f.id}` as Key)}</b>{#if o.counts[n] != null}<small>{fill('organize.items', { n: o.counts[n]! })}</small>{/if}</span>
        </button>
      {/each}
      {#if o.picked}
        <button class="fold" aria-pressed={o.folder === 'picked'} onclick={() => (o.folder = 'picked')}>
          <Icon kind="space" /><span><b><bdi>{o.picked.name}</bdi></b><small dir="ltr">{o.picked.path}</small></span>
        </button>
      {/if}
      <button class="fold" onclick={() => o.pick()}>
        <Icon kind="organize" /><span><b>{t('organize.other')}</b><small>{t('organize.drop')}</small></span>
      </button>
    </div>
    <div class="label in" style="--i:3">{t('organize.how')}</div>
    <div class="in" style="--i:3">{@render grouping()}</div>
    <div class="help in" style="--i:3">{t(`organize.${o.style}.help` as Key)}</div>
    {#if o.error}<p class="error" role="alert">{t(`organize.error.${o.error}` as Key) || t('organize.error.failed')}</p>{/if}
  </div>
  <div class="big in" style="--i:2"><div class="float"><Icon kind="organize" /></div></div>
  <Orb label={t('organize.suggest')} onclick={() => o.scan()} />
{:else if o.stage === 'scanning' || o.stage === 'working'}
  <Scanner kind="organize" title={t(o.stage === 'scanning' ? 'organize.reading' : 'organize.moving')} />
{:else if o.stage === 'done' && o.result}
  {const result = $derived(o.result!)}
  <Celebrate kind="organize" title={o.undone ? t('organize.undone') : !result.moved && result.failed.length ? t('organize.nothing') : fill('organize.tidy', { folder: folderLabel })}
    party={result.moved > 0 || !result.failed.length}
    lead={o.undone ? fill('organize.returned', { n: o.undone.restored }) : fill('organize.done', { n: result.moved, f: result.folders, left: result.stayed })}>
    {#if !o.undone && result.failed.length}<p class="error" role="alert">{fill('organize.failed', { names: result.failed.join(', ') })}</p>{/if}
    {#if o.undone?.skipped.length}<p class="error" role="alert">{fill('organize.skipped', { names: o.undone.skipped.join(', ') })}</p>{/if}
    {#if o.error}<p class="error" role="alert">{t('organize.error.failed')}</p>{/if}
    <div class="actions">
      <button class="btn solid" onclick={() => o.restart()}>{t('organize.finish')}</button>
      {#if !o.undone && result.moved}<button class="btn" onclick={() => o.undo()}>{t('organize.undo')}</button>{/if}
      <button class="btn" onclick={() => { o.restart(); onlog() }}>{t('organize.history')}</button>
    </div>
  </Celebrate>
{:else}
  <div class="head in">
    <button class="pill" onclick={() => o.restart()}>{t('organize.back')}</button>
    <h2>{fill('organize.for', { folder: folderLabel })}</h2>
    {@render grouping()}
    {@render seg(t('organize.view'), [{ id: 'list', text: t('organize.edit') }, { id: 'tree', text: t('organize.compare') }], o.view, (id) => (o.view = id as 'list' | 'tree'))}
  </div>
  {#if o.view === 'list'}
    <aside class="side panel in">
      <div class="scroll">
        {#each o.keys as key (key)}
          {const here = $derived(inside(key))}
          <button class={['cat', { off: here.length && here.every((i) => o.off.includes(i.id)) }]} aria-pressed={current === key} onclick={() => select(key)}>
            <Icon kind={icon(key)} /><b><bdi>{o.name(key)}</bdi></b><bdi dir="ltr">{here.filter((i) => !o.off.includes(i.id)).length}</bdi>
          </button>
        {/each}
        <button class="cat" onclick={addFolder}><Icon kind="organize" /><b>{t('organize.newfolder')}</b></button>
      </div>
      <div class="sep"></div>
      {#if clashing.length}
        <button class="cat" aria-pressed={current === '_clash'} onclick={() => select('_clash')}><Icon kind="performance" /><b>{t('organize.clashes')}</b><bdi dir="ltr">{clashing.length}</bdi></button>
      {/if}
      <button class="cat" aria-pressed={current === '_stay'} onclick={() => select('_stay')}><Icon kind="privacy" /><b>{t('organize.staying')}</b><bdi dir="ltr">{o.staying.length}</bdi></button>
      <div class="names"><span>{t('organize.names')}</span>
        {@render seg(t('organize.names'), [{ id: 'en', text: 'English' }, { id: 'ar', text: 'العربية' }], o.names, (id) => (o.lang = id as 'en' | 'ar'))}
      </div>
    </aside>
    <section class="list panel in" style="--i:1">
      <header>
        {#if real}<Check on={allOn} label={t('organize.all')} onchange={tickAll} />{/if}
        <div>
          {#if real && renaming}
            <input bind:this={input} value={o.name(current)} aria-label={t('organize.foldername')} onkeydown={(e) => { if (e.key === 'Enter') saveName(); if (e.key === 'Escape') renaming = false }} />
          {:else}
            <strong><bdi>{real ? o.name(current) : t(current === '_stay' ? 'organize.staying' : 'organize.clashes')}</bdi></strong>
          {/if}
          <small>{#if real}<bdi dir="ltr">{folderPath}{slash}{o.name(current)}{slash}</bdi>{:else}{t(current === '_stay' ? 'organize.never' : 'organize.replace')}{/if}</small>
        </div>
        {#if real}<button class="pill" onclick={() => (renaming ? saveName() : startRename())}>{t(renaming ? 'organize.save' : 'organize.rename')}</button>{/if}
      </header>
      <div class="scroll">
        {#each rows as item (item.id)}
          <div class="item">
            {#if !item.stay}<Check on={!o.off.includes(item.id)} label={item.name} onchange={(on) => (o.off = toggle(o.off, item.id, !on))} />{/if}
            <span class="ext" dir="ltr">{ext(item)}</span>
            <span class="grow">
              <strong><bdi>{item.name}</bdi></strong>
              <small>{why(item)} · <bdi dir="ltr">{size(item.bytes)}</bdi>{#if item.parent} · {fill('organize.from', { folder: item.parent })}{/if}</small>
            </span>
            {#if item.stay}
              <span class="chip">{t('organize.stays')}</span>
            {:else}
              {#if item.folder}<button class="link" onclick={() => o.openFolder(item.id)}>{t('organize.inside')}</button>{/if}
              {#if item.id in o.clashes}
                <select aria-label={t('organize.clash')} value={o.leave.includes(item.id) ? 'leave' : 'both'} onchange={(e) => (o.leave = toggle(o.leave.filter((x) => x !== item.id), item.id, e.currentTarget.value === 'leave'))}>
                  <option value="both">{t('organize.both')}</option><option value="leave">{t('organize.leave')}</option>
                </select>
              {/if}
              <select aria-label={t('organize.moveto')} value={o.keyOf(item)} onchange={(e) => { o.to = { ...o.to, [item.id]: e.currentTarget.value }; o.off = o.off.filter((x) => x !== item.id) }}>
                {#each o.keys as key (key)}<option value={key}>{o.name(key)}</option>{/each}
              </select>
            {/if}
          </div>
        {:else}
          <p class="note">{t(current === '_stay' ? 'organize.never' : 'organize.empty')}</p>
        {/each}
      </div>
      <footer>{@render footer()}</footer>
    </section>
  {:else}
    <div class="cols">
      <section class="panel in">
        <header><b>{t('organize.now')}</b><span>{fill('organize.pile', { n: o.items.length })}</span></header>
        <div class="scroll">{#each o.items as item (item.id)}<div class="item thin"><span class="ext" dir="ltr">{ext(item)}</span><span class="grow"><bdi>{item.name}</bdi></span></div>{/each}</div>
      </section>
      <section class="panel in" style="--i:1">
        <header><b>{t('organize.after')}</b><span>{fill('organize.folders', { n: targets.length })}</span></header>
        <div class="scroll">
          {#each targets as key (key)}
            {const here = $derived(o.moving.filter((i) => o.keyOf(i) === key))}
            <div class="item thin"><Icon kind={icon(key)} /><b class="grow"><bdi>{o.name(key)}</bdi></b><span>{here.length}</span></div>
            {#each here as item (item.id)}<div class="kid"><bdi>{item.name}</bdi>{#if item.id in o.clashes} → 2{/if}</div>{/each}
          {/each}
          <div class="item thin"><b class="grow">{t('organize.left')}</b><span>{stayed.length}</span></div>
          {#each stayed as item (item.id)}<div class="kid"><bdi>{item.name}</bdi></div>{/each}
        </div>
      </section>
    </div>
    <div class="bar panel">{@render footer()}</div>
  {/if}
{/if}

{#if asking}
  <Confirm title={fill('organize.confirm.title', { n: o.moving.length, f: targets.length })}
    lines={[...(o.synced ? [t('organize.confirm.synced')] : []), fill('organize.confirm.inside', { folder: folderLabel }), t('organize.confirm.safe'), t('organize.confirm.undo'), t('organize.confirm.apps'), ...(targets.length <= 4 ? [targets.map(named).join(' · ')] : [])]}
    action={t('organize.confirm.go')} danger={false} oncancel={() => (asking = false)} onconfirm={() => { asking = false; o.move() }} />
{/if}

<style>
  .hero { position: absolute; inset-inline-start: 80px; top: 16px; width: 520px; display: flex; flex-direction: column; gap: 12px; }
  .hero h1 { font-size: 40px; }
  .label { font-weight: 900; color: var(--tx2); font-size: 13px; }
  .help { font-size: 12px; color: var(--tx3); }
  .error { color: var(--red); font-weight: 800; overflow-wrap: anywhere; max-width: 640px; }
  .folders { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .fold { display: flex; align-items: center; gap: 12px; min-height: 64px; padding: 10px 14px; border-radius: 18px; background: var(--glass); border: 1px solid var(--edge); text-align: start; transition: transform .25s cubic-bezier(.3, 1.8, .5, 1); }
  .fold:hover { transform: translateY(-3px); }
  .fold[aria-pressed='true'] { background: var(--glass2); box-shadow: inset 0 0 0 2px var(--tx); }
  .fold :global(.obj) { width: 40px; height: 40px; flex: none; }
  .fold span { min-width: 0; }
  .fold b, .fold small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fold small { font-size: 12px; color: var(--tx2); }
  .seg { display: inline-flex; flex: none; gap: 4px; padding: 4px; border-radius: 99px; background: var(--glass); border: 1px solid var(--edge); align-self: flex-start; }
  .seg button { height: 30px; padding: 0 14px; border: 0; border-radius: 99px; background: none; font-weight: 800; font-size: 13px; white-space: nowrap; }
  .seg button[aria-pressed='true'] { background: var(--btn); color: var(--btnTx); }
  .big { position: absolute; inset-inline-end: 9%; top: 30px; width: 370px; height: 370px; }
  .float { position: absolute; inset: 0; animation: float 5.5s ease-in-out infinite alternate; }
  .actions { display: flex; justify-content: center; gap: 12px; margin-top: 8px; }

  .head { position: absolute; top: 4px; left: 40px; right: 40px; display: flex; flex-direction: row; align-items: center; gap: 14px; text-align: start; }
  .head h2 { flex: 1; min-width: 0; margin: 0; font-size: 21px; color: var(--tx); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .side { position: absolute; top: 58px; bottom: 18px; inset-inline-start: 40px; width: 280px; padding: 10px; display: flex; flex-direction: column; gap: 2px; }
  .side .cat { min-height: 38px; padding: 4px 10px; gap: 10px; }
  .side .cat :global(.obj) { width: 30px; height: 30px; }
  .side .cat b { font-size: 15px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cat.off { opacity: .45; }
  .sep { flex: none; height: 1px; margin: 2px 4px; background: var(--edge); }
  .names { display: flex; align-items: center; justify-content: space-between; gap: 6px; padding: 6px 4px 0; font-size: 12px; color: var(--tx3); }
  .names .seg button { padding: 0 10px; }
  .list { position: absolute; top: 58px; bottom: 18px; inset-inline-start: 336px; inset-inline-end: 40px; display: flex; flex-direction: column; overflow: hidden; }
  .list header { border-bottom: 1px solid var(--hair); }
  header strong { display: block; font-size: 17px; }
  header small { display: block; font-size: 12px; color: var(--tx3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  input { font-weight: 900; font-size: 17px; background: var(--glass2); border: 1px solid var(--edge); border-radius: 10px; padding: 2px 10px; width: 240px; max-width: 100%; user-select: text; -webkit-user-select: text; }
  footer, .bar { flex: none; display: flex; align-items: center; gap: 14px; padding: 10px 20px; border-top: 1px solid var(--hair); }
  footer .grow, .bar .grow { flex: 1; color: var(--tx2); font-weight: 700; }
  .ext { flex: none; width: 46px; height: 30px; border-radius: 9px; background: var(--glass2); display: flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 900; }
  .link { flex: none; padding: 0; border: 0; background: none; font-weight: 800; font-size: 13px; text-decoration: underline; text-underline-offset: 3px; color: var(--tx2); }
  select { flex: none; font: inherit; font-size: 13px; font-weight: 800; color: var(--tx); background: var(--glass2); border: 1px solid var(--edge); border-radius: 10px; height: 32px; padding: 0 8px; max-width: 170px; }
  select option { color: #14181b; background: #fff; }
  .cols { position: absolute; left: 40px; right: 40px; top: 58px; bottom: 92px; display: grid; grid-template-columns: 1fr 1.15fr; gap: 16px; }
  .cols section { display: flex; flex-direction: column; overflow: hidden; min-height: 0; }
  .cols header { flex: none; display: flex; justify-content: space-between; padding: 10px 18px; border-bottom: 1px solid var(--hair); }
  .cols header span { font-size: 12px; color: var(--tx3); }
  .thin { min-height: 38px; padding-block: 4px; font-size: 14px; }
  .thin :global(.obj) { width: 28px; height: 28px; flex: none; }
  .kid { padding: 2px 18px; padding-inline-start: 56px; font-size: 13px; color: var(--tx2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar { position: absolute; left: 40px; right: 40px; bottom: 18px; height: 62px; border-top: 1px solid var(--edge); }
</style>
