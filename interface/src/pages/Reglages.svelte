<!--
  La page « Réglages » : tout ce qui règle le travail (modèles, moteurs, Linux, agent, instructions). Les réglages de
  l'appli elle-même restent dans les « Paramètres » du socle.
-->
<script lang="ts">
  import { SousOnglets } from 'aria-interface';
  import Decouvrir from '../composants/Decouvrir.svelte';
  import LinuxIsole from '../composants/LinuxIsole.svelte';
  import MesModeles from '../composants/MesModeles.svelte';
  import Moteurs from '../composants/Moteurs.svelte';
  import ReglagesAgent from '../composants/ReglagesAgent.svelte';
  import ReglagesChargement from '../composants/ReglagesChargement.svelte';
  import ReglagesReponses from '../composants/ReglagesReponses.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'modeles', titre: 'Modèles' },
    { id: 'decouvrir', titre: 'Découvrir' },
    { id: 'moteurs', titre: 'Moteurs' },
    { id: 'chargement', titre: 'Chargement' },
    { id: 'linux', titre: 'Linux isolé' },
    { id: 'agent', titre: 'Agent' },
    { id: 'instructions', titre: 'Instructions' },
  ];
  let onglet = $state('modeles');
</script>

<h1>Réglages</h1>

<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'modeles'}
  <MesModeles {signaler} />
{:else if onglet === 'decouvrir'}
  <Decouvrir {signaler} />
{:else if onglet === 'moteurs'}
  <Moteurs {signaler} />
{:else if onglet === 'chargement'}
  <ReglagesChargement {signaler} />
{:else if onglet === 'linux'}
  <LinuxIsole {signaler} />
{:else if onglet === 'agent'}
  <ReglagesAgent {signaler} />
{:else}
  <ReglagesReponses {signaler} />
{/if}
