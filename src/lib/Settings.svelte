<script lang="ts">
  import { onMount } from 'svelte'
  import Choices from './Choices.svelte'
  import { protectedFolders } from './backend'
  import { windows } from './platform'
  import { apply, prefs, t } from './prefs.svelte'

  let folders = $state<string[]>([])
  onMount(async () => { if (!windows) folders = await protectedFolders() })
</script>

<div class="page">
  <h1>{t('settings.title')}</h1>
  <p class="lead">{t('settings.lead')}</p>

  <h2>{t('settings.general')}</h2>
  <section class="panel in">
    <Choices />
    <!-- The tray icon and removal come to Windows in later steps. -->
    {#if !windows}
      <label class="line">
        <span><strong>{t('menubar.setting')}</strong><small>{t('menubar.note')}</small></span>
        <input type="checkbox" role="switch" bind:checked={prefs.menubar} onchange={apply} />
      </label>
    {/if}
  </section>

  {#if !windows}
    <h2>{t('settings.safety')}</h2>
    <section class="panel in" style="--i:1">
      <p class="line">{t('settings.trash')}</p>
      <p class="line">{t('settings.ask')}</p>
    </section>

    <h2>{t('settings.protected')}</h2>
    <section class="panel in" style="--i:2">
      <p class="line">{t('settings.protected.lead')}</p>
      <div class="folders">{#each folders as folder}<code dir="ltr">{folder}</code>{/each}</div>
    </section>
  {/if}
</div>

<style>
  .page { position: absolute; top: 0; bottom: 0; left: 0; right: 0; overflow: auto; padding: 6px 120px 32px; }
  h1 { font-size: 34px; }
  h2 { margin-inline: 4px; }
  section { padding: 0 20px; border-radius: 20px; }
  label span { flex: 1; }
  label strong { display: block; font-weight: 700; }
  label small { display: block; color: var(--tx3); }
  input { width: 20px; height: 20px; accent-color: var(--c5); }
  .line { min-height: 48px; display: flex; align-items: center; gap: 16px; border-bottom: 1px solid var(--hair); }
  .line:last-child { border-bottom: 0; }
  .folders { display: flex; flex-wrap: wrap; gap: 8px; padding: 12px 0; }
  code { font-size: 12px; color: var(--tx2); border: 1px solid var(--edge); border-radius: 999px; padding: 2px 10px; user-select: text; -webkit-user-select: text; }
</style>
