<!--
  La fenêtre d'Aria Atrium : le socle (Fenetre) apporte le menu latéral, le décor, la barre de titre, le bandeau
  de mise à jour, le Journal et les Paramètres ; l'appli donne son logo, ses pages, ses pastilles d'état, le motif
  de son fond animé et la liste de ses conversations, qui vit dans le menu latéral.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Fenetre, type Famille, type Pastille } from 'aria-interface';
  import logo from './logo.svg';
  import MenuConversations from './composants/MenuConversations.svelte';
  import { abreger } from './lib/abreger';
  import { motifCaps } from './lib/caps';
  import { auLancement as linuxAuLancement } from './lib/linux.svelte';
  import { modele } from './lib/modele.svelte';
  import { auLancement, moteurs } from './lib/moteurs.svelte';
  import { resume } from './lib/resume';
  import Artefacts from './pages/Artefacts.svelte';
  import Competences from './pages/Competences.svelte';
  import Conversations from './pages/Conversations.svelte';
  import Reglages from './pages/Reglages.svelte';

  const familles: Famille[] = [
    {
      titre: 'Travail',
      pages: [
        { id: 'conversations', titre: 'Conversations', pleine: true },
        { id: 'competences', titre: 'Compétences' },
        { id: 'artefacts', titre: 'Artefacts' },
        { id: 'reglages', titre: 'Réglages' },
      ],
    },
  ];

  const pastilles: Pastille[] = $derived([
    {
      nom: 'Modèle',
      detail: modele.enCours !== null ? 'chargement' : (modele.charge ? abreger(modele.charge.nom) : 'aucun'),
      ton: modele.enCours !== null || modele.charge ? 'actif' : 'repos',
    },
    { nom: 'Moteurs', ...resume(moteurs.etat, moteurs.installation !== null) },
  ]);

  onMount(() => {
    void auLancement();
    void linuxAuLancement();
  });
</script>

<Fenetre {logo} {familles} {pastilles} motif={motifCaps}>
  {#snippet menu(_page, outils)}
    <MenuConversations {outils} />
  {/snippet}
  {#snippet contenu(page, outils)}
    {#if page === 'conversations'}
      <Conversations identite={outils.identite} signaler={outils.signaler} />
    {:else if page === 'competences'}
      <Competences signaler={outils.signaler} />
    {:else if page === 'artefacts'}
      <Artefacts signaler={outils.signaler} />
    {:else if page === 'reglages'}
      <Reglages signaler={outils.signaler} />
    {/if}
  {/snippet}
</Fenetre>
