<!--
  La page « Réglages » : ceux du travail (modèles, réponses). Les réglages de l'appli elle-même restent dans les
  « Paramètres » du socle.
-->
<script lang="ts">
  import { SousOnglets } from 'aria-interface';
  import ReglagesAgent from '../composants/ReglagesAgent.svelte';
  import ReglagesChargement from '../composants/ReglagesChargement.svelte';
  import ReglagesReponses from '../composants/ReglagesReponses.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'chargement', titre: 'Chargement' },
    { id: 'reponses', titre: 'Réponses' },
    { id: 'agent', titre: 'Agent' },
  ];
  let onglet = $state('chargement');
</script>

<h1>Réglages</h1>

<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'chargement'}
  <ReglagesChargement {signaler} />
{:else if onglet === 'reponses'}
  <ReglagesReponses {signaler} />
{:else}
  <ReglagesAgent {signaler} />
{/if}
