<script lang="ts">
  import { draw, type Kind } from './art'
  let { kind }: { kind: Kind } = $props()
  const svg = $derived(draw(kind))
</script>

<!-- Our own fixed drawings, never anything read from disk. -->
<span class="obj" aria-hidden="true">{@html svg}</span>
