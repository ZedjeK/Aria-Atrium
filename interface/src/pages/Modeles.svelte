<!--
  La page « Modèles » : tes modèles, et les moteurs qui les font tourner.
-->
<script lang="ts">
  import { SousOnglets } from 'aria-interface';
  import MesModeles from '../composants/MesModeles.svelte';
  import Moteurs from '../composants/Moteurs.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const onglets = [
    { id: 'modeles', titre: 'Mes modèles' },
    { id: 'moteurs', titre: 'Moteurs' },
  ];
  let onglet = $state('modeles');
</script>

<h1>Modèles</h1>

<SousOnglets {onglets} bind:actif={onglet} />

{#if onglet === 'modeles'}
  <MesModeles {signaler} />
{:else}
  <Moteurs {signaler} />
{/if}
