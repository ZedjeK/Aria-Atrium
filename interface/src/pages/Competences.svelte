<!--
  La page « Compétences » : les méthodes (compétences) et les agents (cartes).
-->
<script lang="ts">
  import { SousOnglets } from 'aria-interface';
  import Cartes from '../composants/Cartes.svelte';
  import Competences from '../composants/Competences.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'competences', titre: 'Compétences' },
    { id: 'agents', titre: 'Agents' },
  ];
  let onglet = $state('competences');
</script>

<h1>Compétences</h1>

<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'competences'}
  <Competences {signaler} />
{:else}
  <Cartes {signaler} />
{/if}
