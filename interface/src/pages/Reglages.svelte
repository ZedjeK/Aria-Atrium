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
  ];
  let onglet = $state('modeles');
</script>

<h1>Réglages</h1>

<div class="sous-onglets">
  <SousOnglets {onglets} bind:actif={onglet} />
</div>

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
{:else}
  <Instructions {signaler} />
{/if}

<style>
  /* Un libellé sur deux lignes étire tous les onglets, et leur fond de bordure déborde en haut et en bas : chacun tient
     sur une ligne, et la rangée passe à la suivante quand la place manque. */
  .sous-onglets :global(.onglets) {
    flex-wrap: wrap;
  }

  .sous-onglets :global(.onglet span) {
    padding: 9px 16px 11px 12px;
    white-space: nowrap;
  }
</style>
