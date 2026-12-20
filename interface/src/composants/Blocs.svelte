<!-- Les blocs d'un Markdown découpé ; une citation reprend les mêmes à l'intérieur. -->
<script lang="ts">
  import type { Bloc } from '../lib/markdown';
  import Blocs from './Blocs.svelte';
  import Copier from './Copier.svelte';
  import Passages from './Passages.svelte';

  let { blocs }: { blocs: Bloc[] } = $props();
</script>

<!-- Les blocs n'ont pas d'identité propre : ils ne font que s'allonger, dans l'ordre, pendant la réponse. -->
{#each blocs as bloc, i (i)}
  {#if bloc.genre === 'code'}
    <figure>
      <figcaption>
        <span>{bloc.langue || 'code'}</span>
        <Copier texte={bloc.texte} nom="le bloc de code" />
      </figcaption>
      <pre><code>{bloc.texte}</code></pre>
    </figure>
  {:else if bloc.genre === 'titre'}
    <h4><Passages passages={bloc.passages} /></h4>
  {:else if bloc.genre === 'liste'}
    <svelte:element this={bloc.ordonnee ? 'ol' : 'ul'} start={bloc.ordonnee && bloc.debut !== 1 ? bloc.debut : undefined}>
      {#each bloc.elements as element, j (j)}
        <li><Passages passages={element} /></li>
      {/each}
    </svelte:element>
  {:else if bloc.genre === 'citation'}
    <blockquote><Blocs blocs={bloc.blocs} /></blockquote>
  {:else if bloc.genre === 'tableau'}
    <div class="defilant">
      <table>
        <thead>
          <tr>
            {#each bloc.entete as cellule, j (j)}<th><Passages passages={cellule} /></th>{/each}
          </tr>
        </thead>
        <tbody>
          {#each bloc.lignes as ligne, k (k)}
            <tr>
              {#each ligne as cellule, j (j)}<td><Passages passages={cellule} /></td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <p><Passages passages={bloc.passages} /></p>
  {/if}
{/each}

<style>
  p {
    margin: 0 0 10px;
    white-space: pre-wrap;
  }

  h4 {
    margin: 12px 0 6px;
    color: var(--cyan);
    font-size: 15px;
  }

  ul,
  ol {
    margin: 0 0 10px;
    padding-left: 22px;
  }

  blockquote {
    margin: 0 0 10px;
    padding-left: 12px;
    border-left: 2px solid var(--bleu);
    color: var(--texte-2);
  }

  figure {
    margin: 0 0 10px;
    border: 1px solid var(--ligne);
    background: var(--fond);
    color: var(--texte);
  }

  figcaption {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 2px 4px 2px 10px;
    border-bottom: 1px solid var(--ligne);
    color: var(--texte-2);
    font-size: 11px;
  }

  pre {
    margin: 0;
    overflow-x: auto;
    padding: 10px;
    font-size: 12.5px;
  }

  .defilant {
    margin: 0 0 10px;
    overflow-x: auto;
  }

  table {
    border-collapse: collapse;
    font-size: 13px;
  }

  th,
  td {
    padding: 5px 10px;
    border: 1px solid var(--ligne);
    text-align: left;
    vertical-align: top;
  }

  th {
    color: var(--cyan);
  }
</style>
