<script lang="ts">
  import { onMount } from 'svelte'
  import Confirm from './Confirm.svelte'
  import { emptyTrash, trashInfo } from './backend'
  import { burst } from './fx'
  import { t } from './prefs.svelte'
  import { fill, size } from './scan.svelte'

  let { onemptied, small }: { onemptied?: () => void; small?: string } = $props()
  let trash = $state({ items: 0, bytes: 0 })
  let asking = $state(false)
  let busy = $state(false)
  let result = $state<{ freed: number; left: number } | null>(null)
  let button = $state<HTMLButtonElement>()
  const read = async () => { trash = await trashInfo().catch(() => ({ items: 0, bytes: 0 })) }
  onMount(read)

  async function empty() {
    asking = false
    busy = true
    const r = button?.getBoundingClientRect()
    try {
      const [freed, left] = await emptyTrash()
      result = { freed, left }
      if (r) burst(r.left + r.width / 2, r.top + r.height / 2, 60)
    } catch {
      result = { freed: 0, left: trash.items }
    }
    await read()
    busy = false
    onemptied?.()
  }
</script>

{#if result && !small}
  <p role="status">{fill('trash.done', { size: size(result.freed) })}{#if result.left} {fill('trash.left', { n: result.left })}{/if}</p>
{/if}
{#if trash.items || busy}
  <button bind:this={button} class={['btn', small ? 'small' : 'big']} disabled={busy} onclick={async () => { await read(); asking = trash.items > 0 }}>
    {busy ? t('trash.working') : (small ?? fill('trash.empty', { size: size(trash.bytes) }))}
  </button>
{/if}
{#if asking}
  <Confirm title={t('trash.title')} lines={[fill('trash.items', { n: trash.items, size: size(trash.bytes) }), t('trash.everything'), t('trash.forever')]}
    action={t('trash.go')} danger oncancel={() => (asking = false)} onconfirm={empty} />
{/if}

<style>
  .small { flex: none; min-height: 30px; padding: 0 12px; font-size: 13px; }
  p { margin: 0 0 8px; font-weight: 800; }
  .big { flex: none; min-height: 58px; padding: 0 20px; border-radius: 18px; font-size: 18px; font-weight: 900; background: #c94f44; border-color: #c94f44; color: #fff; white-space: normal; }
</style>
