<!--
  La page « Compétences » : tes méthodes, que le modèle et ses agents chargent, et tes agents.
-->
<script lang="ts">
  import { SousOnglets } from 'aria-interface';
  import AgentsPerso from '../composants/AgentsPerso.svelte';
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

{#if onglet === 'agents'}
  <AgentsPerso {signaler} />
{:else}
  <Competences {signaler} />
{/if}
