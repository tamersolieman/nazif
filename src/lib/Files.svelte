<script lang="ts">
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Done from './Done.svelte'
  import Footer from './Footer.svelte'
  import Icon from './Icon.svelte'
  import Review from './Review.svelte'
  import Scanner from './Scanner.svelte'
  import { areaIcon } from './looks'
  import { windows } from './platform'
  import SelectAll from './SelectAll.svelte'
  import Thumb from './Thumb.svelte'
  import { downloads, dupes, fill, large, selectDuplicates, similar, size, total, type Item } from './scan.svelte'
  import { t, type Key } from './prefs.svelte'

  type Tab = 'downloads' | 'large' | 'dupes' | 'similar'
  let { tab = $bindable(), onlog }: { tab: Tab; onlog: () => void } = $props()
  let asking = $state(false)
  // The other three come to Windows in the next step.
  const tabs: Tab[] = windows ? ['downloads'] : ['downloads', 'large', 'dupes', 'similar']
  const sessions = { downloads, large, dupes, similar }
  const session = $derived(sessions[tab])
  const busy = $derived(session.stage === 'scanning' || session.stage === 'working')
  const chosen = $derived(session.chosen)
  $effect(() => { const s = sessions[tab]; if (s.stage === 'idle' && !s.failed) s.scan() })

  const kinds = {
    video: /\.(mov|mp4|m4v|mkv|avi|webm)$/i,
    archive: /\.(zip|rar|7z|tar|gz|tgz|bz2|xz)$/i,
    disk: /\.(dmg|iso|img|pkg|vmdk|qcow2)$/i,
  }
  let over = $state(true)
  let stale = $state(true)
  let kind = $state<keyof typeof kinds | null>(null)
  // A ticked file stays on screen whatever the filters say, so nothing hidden is ever removed.
  const shown = $derived(large.items.filter((i) => i.selected ||
    ((!over || i.bytes >= 500e6) && (!stale || i.days >= 182) && (!kind || kinds[kind].test(i.name)))))

  const grouped = $derived(tab === 'dupes' || tab === 'similar')
  const groups = $derived([...new Set(session.items.map((i) => i.group))].map((g) => session.items.filter((i) => i.group === g)))
  const lastKept = (item: Item, group: Item[]) => !item.selected && group.filter((i) => !i.selected).length === 1
  // The rows on screen. In Duplicates one copy of each set is not tickable.
  const rows = $derived(tab === 'large' ? shown : session.items)
  const tickable = $derived(grouped ? session.items.length - groups.length : rows.length)
  function selectAll(on: boolean) {
    if (grouped) selectDuplicates(groups, on)
    else for (const i of rows) i.selected = on
  }
  const folder = (path: string) => path.slice(0, path.lastIndexOf('/')) || '/'
  const heading = { downloads: 'downloads.title', large: 'large.title', dupes: 'dupes.title', similar: 'similar.title' } as const
  const lead = { downloads: 'downloads.lead', large: 'large.lead', dupes: 'dupes.lead', similar: 'similar.lead' } as const
</script>

