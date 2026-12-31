<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from './prefs.svelte'
  let { title, lines, action, danger, oncancel, onconfirm }: { title: string; lines: string[]; action: string; danger: boolean; oncancel: () => void; onconfirm: () => void } = $props()
  let dialog: HTMLDialogElement
  onMount(() => dialog.showModal())
</script>

<!-- Focus starts on Cancel, so pressing Return never deletes. -->
<dialog bind:this={dialog} aria-label={title} oncancel={(e) => { e.preventDefault(); oncancel() }}>
  <h3>{title}</h3>
  {#each lines as line}<p>{line}</p>{/each}
  <div>
    <button onclick={oncancel}>{t('cancel')}</button>
    <button class={{ primary: true, danger }} onclick={onconfirm}>{action}</button>
  </div>
</dialog>

<style>
  dialog { width: 460px; padding: 24px; border: 1px solid var(--line2); border-radius: 16px; background: var(--card); color: var(--tx); }
  dialog::backdrop { background: rgba(20, 24, 27, .5); }
  h3 { margin: 0 0 10px; font-size: 22px; font-weight: 800; }
  p { color: var(--tx2); margin-bottom: 6px; }
  div { display: flex; gap: 10px; justify-content: flex-end; margin-top: 16px; }
  button { min-height: 42px; padding: 0 20px; border-radius: 999px; border: 1px solid var(--line2); background: transparent; font-weight: 800; }
  .primary { background: var(--ac); border-color: var(--ac); color: var(--on); }
  .danger { background: var(--red); border-color: var(--red); color: var(--bg); }
</style>
