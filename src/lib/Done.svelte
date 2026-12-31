<script lang="ts">
  import { fill, size, type Session } from './scan.svelte'
  import { t } from './prefs.svelte'
  let { session }: { session: Session } = $props()
</script>

<p class="note" role="status">{fill('done.moved', { size: size(session.result.moved) })}
  {#if session.result.skipped}· {t('done.skipped')}: {session.result.skipped}{/if}
  {#if session.result.running}<br />{t('uninstall.running')}{/if}</p>
