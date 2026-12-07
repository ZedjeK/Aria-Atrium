<!-- Les passages d'une ligne de Markdown, toujours comme du texte. -->
<script lang="ts">
  import type { Passage } from '../lib/markdown';

  let { passages }: { passages: Passage[] } = $props();
</script>

{#each passages as passage, i (i)}
  {#if passage.genre === 'code'}<code>{passage.texte}</code>
  {:else if passage.genre === 'gras'}<strong>{passage.texte}</strong>
  {:else if passage.genre === 'italique'}<em>{passage.texte}</em>
  {:else}{passage.texte}{/if}
{/each}
