<!--
  L'onglet « Voix » : la lecture des réponses à voix haute (la voix de Windows, rien à télécharger) et la dictée (ce
  qu'elle est, ce qu'elle installe, et deux réglages ; son modèle se télécharge sur clic).
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, TacheEnCours, octetsLisibles, taches } from 'aria-interface';
  import { decharger, installer, lire, regler, retirer, voix } from '../lib/voix.svelte';
  import {
    EXEMPLE,
    arreter,
    lecture,
    lireExemple,
    preparerLecture,
    regler as reglerLecture,
  } from '../lib/lecture.svelte';
  import { bornerVitesse } from '../lib/lecture';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const etat = $derived(voix.etat);
  const installee = $derived(etat?.installation.installee === true);
  let aRetirer = $state(false);
  let minutes = $state(5);

  $effect(() => {
    if (etat) minutes = etat.dechargerApresMinutes;
  });

  onMount(() => {
    void lire();
    void preparerLecture();
    return arreter;
  });

  /** Le réglage de la lecture change un champ à la fois : les deux autres gardent leur valeur. */
  function changerLecture(champ: { active?: boolean; vitesse?: number; nomVoix?: string }) {
    if (!etat) return;
    void reglerLecture(
      champ.active ?? etat.lectureActive,
      champ.vitesse ?? etat.vitesseLecture,
      champ.nomVoix ?? etat.voixLecture,
    );
  }

  function changerVitesse(valeur: string) {
    const n = Number.parseFloat(valeur.replace(',', '.'));
    if (Number.isFinite(n)) changerLecture({ vitesse: bornerVitesse(n) });
  }

  function changerMinutes(valeur: string) {
    const n = Number.parseInt(valeur, 10);
    if (!Number.isFinite(n) || !etat) return;
    minutes = Math.min(60, Math.max(1, n));
    void regler(etat.actif, minutes);
  }
</script>

<ASavoir>
  La lecture dit une réponse à voix haute avec la voix française de Windows, installée sur ton PC : le texte ne part
  nulle part et rien n'est téléchargé. La dictée écrit ce que tu dis dans la saisie : tu la relis avant d'envoyer. Elle
  tourne sur ton processeur, sans carte graphique et sans Internet. Le son passe du micro au modèle dans la mémoire,
  puis disparaît : il n'est ni enregistré, ni envoyé, ni écrit au journal. Le micro ne s'ouvre que pendant que tu
  dictes.
</ASavoir>

