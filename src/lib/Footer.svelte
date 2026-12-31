<script lang="ts">
  let { summary, note, action, disabled, onclick }: { summary: string; note: string; action: string; disabled: boolean; onclick: () => void } = $props()
</script>

<footer>
  <div><strong>{summary}</strong><span>{note}</span></div>
  <button class="btn solid" {disabled} {onclick}>{action}</button>
</footer>

<style>
  footer { flex: none; display: flex; align-items: center; gap: 16px; padding: 12px 20px; border-top: 1px solid var(--edge); }
  div { flex: 1; min-width: 0; }
  strong { display: block; font-size: 24px; font-weight: 900; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  span { font-size: 13px; color: var(--tx3); }
</style>
