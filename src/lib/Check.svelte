<script lang="ts">
  let { on, mixed = false, label, onchange }: { on: boolean; mixed?: boolean; label: string; onchange: (on: boolean) => void } = $props()
</script>

<button role="checkbox" aria-checked={mixed ? 'mixed' : on} aria-label={label} class={{ on: on || mixed }} onclick={() => onchange(!on)}>{mixed ? '–' : '✓'}</button>

<style>
  button { flex: none; width: 22px; height: 22px; padding: 0; border-radius: 999px; border: 1.5px solid var(--tx3); background: transparent; color: transparent; font-size: 13px; font-weight: 900; line-height: 1; }
  .on { background: var(--ac); border-color: var(--ac); color: var(--on); }
</style>
