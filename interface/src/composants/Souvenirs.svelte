<!--
  L'onglet « Souvenirs » : l'interrupteur, la fiche « Toi » et ce que le modèle a retenu, à corriger ou supprimer.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, messageErreur } from 'aria-interface';
  import {
    enregistrerSouvenir,
    enregistrerToi,
    lireSouvenirs,
    reglerSouvenirs,
    supprimerSouvenir,
    type CategorieSouvenir,
    type EtatSouvenirs,
    type Souvenir,
    type Toi,
  } from '../api';
  import { CATEGORIES, libelle } from '../lib/souvenirs';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  interface Brouillon {
    numero: number | null;
    sujet: string;
    texte: string;
    categorie: CategorieSouvenir;
  }

  let etat = $state<EtatSouvenirs | null>(null);
  /** La fiche en cours de saisie : elle ne bouge pas quand la liste se relit. */
  let fiche = $state<Toi | null>(null);
  let brouillon = $state<Brouillon | null>(null);
  let aSupprimer = $state<Souvenir | null>(null);
  /** Le refus du dernier enregistrement : sous le formulaire, car le message de la page est sous la liste. */
  let refus = $state('');

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  const enregistrerFiche = () =>
    faire(async () => {
      if (!fiche) return;
      fiche = await enregistrerToi({ ...fiche });
      signaler('Fiche enregistrée.');
    });

  function ouvrir(nouveau: Brouillon | null) {
    brouillon = nouveau;
    refus = '';
  }

  async function enregistrer() {
    if (!brouillon) return;
    const { numero, sujet, texte, categorie } = brouillon;
    refus = '';
    try {
      etat = await enregistrerSouvenir(numero, sujet, texte, categorie);
      ouvrir(null);
    } catch (e) {
      refus = messageErreur(e);
    }
  }

  const corriger = (s: Souvenir) => ouvrir({ numero: s.id, sujet: s.sujet, texte: s.texte, categorie: s.categorie });

  onMount(
    () =>
      void faire(async () => {
        etat = await lireSouvenirs();
        fiche = etat.toi;
      }),
  );
</script>

<ASavoir>
  Le modèle retient ce que tu lui dis de durable sur toi, et chaque changement s'affiche dans la conversation avec
  « Annuler ». Il ne garde ni mot de passe, ni clé, ni numéro de carte. Une conversation cochée « Privée » ne lit ni
  n'écrit rien ici.
</ASavoir>

{#if etat && fiche}
  <label class="case">
    <input
      type="checkbox"
      checked={etat.actifs}
      onchange={(e) => {
        const actifs = e.currentTarget.checked;
        void faire(async () => void (etat = await reglerSouvenirs(actifs)));
      }}
    />
    Se souvenir de moi (souvenirs et fiche « Toi » donnés au modèle)
  </label>

  <Panneau titre="Toi" accentue>
    <label>
      Prénom
      <input bind:value={fiche.prenom} maxlength="40" />
    </label>
    <label>
      Métier
      <input bind:value={fiche.metier} maxlength="200" />
    </label>
    <label>
      Ce que tu apprécies
      <input bind:value={fiche.gouts} maxlength="300" />
    </label>
    <label>
      À propos de toi
      <textarea rows="4" bind:value={fiche.aPropos} maxlength="3000"></textarea>
    </label>
    <div class="choix">
      <label>
        Il te dit
        <select
          value={fiche.vouvoiement ? 'vous' : 'tu'}
          onchange={(e) => {
            if (fiche) fiche.vouvoiement = e.currentTarget.value === 'vous';
          }}
        >
          <option value="tu">tu</option>
          <option value="vous">vous</option>
        </select>
      </label>
      <label>
        Accord
        <select bind:value={fiche.grammaire}>
          <option value="nonPrecise">non précisé</option>
          <option value="masculin">au masculin</option>
          <option value="feminin">au féminin</option>
          <option value="neutre">neutre</option>
        </select>
      </label>
    </div>
    <div class="actions">
      <Bouton genre="principal" onclick={() => void enregistrerFiche()}>Enregistrer la fiche</Bouton>
    </div>
  </Panneau>

  <Panneau titre={`Souvenirs (${etat.souvenirs.length})`}>
    {#if brouillon}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void enregistrer();
        }}
      >
        <label>
          Sujet (un à trois mots)
          <input bind:value={brouillon.sujet} maxlength="40" />
        </label>
        <label>
          Le fait, en une phrase
          <input bind:value={brouillon.texte} maxlength="300" />
        </label>
        <label>
          Catégorie
          <select bind:value={brouillon.categorie}>
            {#each CATEGORIES as categorie (categorie.id)}
              <option value={categorie.id}>{categorie.titre}</option>
            {/each}
          </select>
        </label>
        {#if refus}<p class="erreur" role="alert">{refus}</p>{/if}
        <div class="actions">
          <Bouton genre="discret" petit onclick={() => ouvrir(null)}>Annuler</Bouton>
          <Bouton genre="principal" petit onclick={() => void enregistrer()}>Enregistrer</Bouton>
        </div>
      </form>
    {:else}
      <div class="actions">
        <Bouton
          petit
          onclick={() => ouvrir({ numero: null, sujet: '', texte: '', categorie: 'toi' })}
        >
          Ajouter un souvenir
        </Bouton>
      </div>
    {/if}
    {#if etat.souvenirs.length === 0}
      <p class="vide">Rien pour l'instant.</p>
    {/if}
    <ul>
      {#each etat.souvenirs as s (s.id)}
        <li>
          <span class="categorie">{CATEGORIES.find((c) => c.id === s.categorie)?.titre}</span>
          <span class="fait">{libelle(s)}</span>
          <button type="button" class="action" onclick={() => corriger(s)}>Corriger</button>
          <button type="button" class="action" onclick={() => (aSupprimer = s)}>Supprimer</button>
        </li>
      {/each}
    </ul>
  </Panneau>
{/if}

{#if aSupprimer}
  <Dialogue titre="Supprimer ce souvenir" fermer={() => (aSupprimer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>« {libelle(aSupprimer)} ». Le modèle ne le recevra plus ; une copie reste dans les sauvegardes.</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          const numero = aSupprimer?.id;
          aSupprimer = null;
          if (numero !== undefined) void faire(async () => void (etat = await supprimerSouvenir(numero)));
        }}
      >
        Supprimer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 10px;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  input:not([type='checkbox']),
  select,
  textarea {
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  textarea {
    resize: vertical;
  }

  .case {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    color: var(--texte);
    font-size: 13px;
  }

  .choix {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }

  ul {
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 8px;
    border-top: 1px solid var(--ligne);
    padding: 6px 0;
  }

  .categorie {
    min-width: 90px;
    color: var(--texte-2);
    font-size: 12px;
  }

  .fait {
    flex: 1;
    min-width: 200px;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .vide {
    color: var(--texte-2);
  }

  .erreur {
    margin: 0 0 10px;
    color: var(--rouge);
    overflow-wrap: anywhere;
  }
</style>