<Panneau titre="Lecture à voix haute">
  {#if lecture.voixLues && lecture.voix.length === 0}
    <p class="discret">
      Aucune voix française n'est installée sur ce PC. Ajoute-en une dans les paramètres de Windows (« Heure et
      langue », « Voix »).
    </p>
  {:else if etat}
    <label class="ligne">
      <input
        type="checkbox"
        checked={etat.lectureActive}
        onchange={(e) => changerLecture({ active: e.currentTarget.checked })}
      />
      Montrer le bouton « Lire » sur les réponses
    </label>
    <label class="ligne">
      Voix
      <select value={etat.voixLecture} onchange={(e) => changerLecture({ nomVoix: e.currentTarget.value })}>
        <option value="">Automatique (la première voix française)</option>
        {#each lecture.voix as nom (nom)}
          <option value={nom}>{nom}</option>
        {/each}
      </select>
    </label>
    <label class="ligne">
      Vitesse
      <input
        class="nombre"
        type="number"
        min="0.5"
        max="2"
        step="0.25"
        value={etat.vitesseLecture}
        aria-label="Vitesse de lecture, de 0,5 à 2 (1 est la vitesse normale)"
        onchange={(e) => changerVitesse(e.currentTarget.value)}
      />
      (1 est la vitesse normale)
    </label>
    <div class="actions">
      <Bouton genre="discret" onclick={() => void lireExemple()}>
        {lecture.id === EXEMPLE ? 'Arrêter' : 'Écouter un exemple'}
      </Bouton>
    </div>
    {#if lecture.demarrageMs !== null}
      <p class="discret" role="status">Premier son {lecture.demarrageMs} ms après le clic.</p>
    {/if}
    {#if lecture.erreur && lecture.erreurId === EXEMPLE}
      <p class="message erreur" role="alert">{lecture.erreur}</p>
    {/if}
  {:else}
    <p class="discret">Lecture de l'état…</p>
  {/if}
</Panneau>

<Panneau titre="Dictée" accentue={!installee}>
  {#if etat}
    <dl>
      <dt>État</dt>
      <dd>
        {#if installee}
          Installée{etat.chargee ? ', modèle chargé en mémoire' : ''}
        {:else if etat.installation.moteurPresent || etat.installation.modelePresent}
          À terminer ({octetsLisibles(etat.installation.aTelecharger)} à télécharger)
        {:else}
          À installer ({octetsLisibles(etat.installation.aTelecharger)} à télécharger)
        {/if}
      </dd>
      <dt>Modèle</dt>
      <dd>
        Parakeet TDT 0.6B v3 (NVIDIA, licence <span class="code">CC BY 4.0</span>), converti en int8 par le projet
        sherpa-onnx. 25 langues, dont le français.
      </dd>
      <dt>Moteur</dt>
      <dd>sherpa-onnx 2.0.4 (<span class="code">Apache-2.0</span>) et ONNX Runtime (<span class="code">MIT</span>).</dd>
      <dt>Sur le disque</dt>
      <dd>{octetsLisibles(etat.installation.surLeDisque)}, dans le dossier commun des applis Aria.</dd>
      <dt>En mémoire</dt>
      <dd>De 0,7 à 1,3 Go, seulement pendant que tu dictes, puis jusqu'au délai ci-dessous.</dd>
    </dl>
    {#each Object.values(taches).filter((t) => t.libelle === 'Dictée') as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    <div class="actions">
      {#if installee}
        {#if etat.chargee}
          <Bouton genre="discret" onclick={() => void decharger()}>Décharger de la mémoire</Bouton>
        {/if}
        <Bouton genre="discret" onclick={() => (aRetirer = true)}>Retirer le modèle</Bouton>
      {:else}
        <Bouton genre="principal" desactive={voix.installation} onclick={() => void installer()}>
          Installer ({octetsLisibles(etat.installation.aTelecharger)})
        </Bouton>
      {/if}
    </div>
  {:else}
    <p class="discret">Lecture de l'état…</p>
  {/if}
</Panneau>

{#if etat && installee}
  <Panneau titre="Réglages">
    <label class="ligne">
      <input
        type="checkbox"
        checked={etat.actif}
        onchange={(e) => void regler(e.currentTarget.checked, minutes)}
      />
      Montrer le bouton « Dicter » dans la saisie
    </label>
    <label class="ligne">
      Décharger le modèle après
      <input
        class="nombre"
        type="number"
        min="1"
        max="60"
        value={minutes}
        aria-label="Minutes sans dicter avant de décharger le modèle"
        onchange={(e) => changerMinutes(e.currentTarget.value)}
      />
      minutes sans dicter
    </label>
  </Panneau>
{/if}

{#if voix.message}
  <p class="message" class:erreur={voix.erreur} role="status">{voix.message}</p>
{/if}

{#if aRetirer}
  <Dialogue titre="Retirer le modèle de dictée" fermer={() => (aRetirer = false)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>Le modèle de reconnaissance ({octetsLisibles(etat?.installation.tailleModele ?? 0)}) du dossier commun.</p>
      <p class="discret">Le moteur est gardé : il se retire avec le ménage des moteurs. Le modèle se retélécharge.</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aRetirer = false)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          aRetirer = false;
          void retirer();
        }}
      >
        Retirer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 20px;
    margin: 0;
  }

  dt {
    color: var(--texte-2);
  }

  dd {
    margin: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 12px;
  }

  .ligne {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin: 4px 0;
  }

  .nombre {
    width: 5em;
  }

  .message {
    margin: 0;
    color: var(--texte-2);
  }

  .message.erreur {
    color: var(--rouge);
  }
</style>
