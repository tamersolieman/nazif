<script lang="ts">
  import Check from './Check.svelte'
  import Confirm from './Confirm.svelte'
  import Done from './Done.svelte'
  import Footer from './Footer.svelte'
  import Hero from './Hero.svelte'
  import Icon from './Icon.svelte'
  import Review from './Review.svelte'
  import Scanner from './Scanner.svelte'
  import SelectAll from './SelectAll.svelte'
  import Programs, { programs } from './Programs.svelte'
  import Updates from './Updates.svelte'
  import { windows } from './platform'
  import { updates } from './checker.svelte'
  import { fill, isolate, leftovers, size, total, uninstaller } from './scan.svelte'
  import { t, type Key } from './prefs.svelte'

  type Tab = 'uninstaller' | 'leftovers' | 'updates'
  let { tab = $bindable(), onlog }: { tab: Tab; onlog: () => void } = $props()
  let asking = $state(false)
  let picked = $state(0)
  const session = $derived(tab === 'uninstaller' ? uninstaller : leftovers)
  // Windows lists programs and runs their own uninstallers instead of moving files.
  const native = $derived(windows && tab === 'uninstaller')
  const started = $derived(tab === 'updates' || uninstaller.stage !== 'idle' || leftovers.stage !== 'idle' || programs.list !== null || programs.busy)
  const busy = $derived(session.stage === 'scanning' || session.stage === 'working')
  $effect(() => {
    const s = tab === 'uninstaller' ? uninstaller : leftovers
    if (native) { if (started && !programs.list) programs.load() }
    else if (tab !== 'updates' && started && s.stage === 'idle' && !s.failed) s.scan()
  })

  const apps = $derived(uninstaller.items.filter((i) => i.rule === 'app'))
  const current = $derived(apps.find((a) => a.group === picked) ?? apps[0])
  const files = $derived(current ? uninstaller.items.filter((i) => i.group === current.group) : [])
  // Only the app on screen is ever sent for removal.
  const chosen = $derived(tab === 'uninstaller' ? files.filter((i) => i.selected) : leftovers.chosen)
  const appSize = (group: number) => size(total(uninstaller.items.filter((i) => i.group === group)))
  const used = (days: number, note: string) => (note === 'unused' ? t('uninstall.never') : days ? fill('uninstall.used', { n: days }) : t('uninstall.today'))
</script>

