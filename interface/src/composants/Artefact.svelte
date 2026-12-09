<!--
  Un artefact dans son cadre isolé : ses scripts tournent, sans accès à l'appli ni à tes fichiers, et sans requête
  réseau. `allow-same-origin` n'est jamais ajouté : il redonnerait au cadre une origine.
-->
<script lang="ts">
  import { convertFileSrc } from '@tauri-apps/api/core';
  import type { Artefact } from '../api';

  let { artefact }: { artefact: Artefact } = $props();

  // La date change quand la page est refaite : le cadre la recharge.
  const adresse = $derived(`${convertFileSrc(artefact.chemin)}?v=${artefact.date}`);
</script>

<iframe title={artefact.titre} src={adresse} sandbox="allow-scripts" referrerpolicy="no-referrer"></iframe>

<style>
  iframe {
    flex: 1;
    width: 100%;
    min-height: 320px;
    border: 1px solid var(--ligne);
    /* La page du modèle choisit ses couleurs ; sans cela, son texte noir serait illisible sur la nuit de l'appli. */
    background: white;
  }
</style>
