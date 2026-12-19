<!--
  La page « Réglages » : tout ce qui règle le travail (modèles, moteurs, Linux, agent, extensions, instructions). Les réglages de
  l'appli elle-même restent dans les « Paramètres » du socle.
-->
<script lang="ts">
  import { SousOnglets } from 'aria-interface';
  import Decouvrir from '../composants/Decouvrir.svelte';
  import Extensions from '../composants/Extensions.svelte';
  import Instructions from '../composants/Instructions.svelte';
  import LinuxIsole from '../composants/LinuxIsole.svelte';
  import MesModeles from '../composants/MesModeles.svelte';
  import Moteurs from '../composants/Moteurs.svelte';
  import ReglagesAgent from '../composants/ReglagesAgent.svelte';
  import ServeurLocal from '../composants/ServeurLocal.svelte';
  import Souvenirs from '../composants/Souvenirs.svelte';
  import Voix from '../composants/Voix.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'modeles', titre: 'Modèles' },
    { id: 'decouvrir', titre: 'Découvrir' },
    { id: 'moteurs', titre: 'Moteurs' },
    { id: 'linux', titre: 'Linux isolé' },
    { id: 'agent', titre: 'Agent' },
    { id: 'extensions', titre: 'Extensions' },
    { id: 'instructions', titre: 'Instructions' },
    { id: 'souvenirs', titre: 'Souvenirs' },
    { id: 'voix', titre: 'Voix' },
    { id: 'serveur', titre: 'Serveur local' },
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
{:else if onglet === 'linux'}
  <LinuxIsole {signaler} />
{:else if onglet === 'agent'}
  <ReglagesAgent {signaler} />
{:else if onglet === 'extensions'}
  <Extensions {signaler} />
{:else if onglet === 'instructions'}
  <Instructions {signaler} />
{:else if onglet === 'voix'}
  <Voix {signaler} />
{:else if onglet === 'serveur'}
  <ServeurLocal {signaler} />
{:else}
  <Souvenirs {signaler} />
{/if}
