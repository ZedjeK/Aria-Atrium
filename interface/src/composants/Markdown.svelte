<!-- Une réponse en Markdown, affichée sans injecter de HTML. -->
<script lang="ts">
  import { decouper } from '../lib/markdown';
  import Blocs from './Blocs.svelte';

  let { texte }: { texte: string } = $props();

  const blocs = $derived(decouper(texte));
</script>

<div class="markdown">
  <Blocs {blocs} />
</div>

<style>
  .markdown {
    user-select: text;
    overflow-wrap: anywhere;
  }
</style>
