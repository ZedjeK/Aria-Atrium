<!--
  L’onglet « Compétences » : des instructions au format SKILL.md, que le modèle charge ou que « /nom » impose.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, choisirFichiers, messageErreur } from 'aria-interface';
  import {
    activerCompetence,
    enregistrerCompetence,
    importerCompetence,
    supprimerCompetence,
    type Competence,
  } from '../api';
  import { chargerCompetences, competences } from '../lib/competences.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  interface Brouillon {
    nom: string;
    description: string;
    corps: string;
    /** Une nouvelle, ou une importée : elle n'écrase pas une des tiennes. */
    neuve: boolean;
    /** Une des tiennes, qu'on peut supprimer. */
    aToi: boolean;
  }

  let brouillon = $state<Brouillon | null>(null);
  let aSupprimer = $state<string | null>(null);

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  const modifier = (c: Competence) => {
    // Une compétence livrée se modifie en en créant une à toi, du même nom.
    brouillon = { nom: c.nom, description: c.description, corps: c.corps, neuve: c.livree, aToi: !c.livree };
  };

  const importer = () =>
    faire(async () => {
      const [chemin] = await choisirFichiers({
        titre: 'Importer un SKILL.md',
        filtres: [{ nom: 'Compétence', extensions: ['md'] }],
      });
      if (chemin === undefined) return;
      const lue = await importerCompetence(chemin);
      brouillon = { nom: lue.nom, description: lue.description, corps: lue.corps, neuve: true, aToi: false };
    });

  const enregistrer = () =>
    faire(async () => {
      if (!brouillon) return;
      const { nom, description, corps, neuve } = brouillon;
      competences.liste = await enregistrerCompetence(nom, description, corps, neuve);
      brouillon = null;
      signaler(`Compétence enregistrée : /${nom}`);
    });

  const supprimer = (nom: string) =>
    faire(async () => {
      competences.liste = await supprimerCompetence(nom);
      brouillon = null;
    });

  onMount(() => void faire(chargerCompetences));
</script>

<ASavoir>
  Des instructions au format SKILL.md. Le modèle charge celle dont la description correspond à ta demande ; « /nom » en
  début de message en impose une. Relis ce que tu importes : le modèle le suivra.
</ASavoir>

{#if brouillon}
  <Panneau titre={brouillon.aToi ? `Modifier /${brouillon.nom}` : 'Nouvelle compétence'} accentue>
    <label>
      Nom, appelée par « /nom »
      <input bind:value={brouillon.nom} disabled={brouillon.aToi} spellcheck="false" />
    </label>
    <label>
      Quand l'utiliser (le modèle lit cette phrase pour la choisir)
      <input bind:value={brouillon.description} />
    </label>
    <label>
      Instructions ({brouillon.corps.length.toLocaleString('fr-FR')} / 24 000)
      <textarea rows="12" bind:value={brouillon.corps}></textarea>
    </label>
    <div class="actions">
      {#if brouillon.aToi}
        <Bouton genre="discret" onclick={() => (aSupprimer = brouillon?.nom ?? null)}>Supprimer</Bouton>
      {/if}
      <span></span>
      <Bouton genre="discret" onclick={() => (brouillon = null)}>Annuler</Bouton>
      <Bouton genre="principal" onclick={() => void enregistrer()}>Enregistrer</Bouton>
    </div>
  </Panneau>
{:else}
  <div class="actions debut">
    <Bouton
      genre="principal"
      onclick={() => (brouillon = { nom: '', description: '', corps: '', neuve: true, aToi: false })}
    >
      Créer
    </Bouton>
    <Bouton onclick={() => void importer()}>Importer un SKILL.md…</Bouton>
  </div>
{/if}

<div class="grille">
  {#each competences.liste as c (c.nom)}
    <Panneau titre={`/${c.nom}`}>
      <p>{c.description}</p>
      <div class="actions">
        <label class="case">
          <input
            type="checkbox"
            checked={c.active}
            onchange={(e) => {
              const active = e.currentTarget.checked;
              void faire(async () => {
                competences.liste = await activerCompetence(c.nom, active);
              });
            }}
          />
          Active
        </label>
        <span>{c.livree ? 'Livrée avec Atrium' : 'À toi'}</span>
        <Bouton petit genre="discret" onclick={() => modifier(c)}>Modifier</Bouton>
      </div>
    </Panneau>
  {/each}
</div>

{#if aSupprimer !== null}
  <Dialogue titre={`Supprimer /${aSupprimer}`} fermer={() => (aSupprimer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>La compétence « {aSupprimer} ». Une copie reste dans les sauvegardes (page « Journal »).</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          const nom = aSupprimer;
          aSupprimer = null;
          if (nom !== null) void supprimer(nom);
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

  .grille {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    /* Chaque carte à sa hauteur : étirée, le cadre à coins coupés du socle laisserait un aplat. */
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

  .case {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    margin: 0;
  }
</style>
