<script lang="ts">
  import { onMount } from 'svelte'
  import Choices from './Choices.svelte'
  import { exportLog, protectedFolders, removalLog, restoreItem, type LogEntry } from './backend'
  import { apply, prefs, t } from './prefs.svelte'
  import { fill, size } from './scan.svelte'

  let folders = $state<string[]>([])
  let log = $state<LogEntry[]>([])
  let failed = $state(false)
  onMount(async () => {
    folders = await protectedFolders()
    log = await removalLog()
  })
  async function restore(entry: LogEntry) {
    failed = false
    try { await restoreItem(entry.time, entry.path) } catch { failed = true }
    log = await removalLog()
  }

  const status = (e: LogEntry) => t(e.outcome === 'removed' ? `log.${e.mode}` : `log.${e.outcome}`)
</script>

<div class="page">
  <h1>{t('settings.title')}</h1>
  <p class="lead">{t('settings.lead')}</p>

  <h2>{t('settings.general')}</h2>
  <section>
    <Choices />
    <label class="line">
      <span><strong>{t('menubar.setting')}</strong><small>{t('menubar.note')}</small></span>
      <input type="checkbox" role="switch" bind:checked={prefs.menubar} onchange={apply} />
    </label>
  </section>

  <div class="title">
    <h2 id="log">{t('settings.log')}</h2>
    {#if log.length}<button class="pill" onclick={exportLog}>{t('log.export')}</button>{/if}
  </div>
  {#if failed}<p class="lead" role="alert">{t('log.restore.failed')}</p>{/if}
  <section>
    {#each log as entry}
      <details>
        <summary class="line entry"><code dir="ltr">{entry.path}</code><span>{status(entry)}</span><span>{fill('log.files', { n: entry.files.length })}</span><span dir="ltr">{size(entry.bytes)}</span>
          {#if entry.outcome === 'removed' && entry.trashed}<button class="pill" onclick={(e) => { e.preventDefault(); restore(entry) }}>{t('log.restore')}</button>{/if}
        </summary>
        {#each entry.files as file}<code class="file" dir="ltr">{file}</code>{/each}
      </details>
    {:else}
      <p class="line">{t('settings.log.empty')}</p>
    {/each}
  </section>

  <h2>{t('settings.safety')}</h2>
  <section>
    <p class="line">{t('settings.trash')}</p>
    <p class="line">{t('settings.ask')}</p>
  </section>

  <h2>{t('settings.protected')}</h2>
  <p class="lead">{t('settings.protected.lead')}</p>
  <section class="folders">
    {#each folders as folder}<code dir="ltr">{folder}</code>{/each}
  </section>

</div>

<style>
  .page { position: absolute; top: 58px; bottom: 0; left: 0; right: 0; overflow: auto; padding: 22px 56px 32px; }
  h1 { font-size: 40px; }
  .title { display: flex; align-items: flex-end; justify-content: space-between; gap: 12px; margin-bottom: 4px; }
  label span { flex: 1; }
  label strong { display: block; font-weight: 500; }
  label small { display: block; color: var(--tx3); }
  input { width: 20px; height: 20px; accent-color: var(--ac); }
  .lead { color: var(--tx2); }
  section { border-block: 1px solid var(--line); }
  .line { min-height: 48px; display: flex; align-items: center; gap: 16px; border-bottom: 1px solid var(--line); }
  .line:last-child { border-bottom: 0; }
  .entry code { flex: 1; text-align: start; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  summary { cursor: pointer; }
  .file { display: block; padding: 2px 0; overflow-wrap: anywhere; }
  .folders { display: flex; flex-wrap: wrap; gap: 8px; padding: 12px 0; }
  code { font-size: 12px; color: var(--tx2); user-select: text; -webkit-user-select: text; }
  .folders code { border: 1px solid var(--line2); border-radius: 999px; padding: 2px 10px; }
</style>
