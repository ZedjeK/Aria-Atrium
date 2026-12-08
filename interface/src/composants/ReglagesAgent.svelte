<!--
  L'onglet « Agent » : les commandes, la recherche et les accords. Les droits, eux, sont au dossier de travail.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, messageErreur } from 'aria-interface';
  import { enregistrerReglagesAgent, lireReglagesAgent, oublierAccords, type ReglagesAgent } from '../api';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let reglages = $state<ReglagesAgent | null>(null);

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

<style>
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
