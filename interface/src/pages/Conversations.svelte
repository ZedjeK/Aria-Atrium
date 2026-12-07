<!--
  La page de travail : la liste des conversations, la conversation, le panneau droit. Le chat n'est pas encore là :
  la saisie est grisée et le dit.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Bouton, Panneau, messageErreur, type Identite } from 'aria-interface';
  import { classerConversation, creerConversation, listerConversations, type Changement, type Conversation } from '../api';
  import ListeConversations from '../composants/ListeConversations.svelte';
  import VoletDroit from '../composants/VoletDroit.svelte';
  import { aMontrer } from '../lib/classement';
  import { modele } from '../lib/modele.svelte';
  import { vue } from '../lib/vue.svelte';

  interface Props {
    identite: Identite | null;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { identite, signaler }: Props = $props();

  /** Sous cette largeur de page, le panneau droit se pose par-dessus la conversation. */
  const LARGEUR_ETROITE = 920;

  let conversations = $state.raw<Conversation[]>([]);
  let largeur = $state(0);

  const courante = $derived(aMontrer(conversations, vue.choisie));
  const etroit = $derived(largeur > 0 && largeur < LARGEUR_ETROITE);
  const volet = $derived(etroit ? vue.voletEtroit : vue.voletLarge);

  function basculer() {
    if (etroit) vue.voletEtroit = !vue.voletEtroit;
    else vue.voletLarge = !vue.voletLarge;
  }

  onMount(() => {
    listerConversations()
      .then((lues) => (conversations = lues))
      .catch((e: unknown) => signaler(messageErreur(e), true));
  });

  async function nouvelle() {
    try {
      const creee = await creerConversation();
      conversations = [...conversations, creee];
      vue.choisie = creee.id;
      vue.recherche = '';
      vue.replies['sans'] = false;
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function classer(id: number, changement: Changement) {
    // La conversation affichée le reste, même si ce geste la change de place dans la liste.
    vue.choisie = courante?.id ?? null;
    try {
      conversations = await classerConversation(id, changement);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }
</script>

<div class="travail" class:etroit class:avec-volet={volet} bind:clientWidth={largeur}>
  <ListeConversations {conversations} choisie={courante?.id ?? null} {nouvelle} {classer} />

  <section class="conversation" aria-label="Conversation">
    <header>
      <h1 title={courante?.titre}>{courante?.titre ?? 'Conversations'}</h1>
      <button type="button" class="bascule" aria-pressed={volet} onclick={basculer}>Panneau</button>
    </header>

    <div class="fil">
      {#if courante}
        <p>Conversation vide.</p>
      {:else}
        <p>Aucune conversation ouverte : « Nouvelle » en crée une.</p>
      {/if}
    </div>

    <Panneau titre="Ta demande" accentue>
      <textarea aria-label="Ta demande" rows="2" disabled placeholder="Le chat arrive à la prochaine étape."></textarea>
      <div class="actions">
        <span>{modele.charge ? 'Modèle chargé ; le chat arrive ensuite.' : 'Aucun modèle chargé (page « Modèles »).'}</span>
        <Bouton genre="principal" desactive>Envoyer</Bouton>
      </div>
    </Panneau>
  </section>

  {#if volet}
    <div class="a-droite"><VoletDroit {identite} /></div>
  {/if}
</div>

<style>
  .travail {
    position: relative;
    display: grid;
    flex: 1;
    grid-template-columns: 230px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr);
    gap: 14px;
    min-height: 0;
  }

  .travail.avec-volet:not(.etroit) {
    grid-template-columns: 230px minmax(0, 1fr) 320px;
  }

  .travail.etroit {
    grid-template-columns: 200px minmax(0, 1fr);
  }

  .conversation {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
    min-height: 0;
  }

  header {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  /* Plus petit que le titre d'une page du socle, dont le style l'emporterait sur un sélecteur plus simple. */
  .conversation header h1 {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    font-size: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .bascule {
    padding: 4px 12px;
    border: 1px solid var(--ligne);
    background: var(--panneau);
    color: var(--texte-2);
    font: 600 11px var(--police);
    letter-spacing: 0.1em;
    text-transform: uppercase;
    cursor: pointer;
  }

  .bascule[aria-pressed='true'] {
    border-color: var(--cyan);
    color: var(--cyan);
  }

  .fil {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    color: var(--texte-2);
  }

  textarea {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
    resize: none;
  }

  textarea:disabled {
    opacity: 0.6;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 8px;
  }

  .actions span {
    margin-right: auto;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .a-droite {
    display: grid;
    min-height: 0;
  }

  /* Fenêtre étroite : le panneau se pose par-dessus la conversation, sans pousser rien. */
  .etroit .a-droite {
    position: absolute;
    top: 38px;
    right: 0;
    bottom: 0;
    z-index: 5;
    width: min(320px, 100%);
    box-shadow: -12px 0 24px color-mix(in srgb, var(--fond) 70%, transparent);
  }
</style>
