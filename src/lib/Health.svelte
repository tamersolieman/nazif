<script lang="ts">
  import { onMount } from 'svelte'
  import EmptyTrash from './EmptyTrash.svelte'
  import Icon from './Icon.svelte'
  import Orb from './Orb.svelte'
  import { openPane } from './backend'
  import { windows } from './platform'
  import { checks, verdict, type Check, type Level } from './health'
  import { reading } from './reading.svelte'
  import { prefs, t, type Key } from './prefs.svelte'
  import { cleanup, fill, isolate, size } from './scan.svelte'
  import { smart } from './smart.svelte'
  import { MAIN, mix } from './sky'

  let { access, onaccess, onspace, onfiles, onlog }: { access: boolean; onaccess: () => void; onspace: () => void; onfiles: () => void; onlog: () => void } = $props()
  onMount(() => { reading.load() })

  const COLOR = { good: '#4cc38a', look: '#f0b45a', act: '#ff6b5e', tip: '#9fc4e8', none: '#98a2b3' }
  const h = $derived(reading.data)
  const list = $derived(h ? checks(h) : [])
  const of = (name: Check): Level | null => list.find(([c]) => c === name)?.[1] ?? null
  const overall = $derived(verdict(list))
  const good = $derived(list.filter(([, l]) => l === 'good').length)
  const R = 106, C = 2 * Math.PI * R
  const part = $derived(C / (list.length || 6))
  const locale = $derived(prefs.lang === 'ar' ? 'ar-u-nu-latn' : 'en')
  const when = (days: number) => (days === 0 ? t('health.today') : days === 1 ? t('health.yesterday') : fill('health.ago', { n: days }))

  const trend = $derived.by(() => {
    const t = h?.storage?.trend ?? []
    if (t.length < 2) return null
    const first = t[0], last = t[t.length - 1]
    const days = last[0] - first[0]
    const values = t.map(([, f]) => f)
    const low = Math.min(...values), span = Math.max(...values) - low || 1
    const points = t.map(([d, f]) => `${((d - first[0]) / days) * 150} ${48 - ((f - low) / span) * 42}`).join(' L')
    return { days, change: last[1] - first[1], points, end: 48 - ((last[1] - low) / span) * 42 }
  })

  const today = () => new Date().toDateString()
  let later = $state(localStorage.getItem('restartLater') === today())
  function postpone() { localStorage.setItem('restartLater', today()); later = true }

  type Todo = { level: Level | 'tip'; title: string; sub: string; go?: string; run?: () => void; trash?: boolean }
  const todos = $derived.by(() => {
    const all: Todo[] = []
    if (!h) return all
    const disk = of('disk'), storage = of('storage'), backup = of('backup'), memory = of('memory')
    if (disk === 'act') all.push({ level: 'act', title: t('health.do.disk'), sub: t('health.do.disk.sub'), go: t('health.do.open'), run: () => openPane('timemachine') })
    if (storage && storage !== 'good') all.push({ level: storage, title: t('health.do.space'), sub: fill('health.do.space.sub', { size: size(h.storage!.free) }), go: t('health.do.space.go'), run: onfiles })
    if (backup && backup !== 'good') all.push({ level: backup, title: t('health.do.backup'), sub: h.backup.state === 'done' ? fill('health.do.backup.sub', { when: when(h.backup.days) }) : t('health.do.backup.none'), go: t('health.do.open'), run: () => openPane('timemachine') })
    if (memory && memory !== 'good') all.push({ level: memory, title: t('health.do.memory'), sub: t('health.do.memory.sub') })
    if (reading.trash.items) all.push({ level: 'tip', title: t('health.do.trash'), sub: fill('health.do.trash.sub', { size: size(reading.trash.bytes) }), trash: true })
    if (of('battery') === 'look') all.push({ level: 'look', title: t('health.do.battery'), sub: fill('health.do.battery.sub', { n: h.battery!.capacity! }), go: t('health.do.details'), run: () => openPane('battery') })
    if (of('uptime') === 'look' && !later) all.push({ level: 'look', title: t('health.do.restart'), sub: fill('health.do.restart.sub', { n: h.uptime_days! }), go: t('health.do.later'), run: postpone })
    return all.sort((a, b) => Number(b.level === 'act') - Number(a.level === 'act')).slice(0, 3)
  })

  const cleared = $derived.by(() => {
    const c = h?.cleared
    const parts = c ? ([['nav.cleanup', c.cleanup, MAIN.cleanup], ['nav.apps', c.apps, MAIN.apps], ['nav.files', c.files, MAIN.files], ['health.part.trash', c.trash, MAIN.history]] as [Key, number, string][]).filter(([, n]) => n > 0) : []
    return { parts, total: parts.reduce((n, [, b]) => n + b, 0), since: c?.since ? new Date(c.since).toLocaleDateString(locale, { day: 'numeric', month: 'long' }) : '' }
  })

  const RULES: [Check, boolean, boolean][] = [['storage', true, true], ['backup', true, true], ['battery', true, false], ['memory', true, true], ['disk', false, true], ['uptime', true, false]]
  const show = (node: HTMLDialogElement) => node.showModal()
  let why = $state(false)
