<!--
  Une image de la conversation : pièce jointe ou capture faite par le modèle. Un clic la montre en grand.
-->
<script lang="ts">
  import { messageErreur } from 'aria-interface';
  import { lireImage, type Piece } from '../api';

  let { conversation, piece }: { conversation: number; piece: Piece } = $props();

  let adresse = $state.raw('');
  let erreur = $state('');
  let grande = $state(false);

  $effect(() => {
    lireImage(conversation, piece.fichier)
      .then((lue) => (adresse = lue))
      .catch((e: unknown) => (erreur = messageErreur(e)));
  });
</script>

{#if adresse}
  <button type="button" class:grande aria-pressed={grande} onclick={() => (grande = !grande)}>
    <img src={adresse} alt={piece.nom} />
  </button>
{:else}
  <span>Image : {piece.nom}{erreur ? ` (${erreur})` : ''}</span>
{/if}

<style>
  button {
    max-width: 240px;
    padding: 0;
    border: 1px solid var(--ligne);
    background: var(--fond);
    cursor: zoom-in;
  }

  button.grande {
    max-width: 100%;
    cursor: zoom-out;
  }

  img {
    display: block;
    max-width: 100%;
    height: auto;
  }

  span {
    border: 1px solid var(--ligne);
    padding: 2px 8px;
    color: var(--texte-2);
    font-size: 12px;
  }
</style>
