<!--
  L'onglet « Agent » : les commandes, la recherche et les accords. Les droits, eux, sont au dossier de travail.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, messageErreur } from 'aria-interface';
  import {
    enregistrerReglagesAgent,
    lireReglagesAgent,
    oublierAccords,
    viderNavigateur,
    type ReglagesAgent,
  } from '../api';
  import { refusDesNombres } from '../lib/reglagesAgent';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let reglages = $state<ReglagesAgent | null>(null);
  /** Les adresses locales permises, une par ligne. */
  let adresses = $state('');
  let aVider = $state(false);

  const enregistrerNavigateur = () =>
    faire(async () => {
      if (!reglages) return;
      const refus = refusDesNombres(reglages);
      if (refus) return signaler(refus, true);
      const voulues = adresses.split('\n').map((a) => a.trim()).filter(Boolean);
      reglages = await enregistrerReglagesAgent({ ...$state.snapshot(reglages), exceptions: voulues });
      adresses = reglages.exceptions.join('\n');
      const refusees = voulues.length - reglages.exceptions.length;
      signaler(refusees > 0 ? `Enregistré. ${refusees} adresse(s) refusée(s) : un nom d’hôte et au besoin un port.` : 'Enregistré.', refusees > 0);
    });

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  onMount(
    () =>
      void faire(async () => {
        reglages = await lireReglagesAgent();
        adresses = reglages.exceptions.join('\n');
      }),
  );
</script>

<ASavoir>
  Le modèle appelle lui-même ses agents : explorateur, chercheur, relecteur et livreur. Ce qu'ils peuvent changer se
  coche sur le dossier de travail, dans le panneau de la conversation.
</ASavoir>

{#if reglages}
  <Panneau titre="Commandes et recherche" accentue>
    <label>
      Durée maximale d'une commande (minutes)
      <input type="number" min="1" max="30" bind:value={reglages.delaiMinutes} />
    </label>
    <label>
      Langue de la recherche web
      <select bind:value={reglages.langue}>
        <option value="fr-FR">Français</option>
        <option value="en-US">Anglais</option>
        <option value="all">Toutes</option>
      </select>
    </label>
    <label>
      Nombre de résultats par recherche
      <input type="number" min="3" max="20" bind:value={reglages.resultats} />
    </label>
    <div class="actions">
      <Bouton
        genre="principal"
        onclick={() =>
          void faire(async () => {
            if (!reglages) return;
            const refus = refusDesNombres(reglages);
            if (refus) return signaler(refus, true);
            reglages = await enregistrerReglagesAgent($state.snapshot(reglages));
            signaler('Réglages de l’agent enregistrés.');
          })}
      >
        Enregistrer
      </Bouton>
    </div>
  </Panneau>
{/if}

<Panneau titre="Accords donnés">
  <p>« Toujours ici » dure jusqu'à la fermeture de l'appli. Tu peux le retirer tout de suite.</p>
  <div class="actions">
    <Bouton
      onclick={() =>
        void faire(async () => {
          await oublierAccords();
          signaler('L’agent redemandera.');
        })}
    >
      Retirer les « Toujours ici »
    </Bouton>
  </div>
</Panneau>

{#if reglages}
  <Panneau titre="Navigateur piloté">
    <p>
      Une seconde fenêtre où le modèle agit sur les sites, sous tes yeux. Il demande avant d'ouvrir un site, d'envoyer, de
      payer ou de supprimer ; CAPTCHA, mots de passe et paiements, c'est toi qui les fais. Ton réseau local est bloqué.
    </p>
    <label class="coche">
      <input type="checkbox" bind:checked={reglages.navigateur} />
      Proposer le navigateur au modèle
    </label>
    <label>
      Adresses locales permises, une par ligne
      <textarea rows="3" spellcheck="false" placeholder="nas.local:5000" bind:value={adresses}></textarea>
    </label>
    <div class="actions">
      <Bouton genre="discret" onclick={() => (aVider = true)}>Vider le profil</Bouton>
      <Bouton onclick={() => void enregistrerNavigateur()}>Enregistrer</Bouton>
    </div>
  </Panneau>
{/if}

{#if aVider}
  <Dialogue titre="Vider le profil du navigateur" fermer={() => (aVider = false)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>Les cookies, les connexions ouvertes et l'historique du navigateur piloté. Ton Opera n'est pas touché.</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aVider = false)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          aVider = false;
          void faire(async () => {
            await viderNavigateur();
            signaler('Profil du navigateur vidé.');
          });
        }}
      >
        Vider
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  .coche {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  textarea {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 10px;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  input {
    width: 100%;
    max-width: 320px;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  select {
    max-width: 320px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
  }
</style>