</script>

{#snippet head(level: Level | null, name: string, action?: string, run?: () => void)}
  <div class="th"><i class={['dot', { pulse: level && level !== 'good' }]} style="--s:{COLOR[level ?? 'none']}"></i><span class="name">{name}</span>{#if action}<button onclick={run}>{action}</button>{/if}</div>
{/snippet}

<div class="health">
  <div class="side">
    <section class="panel verdict in">
      <div class="vring" style="--v:{COLOR[overall ?? 'none']}">
        <i class="glow"></i><div class="orbiter"><i></i></div>
        <svg viewBox="0 0 236 236" aria-hidden="true">
          {#each h ? list : Array(6).fill(['', null]) as [, level], i}
            <circle style="--i:{i};stroke:{COLOR[(level as Level) ?? 'none']}" cx="118" cy="118" r={R} stroke-dasharray="{part - 22} {C - part + 22}" stroke-dashoffset={-part * i - 11} />
          {/each}
        </svg>
        <div class="word" role="status">
          <span>{t('health.your')}</span>
          <b style="color:{overall ? (prefs.theme === 'dark' ? COLOR[overall] : mix(COLOR[overall], '#000000', 0.4)) : 'var(--tx2)'}">{overall ? t(`health.${overall}`) : t(reading.failed || h ? 'health.unread' : 'health.checking')}</b>
          {#if h && overall}<span>{fill('health.count', { count: `${good} / ${list.length}` })}</span>{/if}
        </div>
      </div>
      <div class="model"><bdi>{h?.model ?? ''}</bdi><small><bdi dir="ltr">{[h?.chip, h?.macos && `macOS ${h.macos}`].filter(Boolean).join(' · ')}</bdi></small></div>
      <button class="why" onclick={() => (why = true)}>{t('health.why')}</button>
    </section>
    <section class="panel next in" style="--i:2">
      <h3>{t('health.next')}</h3>
      {#each todos as todo (todo.title)}
        <div class="todo in">
          <i class="dot" style="--s:{COLOR[todo.level]}"></i>
          <div><b>{todo.title}</b><small>{todo.sub}</small></div>
          {#if todo.trash}<EmptyTrash small={todo.go ?? t('health.do.trash.go')} onemptied={() => reading.load()} />
          {:else if todo.go}<button class="btn" onclick={todo.run}>{todo.go}</button>{/if}
        </div>
      {:else}
        <div class="calm">{#if h && overall}<div class="calm-art"><Icon kind="home" /></div><b>{t('health.calm')}</b>{:else}<b>{t(reading.failed || h ? 'health.unread' : 'health.checking')}</b>{/if}</div>
      {/each}
    </section>
  </div>

  {#if h}
    {@render vitals(h)}
  {/if}

  <p class="foot in" style="--i:8">{t('health.note')}</p>
  <!-- Smart Care is not on Windows yet, so neither is its button. -->
  {#if !windows}
    <div class="foot end in" style="--i:8">
      {#if access}<p>{t('health.scan.note')}</p>
      {:else}<p role="status">{t('home.access.off')}</p><button class="pill" onclick={onaccess}>{t('home.access.fix')}</button>{/if}
    </div>
    <div class="orbit"><Orb label={t('home.scan')} disabled={cleanup.stage === 'scanning' || cleanup.stage === 'working'} onclick={() => smart.scan()} /></div>
  {/if}
</div>

{#snippet vitals(h: NonNullable<typeof reading.data>)}
  <div class="vitals">
    <article class={['card tile in storage', { wide: !h.battery }]} style="--i:1;--s:{COLOR[of('storage') ?? 'none']}">
      {@render head(of('storage'), `${t('health.check.storage')}${h.storage?.name ? ` · ${isolate(h.storage.name)}` : ''}`, t('health.space'), onspace)}
      {#if h.storage}
        <div class="flex">
          <div class="main">
            <div class="val"><bdi dir="ltr">{size(h.storage.free)}</bdi><small>{fill('health.free', { total: size(h.storage.total) })}</small></div>
            <div class="usebar"><i style="width:{((h.storage.total - h.storage.free) / h.storage.total) * 100}%;background:{of('storage') === 'good' ? 'var(--btn)' : COLOR[of('storage')!]}"></i></div>
            <div class="sub">{trend ? fill(trend.change >= 0 ? 'health.trend.more' : 'health.trend.less', { size: size(Math.abs(trend.change)), days: trend.days }) : t('health.trend.start')}</div>
            <div class="fine">{t(h.storage.purgeable ? 'health.finder' : 'health.plain')}</div>
          </div>
          {#if trend}
            <div class="trend">
              <svg viewBox="0 0 150 54" aria-hidden="true"><path d="M{trend.points}" /><circle cx="150" cy={trend.end} r="4" /></svg>
              {fill('health.trend.label', { days: trend.days })}
            </div>
          {/if}
        </div>
      {:else}<div class="val">{t('health.unread')}</div>{/if}
    </article>

    {#if h.battery}
      <article class="card tile in" style="--i:2;--s:{COLOR[of('battery') ?? 'none']}">
        {@render head(of('battery'), t('health.check.battery'), t('health.do.details'), () => openPane('battery'))}
        {#if h.battery.capacity !== null}
          <div class="val"><bdi dir="ltr">{h.battery.capacity}%</bdi><small>{t('health.capacity')}</small></div>
          <div class="batt">{#each Array(10) as _, i}<i class={{ f: i < Math.round(h.battery.capacity / 10) }} style="--i:{i}"></i>{/each}</div>
        {:else}<div class="val">{t('health.unread')}</div>{/if}
        <div class="sub">{h.battery.cycles !== null ? fill('health.cycles', { n: h.battery.cycles }) : ''}</div>
      </article>
    {/if}

    <article class="card tile in" style="--i:3;--s:{COLOR[of('memory') ?? 'none']}">
      {@render head(of('memory'), t('health.memory'))}
      {#if h.memory}
        <div class="val">{t(`health.memory.${h.memory.pressure}` as Key)}</div>
        <div class="usebar"><i style="width:{h.memory.total ? Math.min(100, (h.memory.used / h.memory.total) * 100) : 0}%;background:{COLOR[h.memory.pressure]}"></i></div>
        <div class="sub">{#if h.memory.heaviest.length}{t('health.heaviest')} <bdi dir="ltr">{h.memory.heaviest.map(([n, b]) => `${n} ${size(b)}`).join(' · ')}</bdi>{/if}</div>
      {:else}<div class="val">{t('health.unread')}</div>{/if}
    </article>

    <article class="card tile in" style="--i:4;--s:{COLOR[of('backup') ?? 'none']}">
      {@render head(of('backup'), t('health.check.backup'), t('health.do.open'), () => openPane('timemachine'))}
      <div class="val">{h.backup.state === 'done' ? when(h.backup.days) : t(h.backup.state === 'none' ? 'health.backup.none' : 'health.unread')}</div>
      <div class="sub">{t(h.backup.state === 'done' ? 'health.backup.sub' : h.backup.state === 'none' ? 'health.backup.none.sub' : 'health.backup.unread.sub')}</div>
    </article>

    <article class="card tile in" style="--i:5;--s:{COLOR[of('disk') ?? 'none']}">
      {@render head(of('disk'), t('health.check.disk'))}
      <div class="val">{t(h.disk === null ? 'health.unread' : h.disk ? 'health.disk.good' : 'health.disk.act')}</div>
      <div class="sub">{h.disk === null ? '' : t('health.disk.sub')}</div>
    </article>

    <article class="card tile in cleared" style="--i:6">
      <div class="th"><span class="name">{t('health.cleared')}</span><button onclick={onlog}>{t('health.history')}</button></div>
      {#if cleared.total}
        <div class="val"><bdi dir="ltr">{size(cleared.total)}</bdi><small>{fill('health.since', { date: cleared.since })}</small></div>
        <div class="usebar">{#each cleared.parts as [key, bytes, color] (key)}<i style="width:{(bytes / cleared.total) * 100}%;background:{mix(color, '#ffffff', 0.3)}"></i>{/each}</div>
        <div class="legend">{#each cleared.parts as [key, bytes, color] (key)}<span><i style="background:{mix(color, '#ffffff', 0.3)}"></i>{t(key)} <bdi dir="ltr">{size(bytes)}</bdi></span>{/each}</div>
      {:else}
        <div class="val">{t('health.cleared.none')}</div><div class="sub">{t('health.cleared.none.sub')}</div>
      {/if}
    </article>

    <article class="card tile in" style="--i:7;--s:{COLOR[of('uptime') ?? 'none']}">
      {@render head(of('uptime'), t('health.check.uptime'))}
      <div class="val">{h.uptime_days === null ? t('health.unread') : fill('health.days', { n: h.uptime_days })}</div>
      <div class="sub">{reading.startup === null ? '' : fill('health.startup', { n: reading.startup })}</div>
    </article>
  </div>
{/snippet}

{#if why}
  <dialog {@attach show} onclose={() => (why = false)}>
    <h2>{t('health.why.title')}</h2>
    <p>{t('health.why.lead')}</p>
    <table>
      <thead><tr><th>{t('health.why.check')}</th><th>{t('health.why.good')}</th><th>{t('health.why.look')}</th><th>{t('health.why.act')}</th></tr></thead>
      <tbody>
        {#each RULES.filter(([c]) => c !== 'battery' || h?.battery !== null) as [check, look, act] (check)}
          <tr>
            <td><i class="dot" style="--s:{COLOR[of(check) ?? 'none']}"></i><b>{t(`health.check.${check}`)}</b>{#if h && !of(check)}<small>{t('health.unread')}</small>{/if}</td>
            <td>{t(`health.rule.${check}.good` as Key)}</td>
            <td>{check === 'disk' || !look ? '—' : t(`health.rule.${check}.look` as Key)}</td>
            <td>{act ? t(`health.rule.${check}.act` as Key) : '—'}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <form method="dialog"><button class="btn solid">{t('health.why.close')}</button></form>
  </dialog>
{/if}

<style>
  .health { position: absolute; inset: 0; }
  .side { position: absolute; inset-inline-start: 40px; top: 6px; bottom: 16px; width: 340px; display: flex; flex-direction: column; gap: 12px; }
  .verdict { flex: none; padding: 12px; display: flex; flex-direction: column; align-items: center; text-align: center; }
  .vring { position: relative; width: 236px; height: 236px; flex: none; }
  .vring svg { width: 100%; height: 100%; transform: rotate(-90deg); overflow: visible; }
  circle { fill: none; stroke-width: 12; stroke-linecap: round; }
  .vring circle { animation: draw 1s cubic-bezier(.3, .9, .3, 1) both; animation-delay: calc(var(--i) * 110ms); }
  @keyframes draw { from { stroke-dasharray: 0 666; opacity: 0; } }
  .glow { position: absolute; inset: 34px; border-radius: 50%; background: var(--v); filter: blur(34px); opacity: .34; animation: breathe 3.4s ease-in-out infinite; }
  @keyframes breathe { 50% { opacity: .18; transform: scale(1.1); } }
  .orbiter { position: absolute; inset: -9px; animation: spin 14s linear infinite; }
  .orbiter i { position: absolute; top: -3px; left: 50%; width: 9px; height: 9px; margin-left: -4px; border-radius: 50%; background: #f0b45a; box-shadow: 0 0 12px 3px rgba(240, 180, 90, .6); }
  .word { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; }
  .word span { font-size: 13px; color: var(--tx2); font-weight: 700; }
  .word b { font-size: 28px; font-weight: 900; line-height: 1.25; max-width: 170px; }
  .model { margin-top: 10px; font-weight: 800; min-height: 40px; }
  .model small { display: block; font-size: 13px; color: var(--tx3); font-weight: 500; }
  .why { margin-top: 2px; padding: 0; border: 0; background: none; font-weight: 800; font-size: 13px; color: var(--tx2); text-decoration: underline; text-underline-offset: 3px; }
  .next { flex: 1; min-height: 0; padding: 10px 14px; display: flex; flex-direction: column; gap: 6px; overflow: auto; scrollbar-width: none; }
  h3 { margin: 0; font-size: 15px; font-weight: 900; }
  .todo { flex: none; display: flex; align-items: center; gap: 10px; padding: 6px 10px; border-radius: 14px; background: var(--glass); }
  .todo div { flex: 1; min-width: 0; line-height: 1.25; }
  .todo b { display: block; font-size: 13.5px; }
  .todo small { font-size: 12px; color: var(--tx3); }
  .todo .btn { min-height: 30px; padding: 0 12px; font-size: 13px; }
  .calm { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; gap: 6px; color: var(--tx2); }
  .calm-art { width: 64px; height: 64px; min-height: 0; animation: float 5s ease-in-out infinite alternate; }

  .vitals { position: absolute; inset-inline-start: 396px; inset-inline-end: 40px; top: 6px; bottom: 128px; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); grid-template-rows: 1.2fr 1fr 1fr; gap: 12px; }
  .storage, .cleared { grid-column: span 2; }
  .storage.wide { grid-column: span 3; }
  .tile { display: flex; flex-direction: column; justify-content: space-between; gap: 3px; padding: 11px 14px; min-height: 0; border-radius: 22px; }
  .th { display: flex; align-items: center; gap: 8px; font-weight: 800; color: var(--tx2); font-size: 13px; min-width: 0; }
  .th .name { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .th button { flex: none; font-size: 12px; font-weight: 900; color: var(--tx2); padding: 1px 10px; border-radius: 99px; background: var(--glass2); border: 1px solid var(--edge); }
  .dot { display: inline-block; position: relative; width: 10px; height: 10px; border-radius: 50%; flex: none; background: var(--s); box-shadow: 0 0 0 3px color-mix(in srgb, var(--s) 25%, transparent); }
  .dot.pulse::after { content: ''; position: absolute; inset: 0; border-radius: 50%; background: var(--s); animation: beat 1.6s ease-out infinite; }
  @keyframes beat { from { opacity: .5; } to { opacity: 0; transform: scale(2.6); } }
  .val { font-size: clamp(20px, 2.2vw, 27px); font-weight: 900; line-height: 1.2; }
  .val small { font-size: 13px; font-weight: 700; color: var(--tx2); margin-inline-start: 6px; }
  .sub { font-size: 12.5px; line-height: 1.3; }
  .fine { font-size: 11px; color: var(--tx3); line-height: 1.3; }
  .usebar { flex: none; height: 9px; border-radius: 9px; background: var(--hair); overflow: hidden; display: flex; gap: 2px; margin-block: 3px; }
  .usebar i { display: block; height: 100%; animation: grow 1s cubic-bezier(.2, .8, .2, 1) both; transform-origin: left; }
  :global([dir='rtl']) .usebar i { transform-origin: right; }
  @keyframes grow { from { transform: scaleX(0); } }
  .flex { display: flex; align-items: flex-end; gap: 16px; }
  .main { flex: 1; min-width: 0; }
  .trend { width: 140px; flex: none; text-align: center; font-size: 11px; color: var(--tx3); }
  .trend svg { width: 140px; height: 54px; overflow: visible; }
  .trend path { fill: none; stroke: var(--s); stroke-width: 3; stroke-linecap: round; stroke-linejoin: round; stroke-dasharray: 600; animation: line 1.4s .3s ease both; }
  .trend circle { fill: var(--s); stroke: none; }
  @keyframes line { from { stroke-dashoffset: 600; } }
  .legend { display: flex; flex-wrap: wrap; gap: 2px 14px; font-size: 12px; color: var(--tx2); }
  .legend i { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-inline-end: 5px; }
  .batt { display: flex; gap: 3px; height: 12px; direction: ltr; flex: none; }
  .batt i { flex: 1; border-radius: 3px; background: var(--hair); }
  .batt i.f { background: var(--s); animation: pop .4s cubic-bezier(.3, 1.8, .5, 1) both; animation-delay: calc(var(--i) * 50ms); }

  .foot { position: absolute; inset-inline-start: 400px; bottom: 40px; width: calc(50% - 300px); font-size: 12.5px; color: var(--tx3); }
  .foot.end { inset-inline-start: auto; inset-inline-end: 44px; display: flex; flex-direction: column; align-items: flex-end; gap: 6px; text-align: end; }
  /* The button sits under the middle of the tiles. */
  .orbit :global(.orbwrap) { left: calc(50% + 178px); bottom: 2px; width: 124px; height: 124px; margin-left: -62px; }
  :global([dir='rtl']) .orbit :global(.orbwrap) { left: calc(50% - 178px); }
  .orbit :global(.orb) { font-size: 16px; }

  dialog { width: 640px; max-width: calc(100% - 48px); border-radius: 24px; padding: 20px 26px; background: var(--c1); color: var(--tx); border: 1px solid var(--edge); box-shadow: 0 30px 70px rgba(0, 0, 0, .4); }
  dialog::backdrop { background: rgba(5, 8, 15, .55); }
  dialog h2 { margin: 0 0 6px; font-size: 20px; color: var(--tx); }
  table { width: 100%; border-collapse: collapse; margin: 12px 0 14px; font-size: 14px; }
  td, th { padding: 7px 6px; border-bottom: 1px solid var(--edge); text-align: start; }
  th { font-size: 12px; color: var(--tx3); }
  td .dot { margin-inline-end: 8px; }
  td small { display: block; font-size: 11px; color: var(--tx3); }

  /* The smallest window. */
  @media (max-height: 760px) {
    .vring { width: 188px; height: 188px; }
    .glow { inset: 28px; }
    .word b { font-size: 23px; max-width: 132px; }
    .word span { font-size: 12px; }
    .model { margin-top: 8px; min-height: 36px; }
    .vitals { bottom: 118px; gap: 10px; }
    .tile { padding: 8px 12px; }
    .fine { display: none; }
    .foot { bottom: 30px; }
  }
</style>
