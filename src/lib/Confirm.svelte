<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from './prefs.svelte'
  let { title, lines, action, danger, oncancel, onconfirm }: { title: string; lines: string[]; action: string; danger: boolean; oncancel: () => void; onconfirm: () => void } = $props()
  let dialog: HTMLDialogElement
  onMount(() => dialog.showModal())
</script>

<!-- Focus starts on Cancel, so pressing Return never deletes. -->
<dialog bind:this={dialog} class="in" aria-label={title} oncancel={(e) => { e.preventDefault(); oncancel() }}>
  <h3>{title}</h3>
  {#each lines as line}<p>{line}</p>{/each}
  <div>
    <button class="pill" onclick={oncancel}>{t('cancel')}</button>
    <button class={['pill', 'solid', { danger }]} onclick={onconfirm}>{action}</button>
  </div>
</dialog>

<style>
  dialog { width: 460px; padding: 24px; border: 1px solid var(--edge); border-radius: 24px; background: color-mix(in srgb, var(--c0) 80%, #8890a8); color: var(--tx); box-shadow: 0 30px 80px rgba(0, 0, 0, .45); }
  :global([data-theme='light']) dialog { background: #fff; }
  dialog::backdrop { background: rgba(8, 10, 20, .55); }
  h3 { margin: 0 0 10px; font-size: 22px; font-weight: 900; }
  p { color: var(--tx2); margin-bottom: 6px; overflow-wrap: anywhere; }
  div { display: flex; gap: 10px; justify-content: flex-end; margin-top: 16px; }
  .pill.danger { background: #b52a68; border-color: #b52a68; color: #fff; }
</style>
