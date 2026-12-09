<!--
  La page « Compétences » : tes méthodes, que le modèle et ses agents chargent.
-->
<script lang="ts">
  import Competences from '../composants/Competences.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();
</script>

<h1>Compétences</h1>

<Competences {signaler} />
