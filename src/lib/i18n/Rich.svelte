<!--
  A message with markup (`<code>`, `<b>`, `<em>`, `<kbd>`), e.g. `<Rich k="settings.cliHint" p={{ name }} />`.
  Parameters are always shown as plain text.
-->
<script lang="ts">
  import { tRich, type Key, type Params } from './index'

  let { k, p }: { k: Key; p?: Params } = $props()
  const parts = $derived(tRich(k, p))
</script>

{#each parts as s, i (i)}{#if s.tag === 'code'}<code>{s.text}</code>{:else if s.tag === 'b'}<b>{s.text}</b>{:else if s.tag === 'em'}<em>
      {s.text}
    </em>{:else if s.tag === 'kbd'}<kbd>{s.text}</kbd>{:else}{s.text}{/if}{/each}
