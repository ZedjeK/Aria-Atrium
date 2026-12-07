<!--
  L'onglet « Agents » : qui travaille, avec quels droits. L'appli impose les droits ; le modèle suit le texte.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, messageErreur } from 'aria-interface';
  import { enregistrerCarte, supprimerCarte, type Autonomie, type Carte, type Famille } from '../api';
  import { AUTONOMIES, FAMILLES, cartes, chargerCartes } from '../lib/cartes.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  type Brouillon = Carte & { neuve: boolean };
  let brouillon = $state<Brouillon | null>(null);
  let aSupprimer = $state<string | null>(null);
  const autonomies = Object.entries(AUTONOMIES) as [Autonomie, string][];
  const familles = Object.entries(FAMILLES) as [Famille, string][];

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  const neuve = (): Brouillon => ({
    nom: '',
    description: '',
    autonomie: 'demander',
    outils: ['fichiers', 'competences', 'memoire'],
    etapes: 25,
    corps: '',
    livree: false,
    neuve: true,
  });

  const enregistrer = () =>
    faire(async () => {
      if (!brouillon) return;
      const { neuve, ...carte } = $state.snapshot(brouillon);
      cartes.liste = await enregistrerCarte(carte, neuve);
      brouillon = null;
      signaler(`Carte enregistrée : ${carte.nom}`);
    });

  function cocher(famille: Famille, oui: boolean) {
    if (!brouillon) return;
    brouillon.outils = oui ? [...brouillon.outils, famille] : brouillon.outils.filter((f) => f !== famille);
  }

  onMount(() => void faire(chargerCartes));
</script>

<ASavoir>
  Une carte dit qui travaille. Son autonomie et ses outils sont imposés par l'appli ; son texte guide le modèle. Tu
  choisis la carte sous la saisie, et le modèle ne peut pas en changer.
</ASavoir>

{#if brouillon}
  <Panneau titre={brouillon.neuve ? 'Nouvelle carte' : `Modifier ${brouillon.nom}`} accentue>
    <label>
      Nom
      <input bind:value={brouillon.nom} disabled={!brouillon.neuve} spellcheck="false" />
    </label>
    <label>
      À quoi elle sert
      <input bind:value={brouillon.description} />
    </label>
    <label>
      Autonomie
      <select bind:value={brouillon.autonomie}>
        {#each autonomies as [valeur, titre] (valeur)}
          <option value={valeur}>{titre}</option>
        {/each}
      </select>
    </label>
    <fieldset>
      <legend>Outils</legend>
      {#each familles as [famille, titre] (famille)}
        <label class="case">
          <input
            type="checkbox"
            checked={brouillon.outils.includes(famille)}
            onchange={(e) => cocher(famille, e.currentTarget.checked)}
          />
          {titre}
        </label>
      {/each}
    </fieldset>
    <label>
      Étapes au plus par demande
      <input type="number" min="1" max="100" bind:value={brouillon.etapes} />
    </label>
    <label>
      Instructions ({brouillon.corps.length.toLocaleString('fr-FR')} / 24 000)
      <textarea rows="8" bind:value={brouillon.corps}></textarea>
    </label>
    <div class="actions">
      {#if !brouillon.neuve && !brouillon.livree}
        <Bouton genre="discret" onclick={() => (aSupprimer = brouillon?.nom ?? null)}>Supprimer</Bouton>
      {/if}
      <span></span>
      <Bouton genre="discret" onclick={() => (brouillon = null)}>Annuler</Bouton>
      <Bouton genre="principal" onclick={() => void enregistrer()}>Enregistrer</Bouton>
    </div>
  </Panneau>
{:else}
  <div class="actions debut">
    <Bouton genre="principal" onclick={() => (brouillon = neuve())}>Créer une carte</Bouton>
  </div>
{/if}

<div class="grille">
  {#each cartes.liste as c (c.nom)}
    <Panneau titre={c.nom}>
      <p>{c.description}</p>
      <p class="discret">{AUTONOMIES[c.autonomie]} · {c.etapes} étapes</p>
      <p class="discret">{c.outils.map((f) => FAMILLES[f]).join(', ') || 'aucun outil'}</p>
      <div class="actions">
        <span>{c.livree ? 'Livrée avec Pilote' : 'À toi'}</span>
        <!-- Une carte livrée se modifie en en créant une à toi, du même nom. -->
        <Bouton petit genre="discret" onclick={() => (brouillon = { ...c, outils: [...c.outils], neuve: c.livree })}>
          Modifier
        </Bouton>
      </div>
    </Panneau>
  {/each}
</div>

{#if aSupprimer !== null}
  <Dialogue titre={`Supprimer la carte ${aSupprimer}`} fermer={() => (aSupprimer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>Cette carte. Une copie reste dans les sauvegardes (page « Journal »).</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          const nom = aSupprimer;
          aSupprimer = null;
          if (nom !== null) {
            void faire(async () => {
              cartes.liste = await supprimerCarte(nom);
              brouillon = null;
            });
          }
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
  textarea {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  textarea {
    resize: vertical;
  }

  fieldset {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 4px 14px;
    margin: 0 0 10px;
    border: 1px solid var(--ligne);
    padding: 8px 10px;
  }

  legend {
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .case {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    margin: 0;
  }

  .grille {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    align-items: start;
    gap: 12px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
  }

  .actions span {
    margin-right: auto;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .actions.debut {
    justify-content: flex-start;
  }

  .discret {
    color: var(--texte-2);
    font-size: 12.5px;
  }
</style>
