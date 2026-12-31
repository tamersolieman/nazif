<script lang="ts">
  let { on, mixed = false, label, onchange }: { on: boolean; mixed?: boolean; label: string; onchange: (on: boolean) => void } = $props()
</script>

<button role="checkbox" aria-checked={mixed ? 'mixed' : on} aria-label={label} class={{ on: on || mixed }} onclick={() => onchange(!on)}>{mixed ? '–' : '✓'}</button>

<style>
  button { flex: none; width: 24px; height: 24px; padding: 0; border-radius: 8px; border: 2px solid var(--tx3); background: transparent; color: transparent; font-size: 14px; font-weight: 900; line-height: 1; transition: transform .2s cubic-bezier(.3, 2, .5, 1); }
  .on { background: var(--btn); border-color: var(--btn); color: var(--btnTx); transform: scale(1.08); }
</style>
