<!--
  L'onglet « Voix » : la dictée. Ce qu'elle est, ce qu'elle installe, et deux réglages. Le modèle se télécharge sur clic.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, TacheEnCours, octetsLisibles, taches } from 'aria-interface';
  import { decharger, installer, lire, regler, retirer, voix } from '../lib/voix.svelte';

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

  onMount(() => void lire());

  function changerMinutes(valeur: string) {
    const n = Number.parseInt(valeur, 10);
    if (!Number.isFinite(n) || !etat) return;
    minutes = Math.min(60, Math.max(1, n));
    void regler(etat.actif, minutes);
  }
</script>

<ASavoir>
  La dictée écrit ce que tu dis dans la saisie : tu la relis avant d'envoyer. Elle tourne sur ton processeur, sans
  carte graphique et sans Internet. Le son passe du micro au modèle dans la mémoire, puis disparaît : il n'est ni
  enregistré, ni envoyé, ni écrit au journal. Le micro ne s'ouvre que pendant que tu dictes.
</ASavoir>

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
