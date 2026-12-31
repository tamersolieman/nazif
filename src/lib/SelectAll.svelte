<script lang="ts">
  import Check from './Check.svelte'
  import { t } from './prefs.svelte'
  // `count` is how many rows can be ticked, `picked` how many are.
  let { count, picked, onchange }: { count: number; picked: number; onchange: (on: boolean) => void } = $props()
  const on = $derived(count > 0 && picked === count)
</script>

{#if count}
  <div class="all">
    <Check {on} mixed={!on && picked > 0} label={t('select.all')} onchange={() => onchange(!on)} />
    <button onclick={() => onchange(!on)}>{t('select.all')}</button>
  </div>
{/if}

<style>
  .all { flex: none; display: flex; align-items: center; gap: 14px; min-height: 44px; padding: 0 20px; border-bottom: 1px solid var(--edge); }
  button { padding: 0; border: 0; background: none; font-size: 14px; font-weight: 800; }
</style>
