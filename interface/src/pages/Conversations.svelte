<!--
  La page de travail : la liste des conversations, la conversation, le panneau droit.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Bouton, Panneau, messageErreur, type Identite } from 'aria-interface';
  import { classerConversation, creerConversation, listerConversations, type Changement, type Conversation } from '../api';
  import Fil from '../composants/Fil.svelte';
  import ListeConversations from '../composants/ListeConversations.svelte';
  import VoletDroit from '../composants/VoletDroit.svelte';
  import { abreger } from '../lib/abreger';
  import { arreter, chargerPresets, chat, envoyer, ouvrir } from '../lib/chat.svelte';
  import { aMontrer } from '../lib/classement';
  import { charger, chercherDefaut, modele, relire } from '../lib/modele.svelte';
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

  let saisie = $state('');
  const pret = $derived(modele.charge?.pret === true);

  $effect(() => void ouvrir(courante?.id ?? null));

  /** Les listes se relisent après une réponse : une conversation neuve a pris son titre. */
  async function demander() {
    const texte = saisie.trim();
    if (!texte || !pret || chat.enCours !== null) return;
    if (!courante) await nouvelle();
    if (!courante) return;
    saisie = '';
    const envoi = envoyer(courante.id, texte);
    // Le titre est posé avant la réponse : la liste est relue sans attendre la fin.
    setTimeout(() => void relireListe(), 300);
    if (!(await envoi) && saisie === '') saisie = texte;
    await relireListe();
  }

  async function relireListe() {
    try {
      conversations = await listerConversations();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  function clavier(evenement: KeyboardEvent) {
    // Entrée envoie, Maj+Entrée va à la ligne ; pendant la composition d'un accent, la touche reste au système.
    if (evenement.key !== 'Enter' || evenement.shiftKey || evenement.isComposing) return;
    evenement.preventDefault();
    void demander();
  }

  function basculer() {
    if (etroit) vue.voletEtroit = !vue.voletEtroit;
    else vue.voletLarge = !vue.voletLarge;
  }

  onMount(() => {
    void chargerPresets();
    void relire().then(() => (modele.charge ? undefined : chercherDefaut()));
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

    <Fil />

    <Panneau titre="Ta demande" accentue>
      <textarea
        aria-label="Ta demande"
        rows="3"
        bind:value={saisie}
        onkeydown={clavier}
        placeholder={pret ? 'Écris ta demande, Entrée pour envoyer' : 'Charge un modèle pour discuter'}
      ></textarea>
      <div class="actions">
        <span>
          {#if pret}
            {modele.charge?.nom}
          {:else if modele.enCours !== null}
            Chargement du modèle…
          {:else}
            Aucun modèle chargé{modele.defaut ? '.' : ' (page « Modèles »).'}
          {/if}
        </span>
        {#if !pret && modele.enCours === null && modele.defaut}
          <Bouton petit onclick={() => void charger(modele.defaut?.chemin ?? '')}>
            Charger {abreger(modele.defaut.nom)}
          </Bouton>
        {/if}
        <label>
          Preset
          <select bind:value={chat.preset}>
            {#each chat.presets as preset (preset.id)}
              <option value={preset.id}>{preset.nom}</option>
            {/each}
          </select>
        </label>
        {#if chat.enCours}
          <Bouton genre="principal" onclick={() => void arreter()}>Arrêter</Bouton>
        {:else}
          <Bouton genre="principal" desactive={!pret || !saisie.trim()} onclick={() => void demander()}>Envoyer</Bouton>
        {/if}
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

  textarea {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
    resize: none;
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
    min-width: 0;
    margin-right: auto;
    color: var(--texte-2);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }

  label {
    display: flex;
    align-items: center;
    gap: 8px;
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
