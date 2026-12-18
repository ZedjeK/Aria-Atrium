<!--
  Le fil d'une conversation. Il suit la réponse tant qu'on est en bas ; remonter pour relire l'arrête.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { annulerSouvenir, chat, corriger, rembobiner, regenerer } from '../lib/chat.svelte';
  import { phraseSouvenir } from '../lib/souvenirs';
  import { demandeAvant, derniereDemande, ecritDesFichiers, finDeTour, pendant } from '../lib/fil';
  import { modele } from '../lib/modele.svelte';
  import { arreter, lecture, lecturePossible, lireReponse, preparerLecture } from '../lib/lecture.svelte';
  import { mention } from '../lib/reponses';
  import { gesteEnCours, missionDe, resumeAppel } from '../lib/agent';
  import Accord from './Accord.svelte';
  import Copier from './Copier.svelte';
  import Markdown from './Markdown.svelte';
  import Vignette from './Vignette.svelte';

  /** `reprendre` rend la main à la saisie quand le geste retire le bouton qui avait le focus. */
  let { reprendre }: { reprendre: () => void } = $props();

  let zone = $state<HTMLDivElement | null>(null);
  let enBas = true;
  /** Le geste qui attend un second clic parce qu'il retire des messages. */
  let arme = $state('');
  /** La case « Défaire aussi les fichiers » : décochée d'office, à chaque fois que le geste s'arme. */
  let defaireFichiers = $state(false);

  const enCours = $derived(chat.enCours && chat.enCours.id === chat.id ? chat.enCours : null);
  const vue = $derived(
    enCours ? pendant(chat.messages, enCours.envoi, enCours.demande, enCours.relu, enCours.index) : null,
  );
  const montres = $derived(vue?.montres ?? chat.messages);
  /** Les gestes qui changent le fil attendent qu'aucune réponse n'arrive. */
  const libre = $derived(chat.enCours === null);
  const derniere = $derived(derniereDemande(chat.messages)?.index);

  $effect(() => {
    void chat.id;
    arme = '';
    // Une autre conversation ne continue pas de lire celle d'avant.
    arreter();
  });

  onMount(() => {
    void preparerLecture();
    return arreter;
  });

  async function revenir(index: number, defaire: boolean) {
    if (await rembobiner(index, defaire)) reprendre();
  }

  /** Le focus qui sort de la zone d'un message désarme le geste ; passer à la case ne le désarme pas. */
  function quitter(e: FocusEvent) {
    const zoneQuittee = e.currentTarget as HTMLElement;
    if (e.relatedTarget instanceof Node && zoneQuittee.contains(e.relatedTarget)) return;
    arme = '';
  }

  function confirmer(geste: string, faire: () => void) {
    if (arme !== geste) {
      arme = geste;
      return;
    }
    arme = '';
    faire();
  }

  /** Une autre réponse à la dernière question se demande d'un clic ; plus haut, elle retire la suite. */
  function autre(question: number) {
    if (question === derniere) void regenerer(question);
    else confirmer(`autre-${question}`, () => void regenerer(question));
  }

  $effect(() => {
    // Lus pour que l'effet suive le fil et la réponse.
    void [montres.length, enCours?.texte, enCours?.reflexion, chat.accord?.numero, chat.sortie, arme];
    if (zone && enBas) zone.scrollTop = zone.scrollHeight;
  });

  function suivre() {
    if (zone) enBas = zone.scrollHeight - zone.scrollTop - zone.clientHeight < 40;
  }
</script>

