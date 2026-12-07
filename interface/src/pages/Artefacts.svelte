<!--
  La page « Artefacts » : les pages fabriquées par le modèle, rangées et rouvrables.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, dateLisible, messageErreur } from 'aria-interface';
  import { listerArtefacts, sourceArtefact, supprimerArtefact, type Artefact } from '../api';
  import Cadre from '../composants/Artefact.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let artefacts = $state.raw<Artefact[]>([]);
  let choisi = $state<number | null>(null);
  let aSupprimer = $state<Artefact | null>(null);
  const montre = $derived(artefacts.find((a) => a.numero === choisi) ?? null);
  const recents = $derived([...artefacts].sort((a, b) => b.date - a.date));

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  const copier = (numero: number) =>
    faire(async () => {
      await navigator.clipboard.writeText(await sourceArtefact(numero));
      signaler('Code de la page copié.');
    });

  onMount(
    () =>
      void faire(async () => {
        artefacts = await listerArtefacts();
      }),
  );
</script>

<h1>Artefacts</h1>

<ASavoir>
  Les pages fabriquées par le modèle. Elles tournent dans un cadre isolé : ni tes fichiers, ni l'appli, ni requête
  réseau. Une seule porte reste que ce cadre ne ferme pas (WebRTC) : méfie-toi d'une page née d'un fichier ou d'un site
  douteux.
</ASavoir>

{#if montre}
  <Panneau titre={montre.titre}>
    <div class="vue">
      <Cadre artefact={montre} />
    </div>
    <div class="actions">
      <Bouton genre="discret" petit onclick={() => (aSupprimer = montre)}>Supprimer</Bouton>
      <Bouton petit onclick={() => void copier(montre.numero)}>Copier le code</Bouton>
      <Bouton genre="discret" petit onclick={() => (choisi = null)}>Fermer</Bouton>
    </div>
  </Panneau>
{/if}

{#if recents.length === 0}
  <p>Aucun artefact : demande au modèle une maquette, un schéma ou un petit outil.</p>
{:else}
  <div class="grille">
    {#each recents as a (a.numero)}
      <Panneau titre={a.titre}>
        <div class="actions">
          <span>{dateLisible(new Date(a.date).toISOString())}</span>
          <Bouton petit onclick={() => (choisi = a.numero)}>Ouvrir</Bouton>
        </div>
      </Panneau>
    {/each}
  </div>
{/if}

{#if aSupprimer}
  {@const cible = aSupprimer}
  <Dialogue titre={`Supprimer « ${cible.titre} »`} fermer={() => (aSupprimer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>Cette page. Une copie reste dans les sauvegardes (page « Journal »).</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          // Lu avant de fermer : `cible` se vide avec le dialogue.
          const { numero } = cible;
          aSupprimer = null;
          void faire(async () => {
            artefacts = await supprimerArtefact(numero);
            choisi = null;
          });
        }}
      >
        Supprimer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  .vue {
    display: flex;
    height: 60vh;
  }

  .grille {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    align-items: start;
    gap: 12px;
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
    margin-right: auto;
    color: var(--texte-2);
    font-size: 12.5px;
  }
</style>
