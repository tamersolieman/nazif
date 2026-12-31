<script lang="ts">
  let { summary, note, action, disabled, onclick }: { summary: string; note: string; action: string; disabled: boolean; onclick: () => void } = $props()
</script>

<footer>
  <div><strong>{summary}</strong><span>{note}</span></div>
  <button {disabled} {onclick}>{action}</button>
</footer>

<style>
  footer { flex: none; display: flex; align-items: center; gap: 16px; padding: 12px 0 24px; border-top: 1px solid var(--line); }
  div { flex: 1; }
  strong { display: block; font-size: 24px; font-weight: 900; }
  span { font-size: 13px; color: var(--tx3); }
  button { width: 96px; height: 96px; flex: none; border: 0; border-radius: 999px; background: var(--tx); color: var(--bg); font-size: 14px; font-weight: 900; }
  button:disabled { opacity: .35; cursor: default; }
</style>