{#if !started}
  <Hero kind="apps" title={t('apps.title')} lead={uninstaller.failed ? t('scan.failed') : t('apps.lead')}
    features={[
      { icon: 'apps', title: t('apps.uninstaller'), text: t('apps.uninstaller.detail') },
      { icon: 'cleanup', title: t('apps.leftovers'), text: t('apps.leftovers.detail') },
      { icon: 'home', title: t('apps.updates'), text: t('apps.updates.detail') },
    ]}
    action={{ label: t('scan.start'), onclick: () => (native ? programs.load() : session.scan()) }} />
{:else}
  <Review>
    {#snippet side()}
      {#each [['uninstaller', 'apps'], ['leftovers', 'cleanup'], ['updates', 'home']] as const as [id, icon]}
        <button class="cat" aria-pressed={tab === id} onclick={() => (tab = id)}><Icon kind={icon} /><b>{t(`apps.${id}`)}</b></button>
      {/each}
    {/snippet}
    <header>
      <div><h1>{t(`apps.${tab}`)}</h1><p>{tab !== 'updates' && session.failed ? t('scan.failed') : tab !== 'updates' && session.blocked ? t('uninstall.running') : t(tab === 'uninstaller' ? 'uninstall.lead' : tab === 'leftovers' ? 'leftovers.lead' : 'updates.lead')}</p></div>
      {#if native}
        <button class="pill" disabled={programs.busy} onclick={() => programs.load()}>{t('scan.again')}</button>
      {:else if tab === 'updates'}
        <button class="pill" disabled={updates.busy} onclick={() => updates.check()}>{t('scan.again')}</button>
      {:else}
        {#if session.stage === 'done'}<button class="pill" onclick={onlog}>{t('done.log')}</button>{/if}
        <button class="pill" disabled={busy} onclick={() => session.scan()}>{t('scan.again')}</button>
      {/if}
    </header>
    {#if tab === 'updates'}
      <Updates />
    {:else if native}
      <Programs onleftovers={() => (tab = 'leftovers')} />
    {:else if busy}
      <div class="scroll busy"><Scanner small kind="apps" title={t(session.stage === 'scanning' ? 'scan.doing' : 'working')} cleaning={session.stage === 'working'} /></div>
    {:else if session.stage === 'done'}
      <Done {session} />
    {:else if tab === 'uninstaller'}
      <div class="columns">
        <div class="scroll apps">
          {#each apps as app (app.id)}
            <button class={['item', { current: app === current }]} aria-pressed={app === current} onclick={() => (picked = app.group)}>
              <span class="grow"><strong><bdi>{app.label}</bdi></strong><small>{used(app.days, app.note)}</small></span>
              <b dir="ltr">{appSize(app.group)}</b>
            </button>
          {:else}
            <p class="note">{t('uninstall.empty')}</p>
          {/each}
        </div>
        {#if current}
          <div class="scroll">
            <h2>{fill('uninstall.files', { name: current.label })}</h2>
            <!-- The app itself stays ticked, so only its other files are counted. -->
            <SelectAll count={files.length - 1} picked={files.filter((i) => i.rule !== 'app' && i.selected).length}
              onchange={(on) => { for (const i of files) if (i.rule !== 'app') i.selected = on }} />
            {#each files as item (item.id)}
              <div class="item">
                <!-- The app itself is what is being uninstalled, so it stays ticked. -->
                <Check on={item.selected} label={item.path} onchange={(on) => { if (item.rule !== 'app') item.selected = on }} />
                <span class="grow"><strong>{t(`kind.${item.rule}` as Key)}</strong><small dir="ltr">{item.path}</small></span>
                {#if item.note === 'name'}<span class="chip">{t('uninstall.match')}</span>{/if}
                <b dir="ltr">{size(item.bytes)}</b>
              </div>
            {/each}
            <div class="item locked">
              <i aria-hidden="true">✓</i>
              <span class="grow"><strong>{t('uninstall.documents')}</strong><small>{t('uninstall.documents.detail')}</small></span>
            </div>
          </div>
        {/if}
      </div>
    {:else}
      <SelectAll count={leftovers.items.length} picked={chosen.length} onchange={(on) => { for (const i of leftovers.items) i.selected = on }} />
      <div class="scroll">
        {#each leftovers.items as item (item.id)}
          <div class="item">
            <Check on={item.selected} label={item.path} onchange={(on) => (item.selected = on)} />
            <span class="grow"><strong><bdi>{item.label}</bdi></strong><small dir="ltr">{item.path}</small></span>
            {#if item.note === 'unsure'}<span class="chip">{t('leftovers.unsure')}</span>{/if}
            <b dir="ltr">{size(item.bytes)}</b>
          </div>
        {:else}
          <p class="note">{t('leftovers.empty')}</p>
        {/each}
      </div>
    {/if}
    {#if tab === 'updates' || native}
      <!-- Updating and uninstalling are done row by row. -->
    {:else if tab === 'uninstaller'}
      <Footer summary={current && session.stage === 'review' ? `${isolate(current.label)} · ${isolate(size(total(chosen)))}` : ''} note={t('uninstall.note')} action={t('uninstall.action')}
        disabled={session.stage !== 'review' || !chosen.length} onclick={() => (asking = true)} />
    {:else}
      <Footer summary={chosen.length ? fill('review.selected', { total: size(total(chosen)) }) : t('leftovers.none')} note={t('leftovers.note')} action={t('confirm.move')}
        disabled={session.stage !== 'review' || !chosen.length} onclick={() => (asking = true)} />
    {/if}
  </Review>
  {#if asking}
    <Confirm title={tab === 'uninstaller' && current ? fill('uninstall.ask', { name: current.label }) : fill('confirm.title', { total: size(total(chosen)) })}
      lines={[fill('confirm.items', { n: chosen.length }), fill('confirm.trash', { size: size(total(chosen)) })]} danger={tab === 'uninstaller'}
      action={t(tab === 'uninstaller' ? 'uninstall.action' : 'confirm.move')} oncancel={() => (asking = false)}
      onconfirm={() => { asking = false; session.remove($state.snapshot(chosen)) }} />
  {/if}
{/if}

<style>
  .columns { flex: 1; min-height: 0; display: flex; border-top: 1px solid var(--edge); }
  .busy { position: relative; }
  .apps { flex: none; width: 300px; border-inline-end: 1px solid var(--edge); }
  button.item { width: 100%; border-width: 0 0 1px; background: none; text-align: start; }
  button.item.current { background: var(--glass2); }
  h2 { margin: 14px 20px 0; font-size: 16px; color: var(--tx); }
  .locked i { width: 22px; text-align: center; font-style: normal; color: var(--ok); font-weight: 900; }
</style>
