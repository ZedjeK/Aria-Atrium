<!--
  L'onglet « Découvrir » : chercher un modèle GGUF sur Hugging Face et le télécharger dans le dossier commun.
-->
<script lang="ts">
  import { ASavoir, Bouton, Panneau, TacheEnCours, messageErreur, octetsLisibles, taches } from 'aria-interface';
  import { chercherModeles, ficheModele, telechargerModele, type Depot, type FicheModele } from '../api';
  import { tient } from '../lib/decouvrir';
  import { lireListe } from '../lib/modele.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let mots = $state('');
  let depots = $state.raw<Depot[] | null>(null);
  let fiche = $state.raw<FicheModele | null>(null);
  let vision = $state(true);
  let occupe = $state<'recherche' | 'fiche' | 'téléchargement' | null>(null);
  const enCours = $derived(Object.values(taches).filter((t) => t.libelle === 'Téléchargement du modèle'));

  async function faire(quoi: NonNullable<typeof occupe>, geste: () => Promise<void>) {
    if (occupe !== null) return;
    occupe = quoi;
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    } finally {
      occupe = null;
    }
  }

  const chercher = () =>
    faire('recherche', async () => {
      fiche = null;
      depots = await chercherModeles(mots);
    });

  const ouvrir = (id: string) =>
    faire('fiche', async () => {
      fiche = await ficheModele(id);
    });

  const telecharger = (depot: FicheModele, version: string) =>
    faire('téléchargement', async () => {
      signaler(await telechargerModele(depot.id, depot.commit, version, vision && depot.vision !== null));
      await lireListe();
    });

  const nombre = (n: number) => n.toLocaleString('fr-FR');
</script>

<ASavoir>
  Les mots cherchés partent chez huggingface.co. Un modèle est un fichier publié par un inconnu : préfère les auteurs
  connus, et lis sa licence sur sa page avant de t'en servir.
</ASavoir>

<form
  class="recherche"
  onsubmit={(e) => {
    e.preventDefault();
    void chercher();
  }}
>
  <input aria-label="Chercher un modèle" placeholder="qwen, mistral, gemma… (vide : les plus téléchargés)" bind:value={mots} />
  <Bouton genre="principal" desactive={occupe !== null} onclick={() => void chercher()}>
    {occupe === 'recherche' ? 'Recherche…' : 'Chercher'}
  </Bouton>
</form>

{#each enCours as tache (tache.id)}
  <TacheEnCours {tache} {signaler} />
{/each}

{#if fiche}
  <Panneau titre={fiche.id}>
    <p class="discret">
      huggingface.co/{fiche.id} · licence {fiche.licence ?? 'non annoncée'}{fiche.contexte
        ? ` · contexte jusqu'à ${nombre(fiche.contexte)}`
        : ''}
    </p>
    {#if fiche.restreint}
      <p>Ce dépôt demande un compte Hugging Face et d'accepter ses conditions : Pilote ne le télécharge pas.</p>
    {:else if fiche.versions.length === 0}
      <p>Aucun fichier GGUF utilisable dans ce dépôt.</p>
    {:else}
      {#if fiche.vision}
        <label class="case">
          <input type="checkbox" bind:checked={vision} />
          Avec la vision ({octetsLisibles(fiche.vision.taille)} de plus)
        </label>
      {/if}
      <ul>
        {#each fiche.versions as v (v.nom)}
          <li>
            <span class="code">{v.nom}</span>
            <span>{octetsLisibles(v.taille)}</span>
            <span class="discret">{tient(v.taille + (vision ? (fiche.vision?.taille ?? 0) : 0), fiche.carte)}</span>
            <Bouton petit desactive={occupe !== null} onclick={() => fiche && void telecharger(fiche, v.nom)}>
              Télécharger
            </Bouton>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="actions">
      <Bouton genre="discret" petit onclick={() => (fiche = null)}>Fermer</Bouton>
    </div>
  </Panneau>
{/if}

{#if depots !== null}
  {#if depots.length === 0}
    <p>Aucun modèle GGUF pour ces mots.</p>
  {:else}
    <ul class="depots">
      {#each depots as d (d.id)}
        <li>
          <span class="code">{d.id}</span>
          <span class="discret">
            {nombre(d.telechargements)} téléchargements · {nombre(d.aimes)} ♥ · {d.licence ?? 'licence non annoncée'}
            {d.restreint ? ' · compte requis' : ''}
          </span>
          <Bouton petit genre="discret" desactive={occupe !== null} onclick={() => void ouvrir(d.id)}>Voir</Bouton>
        </li>
      {/each}
    </ul>
  {/if}
{/if}

<style>
  .recherche {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }

  .recherche input {
    flex: 1;
    min-width: 220px;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 14px;
    padding: 6px 0;
    border-bottom: 1px solid var(--ligne);
  }

  li .code {
    flex: 1;
    min-width: 240px;
    overflow-wrap: anywhere;
  }

  .discret {
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .case {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 10px;
  }
</style>