<Review>
  {#snippet side()}
    {#each tabs as id}
      <button class="cat" aria-pressed={tab === id} onclick={() => (tab = id)}>
        <Icon kind={areaIcon[id]} /><b>{t(`tab.${id}` as Key)}</b>
        {#if sessions[id].stage === 'review'}<bdi dir="ltr">{size(total(sessions[id].items))}</bdi>{/if}
      </button>
    {/each}
  {/snippet}
  <header>
    <div><h1>{t(heading[tab])}</h1><p>{session.failed ? t('scan.failed') : t(lead[tab])}</p></div>
    {#if session.stage === 'done'}<button class="pill" onclick={onlog}>{t('done.log')}</button>{/if}
    <button class="pill" disabled={busy} onclick={() => session.scan()}>{t('scan.again')}</button>
  </header>
  {#if tab === 'large'}
    <div class="filters">
      <button aria-pressed={over} onclick={() => (over = !over)}>{t('large.over')}</button>
      <button aria-pressed={stale} onclick={() => (stale = !stale)}>{t('large.stale')}</button>
      {#each ['video', 'archive', 'disk'] as const as k}
        <button aria-pressed={kind === k} onclick={() => (kind = kind === k ? null : k)}>{t(`large.${k}`)}</button>
      {/each}
    </div>
  {/if}
  {#if session.stage === 'review'}
    <SelectAll count={tickable} picked={rows.filter((i) => i.selected).length} onchange={selectAll} />
  {/if}
  {#if busy}
    <div class="scroll busy"><Scanner small kind={areaIcon[tab]} title={t(session.stage === 'scanning' ? 'scan.doing' : 'working')} cleaning={session.stage === 'working'} /></div>
  {:else if session.stage === 'done'}
    <Done {session} />
  {:else}
  <div class="scroll">
    {#if tab === 'similar'}
      {#each groups as group (group[0].group)}
        <div class="group"><strong>{fill('similar.group', { n: group.length })}</strong></div>
        <div class="photos">
          {#each group as item (item.id)}
            <figure>
              <Thumb id={item.id} />
              <figcaption>
                <Check on={item.selected} label={item.path} onchange={(on) => { if (!on || !lastKept(item, group)) item.selected = on }} />
                <span dir="ltr" title={item.path}>{item.name}</span>
                {#if item.note === 'best'}<em class="chip ok">{t('similar.best')}</em>{/if}
                <b dir="ltr">{size(item.bytes)}</b>
              </figcaption>
            </figure>
          {/each}
        </div>
      {:else}
        <p class="note">{t('review.empty')}</p>
      {/each}
    {:else if tab === 'dupes'}
      {#each groups as group (group[0].group)}
        <div class="group"><strong><bdi>{group[0].name}</bdi></strong><span>{fill('dupes.group', { n: group.length, size: size(group[0].bytes) })}</span></div>
        {#each group as item (item.id)}
          <div class="item">
            <Check on={item.selected} label={item.path} onchange={(on) => { if (!on || !lastKept(item, group)) item.selected = on }} />
            <span class="grow"><strong dir="ltr">{item.path}</strong></span>
            {#if !item.selected}<span class="chip ok">{t('dupes.kept')}</span>{/if}
          </div>
        {/each}
      {:else}
        <p class="note">{t('review.empty')}</p>
      {/each}
    {:else}
      {#each tab === 'large' ? shown : downloads.items as item (item.id)}
        <div class="item">
          <Check on={item.selected} label={item.name} onchange={(on) => (item.selected = on)} />
          <span class="grow">
            <strong><bdi>{item.name}</bdi></strong>
            <small>{#if tab === 'large'}<bdi dir="ltr">{folder(item.path)}</bdi> · {/if}{fill('downloads.changed', { n: item.days })}</small>
          </span>
          <b dir="ltr">{size(item.bytes)}</b>
        </div>
      {:else}
        <p class="note">{t(tab === 'large' && large.items.length ? 'large.empty' : 'review.empty')}</p>
      {/each}
    {/if}
  </div>
  {/if}
  <Footer summary={fill('review.selected', { total: size(total(chosen)) })} note={tab === 'dupes' ? fill('dupes.note', { n: chosen.length }) : t(tab === 'similar' ? 'similar.note' : 'files.note')}
    action={t('confirm.move')} disabled={session.stage !== 'review' || !chosen.length} onclick={() => (asking = true)} />
</Review>
{#if asking}
  <Confirm title={fill('confirm.title', { total: size(total(chosen)) })} lines={[fill('confirm.items', { n: chosen.length }), fill('confirm.trash', { size: size(total(chosen)) })]}
    danger={false} action={t('confirm.move')} oncancel={() => (asking = false)} onconfirm={() => { asking = false; session.remove() }} />
{/if}

<style>
  .filters { display: flex; flex-wrap: wrap; gap: 8px; padding: 0 20px 10px; }
  .busy { position: relative; }
  .filters button { min-height: 34px; padding: 0 14px; border-radius: 999px; border: 1px solid var(--edge); background: var(--glass); font-size: 14px; font-weight: 700; }
  .filters button[aria-pressed='true'] { background: var(--btn); border-color: var(--btn); color: var(--btnTx); }
  .group { display: flex; align-items: center; gap: 12px; padding: 16px 20px 6px; border-bottom: 1px solid var(--edge); }
  .group strong { flex: 1; min-width: 0; font-weight: 800; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .group span { font-size: 13px; color: var(--tx2); }
  .photos { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 12px; padding: 12px 20px; }
  figure { margin: 0; border: 1px solid var(--edge); border-radius: 14px; background: var(--glass); overflow: hidden; }
  figcaption { display: flex; align-items: center; gap: 8px; padding: 8px 10px; font-size: 12px; }
  figcaption span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  figcaption b { font-weight: 500; color: var(--tx2); }
  figcaption em { font-style: normal; }
  .item strong[dir='ltr'] { font-size: 13px; text-align: left; }
</style>
