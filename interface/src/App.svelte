<!--
  La fenêtre d'Aria Pilote : le socle (Fenetre) apporte le menu latéral, le décor, la barre de titre, le bandeau
  de mise à jour, le Journal et les Paramètres ; l'appli donne son logo, ses pages, ses pastilles d'état et le motif
  de son fond animé.
-->
<script lang="ts">
  import { Fenetre, type Famille, type Pastille } from 'aria-interface';
  import logo from './logo.svg';
  import { motifCaps } from './lib/caps';
  import Conversations from './pages/Conversations.svelte';

  const familles: Famille[] = [
    { titre: 'Travail', pages: [{ id: 'conversations', titre: 'Conversations', large: true }] },
  ];

  const pastilles: Pastille[] = [{ nom: 'Modèle', detail: 'aucun', ton: 'repos' }];
</script>

<Fenetre {logo} {familles} {pastilles} motif={motifCaps}>
  {#snippet contenu(page, outils)}
    {#if page === 'conversations'}
      <Conversations identite={outils.identite} signaler={outils.signaler} />
    {/if}
  {/snippet}
</Fenetre>
