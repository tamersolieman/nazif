<script lang="ts">
  import { isTauri } from '@tauri-apps/api/core'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { t } from './prefs.svelte'

  // Windows only: Nazif draws its own title bar, so it needs its own window buttons.
  const act = (what: 'minimize' | 'toggleMaximize' | 'close') => { if (isTauri()) getCurrentWindow()[what]() }
</script>

<div class="win" dir="ltr">
  <button aria-label={t('window.minimize')} title={t('window.minimize')} onclick={() => act('minimize')}><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5h10" /></svg></button>
  <button aria-label={t('window.maximize')} title={t('window.maximize')} onclick={() => act('toggleMaximize')}><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M.5.5h9v9h-9z" /></svg></button>
  <button class="close" aria-label={t('window.close')} title={t('window.close')} onclick={() => act('close')}><svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" /></svg></button>
</div>

<style>
  .win { position: absolute; top: 0; right: 0; display: flex; z-index: 10; }
  button { width: 46px; height: 30px; padding: 0; display: flex; align-items: center; justify-content: center; border: 0; background: none; cursor: default; }
  button:hover { background: var(--glass2); }
  .close:hover { background: #c42b1c; color: #fff; }
  svg { width: 10px; height: 10px; fill: none; stroke: currentColor; stroke-width: 1; }
</style>
