<!--
  La page de travail : la conversation et le panneau droit. La liste des conversations est dans le menu latéral.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { Bouton, Panneau, choisirDossier, choisirFichiers, ecouterFichiers, messageErreur, type Identite } from 'aria-interface';
  import { choisirDossierTravail, retirerDossierTravail, type Changement } from '../api';
  import Fil from '../composants/Fil.svelte';
  import Poignee from '../composants/Poignee.svelte';
  import VoletDroit from '../composants/VoletDroit.svelte';
  import { abreger } from '../lib/abreger';
  import { PLAN_VALIDE, nomDossier } from '../lib/agent';
  import { annulerCorrection, arreter, chat, envoyer, exporter, joindre, ouvrir } from '../lib/chat.svelte';
  import { propositions } from '../lib/competences';
  import { chargerCompetences, competences } from '../lib/competences.svelte';
  import { classer, conversations, nouvelle, relireListe } from '../lib/conversations.svelte';
  import { peutExporter } from '../lib/exporter';
  import { POIGNEE, VOLET, ajuster, borner, retenir } from '../lib/largeurs';
  import { duree, inserer } from '../lib/dictee';
  import { charger, lireListe, modele, relire } from '../lib/modele.svelte';
  import { vue } from '../lib/vue.svelte';
  import {
    annuler as annulerDictee,
    commencer as commencerDictee,
    dictee,
    lire as lireVoix,
    terminer as terminerDictee,
    voix,
  } from '../lib/voix.svelte';

  interface Props {
    identite: Identite | null;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { identite, signaler }: Props = $props();

  /** Sous cette largeur de page, le panneau droit se pose par-dessus la conversation. */
  const LARGEUR_ETROITE = 760;

  /** Sous cette hauteur de fenêtre, la saisie se resserre pour laisser le fil lisible. */
  const HAUTEUR_BASSE = 760;

  let largeur = $state(0);
  let hauteur = $state(0);
  const basse = $derived(hauteur > 0 && hauteur < HAUTEUR_BASSE);

  const courante = $derived(conversations.courante);
  const etroit = $derived(largeur > 0 && largeur < LARGEUR_ETROITE);
  const volet = $derived(etroit ? vue.voletEtroit : vue.voletLarge);

  /** La largeur du panneau droit quand il pousse la conversation ; `null` s'il est replié ou posé par-dessus. */
  const largeurVolet = $derived(ajuster(volet && !etroit ? vue.volet : null, largeur));
  const colonnes = $derived(`minmax(0, 1fr)${largeurVolet === null ? '' : ` ${POIGNEE}px ${largeurVolet}px`}`);

  function regler(valeur: number) {
    vue.volet = borner(valeur, VOLET);
    retenir('largeur-volet', vue.volet, localStorage);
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
  /** Valider le plan éteint « Plan d'abord » puis envoie l'accord : le modèle agit. */
  async function validerPlan() {
    const id = courante?.id;
    if (id === undefined || !pret || chat.enCours !== null) return;
    await classer(signaler, id, { action: 'plan', valeur: false });
    if (conversations.liste.find((c) => c.id === id)?.planDAbord !== false) return;
    void envoyer(id, PLAN_VALIDE);
    setTimeout(() => void relireListe(signaler), 300);
  }

  /** Refuser ne change rien : on dit au modèle quoi changer, toujours en « Plan d'abord ». */
  function refuserPlan() {
    chat.saisie = 'Change le plan : ';
    zone?.focus();
  }

  async function demander() {
    const texte = chat.saisie.trim();
    if ((!texte && chat.joints.length === 0) || !pret || chat.enCours !== null) return;
    if (!courante) await nouvelle(signaler);
    if (!courante) return;
    const correction = chat.correction;
    chat.saisie = '';
    chat.correction = null;
    const envoi = envoyer(courante.id, texte, correction === null ? 'nouveau' : 'corriger', correction ?? undefined);
    // Le titre est posé avant la réponse : la liste est relue sans attendre la fin.
    setTimeout(() => void relireListe(signaler), 300);
    if (!(await envoi) && chat.saisie === '') {
      chat.saisie = texte;
      chat.correction = correction;
    }
    await relireListe(signaler);
  }

  async function choisirTravail() {
    try {
      const chemin = await choisirDossier("Choisir le dossier de travail de l'agent");
      if (chemin === null) return;
      if (!courante) await nouvelle(signaler);
      if (courante) conversations.liste = await choisirDossierTravail(courante.id, chemin);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function choisirJoints() {
    try {
      joindre(await choisirFichiers({ titre: 'Joindre des images, des PDF ou des fichiers texte', plusieurs: true }));
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function retirerTravail() {
    if (!courante) return;
    try {
      conversations.liste = await retirerDossierTravail(courante.id);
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

  /** Le bouton « Dicter » se montre quand la dictée est installée et que son réglage n'est pas coupé. */
  const dictable = $derived(voix.etat?.installation.installee === true && voix.etat.actif);

  /** Un clic commence à écouter, le suivant termine : le texte arrive dans la saisie, à relire avant d'envoyer. */
  async function dicter() {
    if (dictee.phase === 'ecoute') {
      await finirDictee();
      return;
    }
    try {
      await commencerDictee(() => void finirDictee());
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function finirDictee() {
    try {
      const texte = await terminerDictee();
      if (texte.trim() === '') signaler("Je n'ai rien entendu.");
      else chat.saisie = inserer(chat.saisie, texte);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
    zone?.focus();
  }

  function basculer() {
    if (etroit) vue.voletEtroit = !vue.voletEtroit;
    else vue.voletLarge = !vue.voletLarge;
  }

  onMount(() => {
    const depot = ecouterFichiers('fichiers-deposes', joindre);
    chargerCompetences().catch((e: unknown) => signaler(messageErreur(e), true));
    void relire();
    void lireVoix();
    if (modele.liste.length === 0) void lireListe();
    return () => {
      // Quitter la page pendant une dictée referme le micro : il ne reste jamais ouvert derrière.
      annulerDictee();
      void depot.then((arreter) => arreter());
    };
  });

  /** Un réglage de la conversation affichée : l'erreur, s'il y en a une, va à la ligne d'état. */
  function reclasser(id: number, changement: Changement) {
    void classer(signaler, id, changement);
  }
</script>

<svelte:window bind:innerHeight={hauteur} />

<div class="travail" class:basse class:etroit style:grid-template-columns={colonnes} bind:clientWidth={largeur}>
  <section class="conversation" aria-label="Conversation">
    <header>
      <h1 title={courante?.titre}>{courante?.titre ?? 'Conversations'}</h1>
      <button
        type="button"
        class="bascule"
        disabled={!peutExporter(chat.messages, chat.enExport)}
        onclick={() => exporter(courante?.titre ?? '')}>Exporter</button
      >
      <button type="button" class="bascule" aria-pressed={volet} onclick={basculer}>Panneau</button>
    </header>
    {#if chat.avis}<p class="avis" role="status">{chat.avis}</p>{/if}

    <Fil reprendre={() => zone?.focus()} />

    {#if chat.accord && chat.accord.conversation !== chat.id}
      <p class="ailleurs" role="status">
        L'agent attend ton accord dans une autre conversation.
        <button type="button" class="bascule" onclick={() => (vue.choisie = chat.accord?.conversation ?? null)}>Y aller</button>
      </p>
    {/if}

    <Panneau titre="Ta demande" titreCache={basse} accentue={!(chat.accord && chat.accord.conversation === chat.id)}>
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
        rows={basse ? 2 : 3}
        bind:value={chat.saisie}
        onkeydown={clavier}
        placeholder={pret ? 'Écris ta demande, ou / pour une compétence' : 'Charge un modèle pour discuter'}
      ></textarea>
      {#if chat.correction !== null}
        <p class="correction">
          Tu corriges une question : elle et tout ce qui suit seront remplacés.
          <button type="button" class="action" onclick={annulerCorrection}>Annuler</button>
        </p>
      {/if}
      <div class="outils">
        <div class="joints">
          <button type="button" class="action" disabled={chat.enCours !== null} onclick={() => void choisirJoints()}>
            + Joindre
          </button>
          {#if dictable}
            <button
              type="button"
              class="action micro"
              class:ecoute={dictee.phase === 'ecoute'}
              aria-pressed={dictee.phase === 'ecoute'}
              disabled={dictee.phase === 'demarrage' || dictee.phase === 'transcription'}
              onclick={() => void dicter()}
            >
              {#if dictee.phase === 'ecoute'}
                Terminer ({duree(dictee.ecoute)})
              {:else if dictee.phase === 'demarrage'}
                Ouverture du micro…
              {:else if dictee.phase === 'transcription'}
                Transcription…
              {:else}
                Dicter
              {/if}
            </button>
            {#if dictee.phase === 'ecoute' || dictee.phase === 'demarrage'}
              <button type="button" class="action" onclick={annulerDictee}>Annuler</button>
            {/if}
            {#if dictee.phase === 'ecoute'}
              <span class="ecoute-etat" role="status">
                Je t'écoute{dictee.chargement ? ' (le modèle se charge)' : ''}…
              </span>
            {/if}
          {/if}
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
      </div>
      <div class="actions">
        <label class="modele">
          Modèle
          <select
            value={modele.enCours ?? modele.charge?.chemin ?? ''}
            disabled={modele.enCours !== null || chat.moteurOccupe || modele.liste.length === 0}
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
          {:else if modele.erreur || modele.erreurListe}
            {modele.erreur || modele.erreurListe}
          {/if}
        </span>
        <label class="plan-d-abord">
          <input
            type="checkbox"
            checked={courante?.planDAbord ?? false}
            disabled={!courante || chat.enCours !== null}
            onchange={(e) => {
              if (courante) reclasser(courante.id, { action: 'plan', valeur: e.currentTarget.checked });
            }}
          />
          Plan d'abord
        </label>
        <label class="plan-d-abord" title="Ni souvenirs, ni fiche « Toi » : rien n'est lu ni retenu">
          <input
            type="checkbox"
            checked={courante?.privee ?? false}
            disabled={!courante || chat.enCours !== null}
            onchange={(e) => {
              if (courante) reclasser(courante.id, { action: 'privee', valeur: e.currentTarget.checked });
            }}
          />
          Privée
        </label>
        {#if !pret && modele.enCours === null && modele.defaut}
          <Bouton petit onclick={() => void charger(modele.defaut?.chemin ?? '')}>
            Charger {abreger(modele.defaut.nom)}
          </Bouton>
        {/if}
        {#if chat.enCours}
          <!-- Tant qu'un accord attend, le bouton orange est le sien. -->
          <Bouton genre={chat.accord?.conversation === chat.id ? 'secondaire' : 'principal'} onclick={() => void arreter()}>Arrêter</Bouton>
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
    {#if largeurVolet !== null}
      <Poignee nom="du panneau" sens={-1} valeur={largeurVolet} changer={regler} remettre={() => regler(VOLET.defaut)} />
    {/if}
    <div class="a-droite">
      <VoletDroit
        {identite}
        {signaler}
        sansDemander={courante?.sansDemander ?? false}
        livrer={courante?.livrer ?? false}
        donner={(sansDemander, livrer) => {
          if (courante) reclasser(courante.id, { action: 'droits', sansDemander, livrer });
        }}
        travail={courante?.dossier ?? null}
        verification={courante?.verification ?? null}
        planDAbord={courante?.planDAbord ?? false}
        validerPlan={() => void validerPlan()}
        {refuserPlan}
        verifierAvec={async (commande) => {
          if (courante) await classer(signaler, courante.id, { action: 'verification', commande });
        }}
      />
    </div>
  {/if}
</div>

<style>
  /* La page de travail prend toute la zone (page « pleine » du socle), avec des marges plus serrées que les autres. */
  :global(main .page.pleine:has(> .travail)) {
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

  .ailleurs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    color: var(--orange);
    font-size: 13px;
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

  .plan-d-abord {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--texte-2);
    font-size: 13px;
  }

  .bascule:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .avis {
    margin: 0;
    color: var(--texte-2);
    font-size: 13px;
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

  /* Fenêtre basse : les pièces jointes et le dossier de travail partagent une ligne. */
  .basse .outils {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 18px;
  }

  .basse .conversation {
    gap: 8px;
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

  /* La dictée en cours : le bouton passe au rouge du thème, sans jamais compter sur la couleur seule (son texte change). */
  .micro.ecoute {
    border-color: var(--rouge);
    color: var(--rouge);
  }

  .ecoute-etat {
    color: var(--texte-2);
  }
</style>