<div class="fil" bind:this={zone} onscroll={suivre}>
  {#each montres as message, i (`${message.date}-${i}`)}
    {#if message.role === 'user'}
      {#if message.contenu}<p class="demande">{message.contenu}</p>{/if}
      {#if message.pieces?.length}
        <div class="pieces">
          {#each message.pieces as piece, n (n)}
            {#if piece.genre === 'image' && chat.id !== null}
              <Vignette conversation={chat.id} {piece} />
            {:else}
              <span>Fichier : {piece.nom}</span>
            {/if}
          {/each}
        </div>
      {/if}
      <div class="retour" onfocusout={quitter}>
        <div class="actions droite">
          {#if message.contenu}<Copier texte={message.contenu} nom="ta question" />{/if}
          {#if libre}
            <button type="button" class="action" onclick={() => corriger(i)}>Modifier</button>
            <button
              type="button"
              class="action"
              title="Revenir juste avant cette question"
              onclick={() => {
                if (arme !== `retour-${i}`) defaireFichiers = false;
                confirmer(`retour-${i}`, () => void revenir(i, defaireFichiers));
              }}
            >
              {arme === `retour-${i}` ? 'Confirmer ?' : 'Rembobiner'}
            </button>
          {/if}
        </div>
        {#if arme === `retour-${i}`}
          <p class="avert" role="status">
            Cette question et tout ce qui suit seront retirés (une copie est gardée).
            {#if !ecritDesFichiers(chat.messages, i)}Les fichiers écrits restent.{/if}
          </p>
          {#if ecritDesFichiers(chat.messages, i)}
            <label class="defaire">
              <input type="checkbox" bind:checked={defaireFichiers} />
              Défaire aussi les fichiers écrits depuis cette question
            </label>
          {/if}
        {/if}
      </div>
    {:else if message.role === 'resume'}
      <details class="appli">
        <summary>Conversation résumée pour la suite</summary>
        <Markdown texte={message.contenu} />
      </details>
    {:else if message.role === 'verification'}
      <details class="appli" open={message.contenu.includes('échec')}>
        <summary>{message.contenu.split('\n')[0]}</summary>
        <pre>{message.contenu}</pre>
      </details>
    {:else}
      {@const question = demandeAvant(montres, i)}
      {@const cle = `reponse-${message.date}-${i}`}
      <article>
        {#if message.reflexion}
          <details>
            <summary>Réflexion</summary>
            <p class="reflexion">{message.reflexion}</p>
          </details>
        {/if}
        {#if message.contenu}<Markdown texte={message.contenu} />{/if}
        {#if message.coupee}
          <p class="coupee">
            Réponse coupée : elle a atteint « Longueur maximale (tokens) ». Augmente-la dans Réglages › Modèles ›
            Régler, puis régénère.
          </p>
        {/if}
        {#each message.appels ?? [] as appel (appel.id)}
          {@const souvenir = appel.souvenir ? phraseSouvenir(appel.souvenir) : null}
          {#if souvenir}
            <p class="souvenir">
              <span>{souvenir}</span>
              {#if !appel.souvenir?.annule}
                <button type="button" class="action" disabled={!libre} onclick={() => void annulerSouvenir(appel.id)}>
                  Annuler
                </button>
              {/if}
            </p>
          {:else}
          <details class="outil">
            <summary>{resumeAppel(appel)}</summary>
            {#if appel.nom === 'lancer_agent'}
              {@const mission = missionDe(appel)}
              <p class="mission">Mission : {mission.mission}</p>
              <Markdown texte={mission.rapport} />
              {#if appel.sous?.length}
                <details>
                  <summary>Ses gestes ({appel.sous.length})</summary>
                  {#each appel.sous as geste (geste.id)}
                    <details class="outil">
                      <summary>{resumeAppel(geste)}</summary>
                      <pre>{geste.resultat}</pre>
                    </details>
                  {/each}
                </details>
              {/if}
            {:else}
              <pre>{appel.resultat}</pre>
            {/if}
          </details>
          {/if}
        {/each}
        {#if message.pieces?.length && chat.id !== null}
          <div class="captures">
            {#each message.pieces as piece, n (n)}
              {#if piece.genre === 'image'}<Vignette conversation={chat.id} {piece} />{/if}
            {/each}
          </div>
        {/if}
        <div class="actions">
          {#if message.contenu}<Copier texte={message.contenu} nom="la réponse" />{/if}
          {#if message.contenu && lecturePossible()}
            <button
              type="button"
              class="action"
              aria-label={lecture.id === cle ? 'Arrêter la lecture' : 'Lire la réponse à voix haute'}
              onclick={() => void lireReponse(cle, message.contenu)}
            >
              {lecture.id === cle ? 'Arrêter' : 'Lire'}
            </button>
          {/if}
          {#if libre && finDeTour(montres, i) && question !== undefined}
            <button
              type="button"
              class="action"
              disabled={modele.charge?.pret !== true}
              title={modele.charge?.pret ? 'Demander une autre réponse' : 'Charge un modèle pour régénérer'}
              onblur={() => (arme = '')}
              onclick={() => autre(question)}>{arme === `autre-${question}` ? 'Confirmer ?' : 'Régénérer'}</button
            >
          {/if}
        </div>
        {#if lecture.id === cle && lecture.chargement}
          <p class="avert" role="status">La voix se charge sur la carte graphique…</p>
        {/if}
        {#if lecture.avertissement && lecture.erreurId !== cle && lecture.id === cle}
          <p class="avert" role="status">{lecture.avertissement}</p>
        {/if}
        {#if lecture.erreur && lecture.erreurId === cle}
          <p class="avert" role="status">{lecture.erreur}</p>
        {/if}
        {#if question !== undefined && arme === `autre-${question}`}
          <p class="avert" role="status">
            Les messages qui suivent seront retirés (une copie est gardée). Les fichiers écrits restent.
          </p>
        {/if}
      </article>
    {/if}
  {/each}
  {#if enCours}
    {#if vue?.ajouterDemande}
      <p class="demande">{enCours.demande}</p>
    {/if}
    <article aria-busy="true">
      {#if enCours.reflexion}
        <details>
          <summary>Réflexion…</summary>
          <p class="reflexion">{enCours.reflexion}</p>
        </details>
      {/if}
      {#each chat.agents as agent, n (n)}
        <p class="attente">Agent {agent.agent} : {gesteEnCours(agent)}</p>
      {/each}
      {#if chat.sortie}<pre class="direct">{chat.sortie}</pre>{/if}
      {#if enCours.texte}
        <Markdown texte={enCours.texte} />
      {:else}
        <p class="attente">{mention(enCours, chat.accord?.conversation === chat.id)}</p>
      {/if}
    </article>
  {/if}
  <Accord />
  {#if montres.length === 0 && !enCours}
    <p class="attente">Conversation vide.</p>
  {/if}
  {#if chat.erreur}<p class="erreur" role="alert">{chat.erreur}</p>{/if}
</div>

<style>
  .pieces {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
    margin: 0;
    font-size: 12px;
    color: var(--texte-2);
  }

  .pieces span {
    border: 1px solid var(--ligne);
    padding: 2px 8px;
  }

  .captures {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 10px;
  }

  .appli {
    border: 1px solid var(--ligne);
    padding: 6px 10px;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .appli pre {
    max-height: 30vh;
    overflow: auto;
    white-space: pre-wrap;
    user-select: text;
  }

  .fil {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    overflow-y: auto;
    padding-right: 6px;
  }

  .demande {
    align-self: flex-end;
    max-width: 85%;
    margin: 0;
    padding: 8px 14px;
    border: 1px solid color-mix(in srgb, var(--cyan) 40%, transparent);
    background: var(--panneau);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  article {
    padding: 10px 14px 0;
    border: 1px solid var(--ligne);
    background: var(--panneau);
  }

  .direct {
    display: flex;
    flex-direction: column-reverse;
    max-height: 24vh;
    overflow: auto;
    border: 1px solid var(--ligne);
    padding: 8px;
    font-size: 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .mission {
    white-space: pre-wrap;
    user-select: text;
  }

  details {
    margin-bottom: 10px;
    color: var(--texte-2);
  }

  summary {
    cursor: pointer;
  }

  .coupee {
    color: var(--texte-2);
    font-size: 13px;
  }

  .reflexion {
    padding-left: 12px;
    border-left: 2px solid var(--ligne);
    white-space: pre-wrap;
    font-size: 13px;
    user-select: text;
  }

  .actions {
    display: flex;
    gap: 4px;
    margin: 0 0 8px;
  }

  .droite {
    justify-content: flex-end;
    margin-top: -8px;
  }

  .retour {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  .defaire {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--texte-2);
    font-size: 13px;
  }

  .avert {
    margin: -4px 0 8px;
    color: var(--ambre);
    font-size: 12.5px;
  }

  .retour .avert {
    text-align: right;
  }

  .outil {
    margin-bottom: 6px;
    font-size: 13px;
  }

  .souvenir {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 0 0 8px;
    color: var(--texte-2);
    font-size: 13px;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .outil pre {
    max-height: 220px;
    margin: 4px 0 0;
    overflow: auto;
    padding: 8px 10px;
    border: 1px solid var(--ligne);
    background: var(--fond);
    font-size: 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .attente {
    margin: 0 0 10px;
    color: var(--texte-2);
  }

  .erreur {
    margin: 0;
    color: var(--rouge);
    overflow-wrap: anywhere;
  }
</style>
