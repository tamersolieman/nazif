<script lang="ts">
  import Celebrate from './Celebrate.svelte'
  import EmptyTrash from './EmptyTrash.svelte'
  import { fill, size, type Session } from './scan.svelte'
  import { t } from './prefs.svelte'
  let { session }: { session: Session } = $props()
  const lead = $derived([
    session.result.removed ? fill('done.moved', { size: size(session.result.moved) }) : '',
    session.result.skipped ? `${t('done.skipped')}: ${session.result.skipped}.` : '',
    session.result.running ? t('uninstall.running') : '',
  ].join(' '))
</script>

<div class="scroll done"><Celebrate title={t(session.result.removed ? 'done.title' : 'done.none')} party={session.result.removed > 0} {lead}><EmptyTrash /></Celebrate></div>

<style>
  .done { position: relative; }
</style>
