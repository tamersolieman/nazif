<script lang="ts">
  import { onMount } from 'svelte'
  import Icon from './Icon.svelte'
  import EmptyTrash from './EmptyTrash.svelte'
  import type { Kind } from './art'
  import { exportLog, organizeHistory, organizeUndo, removalLog, restoreItem, type LogEntry, type MoveRow } from './backend'
  import { burst } from './fx'
  import { prefs, t } from './prefs.svelte'
  import { fill, size } from './scan.svelte'
  import { count } from './count'

  type Group = 'trash' | 'removed' | 'restored' | 'failed' | 'moved'
  // A move made by Organize sits in the same list; it never counts as space cleared.
  type Entry = LogEntry & { move?: MoveRow }
  const groups: Group[] = ['trash', 'removed', 'restored', 'moved', 'failed']
  const label: Record<Group, 'log.trash' | 'log.permanent' | 'log.restored' | 'log.failed' | 'history.moved'> = { trash: 'log.trash', removed: 'log.permanent', restored: 'log.restored', failed: 'log.failed', moved: 'history.moved' }
  const colour: Record<Group, string> = { trash: '#5fb8ff', removed: '#c9a6ff', restored: '#62d99a', failed: '#ff7b72', moved: '#c9a58c' }

  let log = $state<Entry[] | null>(null)
  let skipped = $state('')
  let unsaved = $state(false)
  async function save() {
    unsaved = false
    await exportLog().catch(() => (unsaved = true))
  }
  let filter = $state<Group | 'all'>('all')
  let query = $state('')
  let failed = $state(false)
  let toast = $state(false)
  async function load() {
    const [removals, moves] = await Promise.all([removalLog().catch(() => []), organizeHistory().catch(() => [])])
    const rows = moves.map((move): Entry => ({ time: move.time, path: move.folder.path, bytes: move.bytes, mode: 'trash', outcome: 'removed', files: move.files, move }))
    log = [...removals, ...rows].sort((a, b) => b.time - a.time)
  }
  onMount(load)

  // "started" without an ending means the removal was interrupted.
  const kind = (e: Entry): Group => (e.move ? 'moved' : e.outcome === 'emptied' ? 'removed' : e.outcome === 'removed' ? (e.mode === 'trash' ? 'trash' : 'removed') : e.outcome === 'restored' ? 'restored' : 'failed')
  const outcome = (e: Entry) => t(e.move?.undone ? 'history.undone' : e.outcome === 'emptied' ? 'history.emptied' : e.outcome === 'started' ? 'log.started' : label[kind(e)])
  const cleared = (e: Entry) => !e.move && !e.repeat && (e.outcome === 'removed' || e.outcome === 'emptied')
  const name = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path
  // Windows renames what it recycles, so the log also keeps the name an item had.
  const where = (e: Entry) => e.from ?? e.path
  const icon = (path: string): Kind => {
    const p = path.replace(/\\/g, '/').toLowerCase()
    return p.endsWith('.app') || p.includes('/application support/') || p.includes('/containers/') ? 'apps'
      : p.includes('/.trash') || p.includes('/$recycle.bin') ? 'files'
      : p.includes('cache') || p.includes('/logs') || p.includes('/developer/') || p.includes('/temp/') || p.includes('/crashdumps/') ? 'cleanup'
      : p.includes('/safari') || p.includes('/cookies') || p.includes('/chrome') ? 'privacy'
      : p.includes('launchagents') ? 'performance' : 'files'
  }

  const shown = $derived((log ?? []).filter((e) => (filter === 'all' || kind(e) === filter) && [where(e), ...e.files].some((p) => p.toLowerCase().includes(query.trim().toLowerCase()))))

  const midnight = (time: number) => new Date(time).setHours(0, 0, 0, 0)
  const ago = (time: number) => Math.round((midnight(Date.now()) - midnight(time)) / 864e5)
  const locale = $derived(prefs.lang === 'ar' ? 'ar-u-nu-latn' : 'en')
  const day = (time: number) => (ago(time) === 0 ? t('history.today') : ago(time) === 1 ? t('history.yesterday') : new Date(time).toLocaleDateString(locale, { weekday: 'long', day: 'numeric', month: 'short' }))
  const clock = (time: number) => new Date(time).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

  const days = $derived.by(() => {
    const list: { title: string; bytes: number; entries: Entry[] }[] = []
    for (const e of shown) {
      const title = day(e.time)
      if (list.at(-1)?.title !== title) list.push({ title, bytes: 0, entries: [] })
      const last = list.at(-1)!
      last.entries.push(e)
      if (cleared(e)) last.bytes += e.bytes
    }
    return list
  })
  const week = $derived([6, 5, 4, 3, 2, 1, 0].map((d) => ({
    letter: new Date(Date.now() - d * 864e5).toLocaleDateString(locale, { weekday: 'narrow' }),
    bytes: (log ?? []).filter((e) => cleared(e) && ago(e.time) === d).reduce((n, e) => n + e.bytes, 0),
  })))
  const most = $derived(Math.max(...week.map((w) => w.bytes), 1))

  async function restore(entry: LogEntry, event: MouseEvent) {
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
    failed = false
    try {
      await restoreItem(entry.time, entry.path)
      burst(r.left + r.width / 2, r.top + r.height / 2, 40)
      toast = true
      setTimeout(() => (toast = false), 2200)
    } catch { failed = true }
    await load()
  }

  async function undo(time: number, event: MouseEvent) {
    const r = (event.currentTarget as HTMLElement).getBoundingClientRect()
    failed = false
    skipped = ''
    try {
      const done = await organizeUndo(time)
      if (done.restored) burst(r.left + r.width / 2, r.top + r.height / 2, 40)
      skipped = done.skipped.join(', ')
      if (done.restored) { toast = true; setTimeout(() => (toast = false), 2200) }
    } catch { failed = true }
    await load()
  }
