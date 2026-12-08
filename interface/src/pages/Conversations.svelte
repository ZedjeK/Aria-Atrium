<!--
  La page de travail : la liste des conversations, la conversation, le panneau droit.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Bouton, Panneau, choisirDossier, choisirFichiers, ecouterFichiers, messageErreur, type Identite } from 'aria-interface';
  import {
    changerSection,
    choisirDossierTravail,
    classerConversation,
    creerConversation,
    listerConversations,
    listerSections,
    supprimerConversation,
    retirerDossierTravail,
    type Changement,
    type ChangementSection,
    type Conversation,
  } from '../api';
  import Fil from '../composants/Fil.svelte';
  import ListeConversations from '../composants/ListeConversations.svelte';
  import Poignee from '../composants/Poignee.svelte';
  import VoletDroit from '../composants/VoletDroit.svelte';
  import { abreger } from '../lib/abreger';
  import { carteDe, cartes, chargerCartes } from '../lib/cartes.svelte';
  import { nomDossier } from '../lib/agent';
  import { annulerCorrection, arreter, chargerPresets, chat, envoyer, joindre, ouvrir } from '../lib/chat.svelte';
  import { aMontrer } from '../lib/classement';
  import { propositions } from '../lib/competences';
  import { chargerCompetences, competences } from '../lib/competences.svelte';
  import { LISTE, POIGNEE, VOLET, ajuster, borner, retenir } from '../lib/largeurs';
  import { charger, lireListe, modele, relire } from '../lib/modele.svelte';
  import { vue } from '../lib/vue.svelte';

  interface Props {
    identite: Identite | null;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { identite, signaler }: Props = $props();

  /** Sous cette largeur de page, le panneau droit se pose par-dessus la conversation. */
  const LARGEUR_ETROITE = 920;

  let conversations = $state.raw<Conversation[]>([]);
  let sectionsCreees = $state.raw<string[]>([]);
  let largeur = $state(0);

  const courante = $derived(aMontrer(conversations, vue.choisie));
  const carte = $derived(carteDe(courante?.agent));
  const etroit = $derived(largeur > 0 && largeur < LARGEUR_ETROITE);
  const volet = $derived(etroit ? vue.voletEtroit : vue.voletLarge);

  const affichees = $derived(ajuster(vue.liste, volet && !etroit ? vue.volet : null, largeur));
  const colonnes = $derived(
    `${affichees.liste}px ${POIGNEE}px minmax(0, 1fr)` +
      (affichees.volet === null ? '' : ` ${POIGNEE}px ${affichees.volet}px`),
  );

  function regler(cote: 'liste' | 'volet', valeur: number) {
    vue[cote] = borner(valeur, cote === 'liste' ? LISTE : VOLET);
    retenir(`largeur-${cote}`, vue[cote], localStorage);
  }

  const pret = $derived(modele.charge?.pret === true);
  const proposees = $derived(propositions(chat.saisie, competences.liste));
  let zone = $state<HTMLTextAreaElement | null>(null);

  function choisir(nom: string) {
    chat.saisie = `/${nom} `;
    zone?.focus();
  }

  $effect(() => void ouvrir(courante?.id ?? null));

  /** Les listes se relisent après une réponse : une conversation neuve a pris son titre. */
  async function demander() {
    const texte = chat.saisie.trim();
    if ((!texte && chat.joints.length === 0) || !pret || chat.enCours !== null) return;
    if (!courante) await nouvelle();
    if (!courante) return;
    const correction = chat.correction;
    chat.saisie = '';
    chat.correction = false;
    const envoi = envoyer(courante.id, texte, correction ? 'corriger' : 'nouveau');
    // Le titre est posé avant la réponse : la liste est relue sans attendre la fin.
    setTimeout(() => void relireListe(), 300);
    if (!(await envoi) && chat.saisie === '') {
      chat.saisie = texte;
      chat.correction = correction;
    }
    await relireListe();
  }

  async function relireListe() {
    try {
      conversations = await listerConversations();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function choisirTravail() {
    try {
      const chemin = await choisirDossier("Choisir le dossier de travail de l'agent");
      if (chemin === null) return;
      if (!courante) await nouvelle();
      if (courante) conversations = await choisirDossierTravail(courante.id, chemin);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function choisirAgent(nom: string) {
    if (!courante) await nouvelle();
    if (courante) await classer(courante.id, { action: 'agent', nom });
  }

  async function choisirJoints() {
    try {
      joindre(await choisirFichiers({ titre: 'Joindre des images ou des fichiers texte', plusieurs: true }));
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function retirerTravail() {
    if (!courante) return;
    try {
      conversations = await retirerDossierTravail(courante.id);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  function clavier(evenement: KeyboardEvent) {
    // Tab complète la première compétence proposée.
    const premiere = proposees[0];
    if (evenement.key === 'Tab' && !evenement.shiftKey && premiere) {
      evenement.preventDefault();
      choisir(premiere.nom);
      return;
    }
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
    const depot = ecouterFichiers('fichiers-deposes', joindre);
    void chargerPresets();
    chargerCartes().catch((e: unknown) => signaler(messageErreur(e), true));
    chargerCompetences().catch((e: unknown) => signaler(messageErreur(e), true));
    void relire();
    if (modele.liste.length === 0) void lireListe();
    listerConversations()
      .then(async (lues) => {
        conversations = lues;
        sectionsCreees = await listerSections();
      })
      .catch((e: unknown) => signaler(messageErreur(e), true));
    return () => void depot.then((arreter) => arreter());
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

  async function gererSection(changement: ChangementSection) {
    try {
      sectionsCreees = await changerSection(changement);
      await relireListe();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function supprimer(id: number) {
    try {
      conversations = await supprimerConversation(id);
      if (vue.choisie === id) vue.choisie = null;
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

<div class="travail" class:etroit style:grid-template-columns={colonnes} bind:clientWidth={largeur}>
  <ListeConversations
    {conversations}
    choisie={courante?.id ?? null}
    {nouvelle}
    {classer}
    creees={sectionsCreees}
    gererSection={(c) => void gererSection(c)}
    supprimer={(id) => void supprimer(id)}
  />
  <Poignee
    nom="de la liste"
    sens={1}
    valeur={affichees.liste}
    changer={(v) => regler('liste', v)}
    remettre={() => regler('liste', LISTE.defaut)}
  />

  <section class="conversation" aria-label="Conversation">
    <header>
      <h1 title={courante?.titre}>{courante?.titre ?? 'Conversations'}</h1>
      <button type="button" class="bascule" aria-pressed={volet} onclick={basculer}>Panneau</button>
    </header>

    <Fil />

    <Panneau titre="Ta demande" accentue={!chat.accord}>
      {#if proposees.length > 0}
        <ul class="competences" aria-label="Compétences">
          {#each proposees as c (c.nom)}
            <li>
              <button type="button" onclick={() => choisir(c.nom)}>
                <span class="code">/{c.nom}</span>
                <span>{c.description}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <textarea
        bind:this={zone}
        aria-label="Ta demande"
        rows="3"
        bind:value={chat.saisie}
        onkeydown={clavier}
        placeholder={pret ? 'Écris ta demande, ou / pour une compétence' : 'Charge un modèle pour discuter'}
      ></textarea>
      {#if chat.correction}
        <p class="correction">
          Tu corriges ta dernière question : elle et sa réponse seront remplacées.
          <button type="button" class="action" onclick={annulerCorrection}>Annuler</button>
        </p>
      {/if}
      <div class="joints">
        <button type="button" class="action" disabled={chat.enCours !== null} onclick={() => void choisirJoints()}>
          + Joindre
        </button>
        {#each chat.joints as chemin (chemin)}
          <span class="joint" title={chemin}>
            {nomDossier(chemin)}
            <button
              type="button"
              aria-label={`Retirer ${nomDossier(chemin)}`}
              onclick={() => (chat.joints = chat.joints.filter((c) => c !== chemin))}>×</button
            >
          </span>
        {/each}
      </div>
      <div class="travail-de">
        {#if courante?.dossier}
          <span class="code" title={courante.dossier}>Dossier : {nomDossier(courante.dossier)}</span>
          <button type="button" class="action" disabled={chat.enCours !== null} onclick={() => void choisirTravail()}>Changer</button>
          <button type="button" class="action" disabled={chat.enCours !== null} onclick={() => void retirerTravail()}>Retirer</button>
        {:else}
          <button type="button" class="action" disabled={chat.enCours !== null} onclick={() => void choisirTravail()}>
            + Dossier de travail (agent)
          </button>
        {/if}
      </div>
      <div class="agent">
        <label>
          Agent
          <select
            value={carte?.nom ?? ''}
            disabled={chat.enCours !== null}
            title={carte?.description}
            onchange={(e) => void choisirAgent(e.currentTarget.value)}
          >
            {#each cartes.liste as c (c.nom)}
              <option value={c.nom}>{c.nom}</option>
            {/each}
          </select>
        </label>
        <button
          type="button"
          class="bascule"
          aria-pressed={chat.plan}
          disabled={chat.enCours !== null}
          onclick={() => (chat.plan = !chat.plan)}
        >
          Plan d'abord
        </button>
        {#if chat.plan}
          <span>Il lit et propose son plan, sans rien changer.</span>
        {/if}
      </div>
      <div class="actions">
        <label class="modele">
          Modèle
          <select
            value={modele.enCours ?? modele.charge?.chemin ?? ''}
            disabled={modele.enCours !== null || chat.enCours !== null || modele.liste.length === 0}
            onchange={(e) => void charger(e.currentTarget.value)}
          >
            <option value="" disabled>{modele.liste.length ? 'Choisir un modèle…' : 'Aucun modèle trouvé'}</option>
            {#each modele.liste as choix (choix.chemin)}
              <option value={choix.chemin} disabled={choix.probleme !== null}>{choix.nom}</option>
            {/each}
          </select>
        </label>
        <span>
          {#if modele.enCours !== null}
            Chargement…
          {:else if modele.erreur}
            {modele.erreur}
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
          <!-- Tant qu'un accord attend, le bouton orange est le sien. -->
          <Bouton genre={chat.accord ? 'secondaire' : 'principal'} onclick={() => void arreter()}>Arrêter</Bouton>
        {:else}
          <Bouton
            genre="principal"
            desactive={!pret || (!chat.saisie.trim() && chat.joints.length === 0)}
            onclick={() => void demander()}
          >
            Envoyer
          </Bouton>
        {/if}
      </div>
    </Panneau>
  </section>

  {#if volet}
    {#if affichees.volet !== null}
      <Poignee
        nom="du panneau"
        sens={-1}
        valeur={affichees.volet}
        changer={(v) => regler('volet', v)}
        remettre={() => regler('volet', VOLET.defaut)}
      />
    {/if}
    <div class="a-droite">
      <VoletDroit
        {identite}
        {signaler}
        {carte}
        travail={courante?.dossier ?? null}
        verification={courante?.verification ?? null}
        verifierAvec={(commande) => {
          if (courante) void classer(courante.id, { action: 'verification', commande });
        }}
      />
    </div>
  {/if}
</div>

<style>
  /* La page de travail prend toute la fenêtre, au-delà des 1760 px d'une page large du socle (docs\FICHE.md). */
  :global(main .page.large:has(> .travail)) {
    max-width: none;
    padding: 10px 14px 6px;
  }

  .travail {
    position: relative;
    display: grid;
    flex: 1;
    grid-template-rows: minmax(0, 1fr);
    min-height: 0;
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

  .competences {
    max-height: 22vh;
    margin: 0 0 6px;
    overflow: auto;
    padding: 0;
    border: 1px solid var(--ligne);
    list-style: none;
  }

  .competences button {
    display: flex;
    gap: 10px;
    width: 100%;
    padding: 5px 10px;
    border: 0;
    background: var(--fond);
    color: var(--texte-2);
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
  }

  .competences button:hover,
  .competences button:focus-visible {
    background: var(--panneau);
    color: var(--texte);
  }

  .competences .code {
    color: var(--cyan);
    white-space: nowrap;
  }

  .agent {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .joints {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    font-size: 12.5px;
  }

  .joint {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: 1px solid var(--ligne);
    padding: 2px 4px 2px 8px;
    color: var(--texte-2);
  }

  .joint button {
    border: 0;
    background: none;
    color: var(--texte-2);
    cursor: pointer;
  }

  .travail-de {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 6px;
    color: var(--cyan);
    font-size: 12.5px;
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

  .modele {
    min-width: 0;
  }

  .modele select {
    max-width: 320px;
    text-overflow: ellipsis;
  }

  .correction {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 8px 0 0;
    color: var(--ambre);
    font-size: 12.5px;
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
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  /* Fenêtre étroite : le panneau se pose par-dessus la conversation, sans pousser rien. */
  .etroit .a-droite {
    position: absolute;
    top: 38px;
    right: 0;
    bottom: 0;
    z-index: 5;
    width: min(330px, 100%);
    box-shadow: -12px 0 24px color-mix(in srgb, var(--fond) 70%, transparent);
  }
</style>
