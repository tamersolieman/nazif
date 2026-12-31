<script lang="ts">
  import { apply, prefs, t, type Lang, type Look } from './prefs.svelte'
  const langs: [Lang, string][] = [['ar', 'العربية'], ['en', 'English']]
  const looks: Look[] = ['light', 'dark', 'system']
</script>

<div class="row">
  <span>{t('language')}</span>
  {#each langs as [id, name]}
    <button aria-pressed={prefs.lang === id} onclick={() => { prefs.lang = id; apply() }}>{name}</button>
  {/each}
</div>
<div class="row">
  <span>{t('look')}</span>
  {#each looks as id}
    <button aria-pressed={prefs.look === id} onclick={() => { prefs.look = id; apply() }}>{t(`look.${id}`)}</button>
  {/each}
</div>

<style>
  .row { display: flex; align-items: center; gap: 10px; min-height: 64px; }
  span { width: 72px; font-size: 14px; font-weight: 800; opacity: .75; }
  button { min-height: 40px; min-width: 96px; padding: 0 16px; border-radius: 999px; border: 1px solid var(--line2); background: transparent; font-weight: 800; }
  button[aria-pressed='true'] { background: var(--ac); border-color: var(--ac); color: var(--on); }
</style>
