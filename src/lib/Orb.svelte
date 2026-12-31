<script lang="ts">
  let { label, disabled = false, onclick }: { label: string; disabled?: boolean; onclick: () => void } = $props()
</script>

<div class={['orbwrap', { off: disabled }]}>
  <i class="halo" aria-hidden="true"></i>
  <svg viewBox="0 0 128 128" aria-hidden="true"><path d="M8 54C4 98 34 122 66 122c36 0 58-30 55-72" /><circle cx="118" cy="30" r="4" /></svg>
  <button class="orb" {disabled} {onclick}>{label}</button>
</div>

<style>
  .orbwrap { position: absolute; left: 50%; bottom: 22px; width: 136px; height: 136px; margin-left: -68px; z-index: 4; }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; animation: spin 6s linear infinite; pointer-events: none; }
  path { fill: none; stroke: var(--tx); stroke-width: 3; stroke-linecap: round; opacity: .55; }
  circle { fill: #f0b45a; }
  .halo { position: absolute; inset: 14px; border-radius: 50%; background: var(--c4); filter: blur(22px); animation: pulse 2.4s ease-in-out infinite; }
  .off .halo { display: none; }
  .orb { position: absolute; inset: 14px; padding: 0 6px; border: 0; border-radius: 50%; font-size: 18px; font-weight: 900; line-height: 1.2; color: #fff; background: radial-gradient(circle at 34% 26%, var(--c4), var(--c5) 72%); box-shadow: inset 0 2px 0 rgba(255, 255, 255, .6), inset 0 -8px 18px rgba(0, 0, 0, .22), 0 12px 28px var(--shadow); transition: transform .25s cubic-bezier(.3, 1.8, .5, 1); text-shadow: 0 1px 4px rgba(0, 0, 0, .3); }
  .orb:hover:enabled { transform: scale(1.07); }
  .orb:active:enabled { transform: scale(.94); }
  .orb:disabled { filter: grayscale(.6); opacity: .55; cursor: default; }
  @keyframes pulse { 50% { opacity: .35; transform: scale(1.18); } }
</style>
