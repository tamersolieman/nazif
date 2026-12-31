<script lang="ts">
  import { onMount } from 'svelte'
  import changes from '../changelog.json'
  import { version } from '../../package.json'
  import { appUpdate, openAppUpdate } from './backend'
  import { prefs, t } from './prefs.svelte'
  import { fill, isolate } from './scan.svelte'

  let newer = $state<string | null>(null)
  let open = $state(false)
  onMount(() => {
    const look = async () => (newer = await appUpdate())
    look()
    const timer = setInterval(look, 6 * 36e5)
    return () => clearInterval(timer)
  })
  const show = (node: HTMLDialogElement) => node.showModal()
</script>

<footer>
  <span>{t('app.name')} · {fill('version.label', { v: isolate(version) })}</span>
  <button class="link" onclick={() => (open = true)}>{t('version.news')}</button>
  {#if newer}
    <span class="ready" role="status"><i aria-hidden="true"></i>{fill('version.ready', { v: isolate(newer) })}
      <button onclick={openAppUpdate}>{t('version.get')}</button></span>
  {/if}
</footer>

{#if open}
  <dialog {@attach show} class="in" aria-label={t('version.news')} oncancel={(e) => { e.preventDefault(); open = false }}>
    <h3>{t('version.news')}</h3>
    <div class="notes">
      {#each changes as release}
        <h4>{fill('version.label', { v: isolate(release.version) })} <small dir="ltr">{release.date}</small></h4>
        <ul>{#each release[prefs.lang] as line}<li>{line}</li>{/each}</ul>
      {/each}
    </div>
    <button class="pill solid" onclick={() => (open = false)}>{t('version.close')}</button>
  </dialog>
{/if}

<style>
  footer { position: absolute; left: 0; right: 0; bottom: 0; height: 34px; display: flex; align-items: center; justify-content: center; gap: 16px; z-index: 3; border-top: 1px solid var(--hair); background: var(--glass); font-size: 13px; color: var(--tx2); }
  .link { padding: 0; border: 0; background: none; font-weight: 800; color: var(--tx); text-decoration: underline; }
  .ready { display: inline-flex; align-items: center; gap: 8px; font-weight: 800; color: var(--tx); }
  .ready i { width: 10px; height: 10px; border-radius: 50%; background: #f0b45a; }
  .ready button { height: 24px; padding: 0 14px; border: 0; border-radius: 99px; background: var(--btn); color: var(--btnTx); font-weight: 800; }
  dialog { width: 520px; padding: 24px; border: 1px solid var(--edge); border-radius: 24px; background: color-mix(in srgb, var(--c0) 80%, #8890a8); color: var(--tx); box-shadow: 0 30px 80px rgba(0, 0, 0, .45); }
  :global([data-theme='light']) dialog { background: #fff; }
  dialog::backdrop { background: rgba(8, 10, 20, .55); }
  h3 { margin: 0 0 6px; font-size: 22px; font-weight: 900; }
  h4 { margin: 12px 0 4px; font-size: 16px; font-weight: 900; }
  h4 small { font-weight: 500; color: var(--tx3); }
  ul { margin: 0; padding-inline-start: 20px; color: var(--tx2); }
  .notes { max-height: 360px; overflow: auto; margin-bottom: 16px; }
  .pill { display: flex; margin-inline-start: auto; }
</style>