</script>

<section class="stats panel in">
  <div class="art"><Icon kind="history" /></div>
  <div><div class="num"><bdi dir="ltr" {@attach count(week.reduce((n, w) => n + w.bytes, 0))}></bdi></div><div class="dim">{t('history.week')}</div></div>
  <div class="bars" dir="ltr">
    {#each week as w, i}<div><i style="--i:{i};height:{Math.max(3, (w.bytes / most) * 100)}px"></i>{w.letter}</div>{/each}
  </div>
  <p class="hint">{t('history.note')}</p>
  <EmptyTrash onemptied={load} />
  <button class="pill" disabled={!log?.length} onclick={save}>{t('history.export')}</button>
</section>

<section class="history">
  <div class="tools in">
    {#each ['all', ...groups] as const as f}
      <button class="chipf" aria-pressed={filter === f} onclick={() => (filter = f)}>{f === 'all' ? t('history.all') : t(label[f])}</button>
    {/each}
    <input type="search" bind:value={query} placeholder={t('history.search')} aria-label={t('history.search')} />
  </div>
  {#if unsaved}<p role="alert">{t('history.export.failed')}</p>{/if}
  {#if failed}<p role="alert">{t('log.restore.failed')}</p>{/if}
  {#if skipped}<p role="alert">{fill('organize.skipped', { names: skipped })}</p>{/if}
  <div class="scroll">
    {#each days as d (d.title)}
      <div class="day"><span>{d.title}</span><bdi dir="ltr">{size(d.bytes)}</bdi></div>
      {#each d.entries as entry, n}
        <details class="entry in" style="--i:{Math.min(n, 8)}">
          <summary>
            <Icon kind={entry.move ? 'organize' : icon(where(entry))} />
            <span class="grow"><b><bdi>{entry.move ? fill('history.organized', { folder: entry.move.folder.name }) : name(where(entry))}</bdi></b><small dir="ltr">{where(entry)}</small></span>
            <small class="time" dir="ltr">{clock(entry.time)}</small>
            <span class="tag" style="--dot:{colour[kind(entry)]}">{outcome(entry)}</span>
            <bdi class="amt" dir="ltr">{size(entry.bytes)}</bdi>
            <span class="act">
              {#if entry.move?.can_undo}<button class="pill" onclick={(e) => { e.preventDefault(); undo(entry.time, e) }}>{t('history.undo')}</button>
              {:else if entry.outcome === 'removed' && entry.trashed}<button class="pill" onclick={(e) => { e.preventDefault(); restore(entry, e) }}>{t('log.restore')}</button>{/if}
            </span>
          </summary>
          <div class="files" dir="ltr">
            <span>{fill('log.files', { n: entry.move?.moved ?? entry.count ?? entry.files.length })}</span>
            {#each entry.files as file}<code>{file}</code>{/each}
          </div>
        </details>
      {/each}
    {:else}
      {#if log}
        <div class="empty"><div class="art"><Icon kind="history" /></div><p class="lead">{t(log.length ? 'history.none' : 'settings.log.empty')}</p></div>
      {/if}
    {/each}
  </div>
</section>
{#if toast}<div class="toast" role="status">{t('history.back')}</div>{/if}

<style>
  .stats { position: absolute; inset-inline-start: 40px; top: 6px; bottom: 24px; width: 280px; padding: 22px; display: flex; flex-direction: column; gap: 14px; overflow: auto; }
  .art { flex: none; width: 84px; height: 84px; }
  .num { font-size: 46px; font-weight: 900; line-height: 1.1; }
  .dim { color: var(--tx2); }
  .bars { flex: none; display: flex; align-items: flex-end; gap: 9px; height: 130px; }
  .bars div { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 6px; font-size: 11px; color: var(--tx3); }
  .bars i { width: 100%; border-radius: 8px; background: linear-gradient(var(--c4), var(--c5)); transform-origin: bottom; animation: up .8s cubic-bezier(.3, 1.4, .5, 1) backwards; animation-delay: calc(var(--i) * 60ms); }
  @keyframes up { from { transform: scaleY(0); } }
  .hint { font-size: 13px; color: var(--tx3); }
  .stats .pill { margin-top: auto; flex: none; }
  .history { position: absolute; inset-inline-start: 336px; inset-inline-end: 40px; top: 6px; bottom: 24px; display: flex; flex-direction: column; gap: 10px; }
  .tools { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .chipf { height: 34px; padding: 0 14px; border-radius: 99px; background: var(--glass); border: 1px solid var(--edge); font-weight: 700; }
  .chipf[aria-pressed='true'] { background: var(--btn); color: var(--btnTx); }
  input { margin-inline-start: auto; width: 180px; height: 34px; border-radius: 99px; border: 1px solid var(--edge); background: var(--glass); padding: 0 16px; }
  input::placeholder { color: var(--tx3); }
  .day { display: flex; justify-content: space-between; padding: 10px 4px 6px; font-weight: 900; color: var(--tx2); }
  .entry { margin-bottom: 8px; border-radius: 18px; background: var(--glass); border: 1px solid var(--edge); overflow: hidden; }
  summary { display: flex; align-items: center; gap: 12px; padding: 10px 14px; cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary :global(.obj) { flex: none; width: 40px; height: 40px; }
  .grow { flex: 1; min-width: 0; }
  .grow b, .grow small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  :global([dir='rtl']) .grow small { text-align: right; }
  small { font-size: 12px; color: var(--tx3); }
  .time { flex: none; }
  .tag { flex: none; font-size: 12px; font-weight: 900; padding: 4px 12px; border-radius: 99px; background: var(--glass2); white-space: nowrap; }
  .tag::before { content: ''; display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-inline-end: 6px; background: var(--dot); }
  .amt { flex: none; width: 66px; text-align: end; font-weight: 800; }
  .act { flex: none; width: 86px; text-align: end; }
  .files { max-height: 180px; overflow: auto; padding: 0 66px 12px; font-size: 12px; color: var(--tx2); }
  .files span { display: block; font-weight: 800; }
  code { display: block; overflow-wrap: anywhere; user-select: text; -webkit-user-select: text; }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 12px; padding-top: 60px; }
  .empty .art { width: 120px; height: 120px; }
  .toast { position: absolute; bottom: 22px; left: 50%; translate: -50% 0; z-index: 9; padding: 10px 20px; border-radius: 99px; background: var(--btn); color: var(--btnTx); font-weight: 800; }
</style>
