<!--
  Les agents écrits par l'utilisateur : un nom, quand l'appeler, ses outils et sa méthode. L'assistant les appelle comme
  les agents livrés ; aucun n'a plus de droits que la conversation.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, messageErreur } from 'aria-interface';
  import { enregistrerAgent, listerAgents, supprimerAgent, type AgentPerso } from '../api';
  import { OUTILS_AGENT, basculerOutil } from '../lib/outilsAgent';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let agents = $state<AgentPerso[]>([]);
  let brouillon = $state<(AgentPerso & { neuf: boolean }) | null>(null);
  let aSupprimer = $state<string | null>(null);

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  const creer = () => (brouillon = { nom: '', description: '', outils: ['fichiers'], consigne: '', neuf: true });

  const enregistrer = () =>
    faire(async () => {
      if (!brouillon) return;
      const { neuf, nom, description, outils, consigne } = brouillon;
      agents = await enregistrerAgent({ nom, description, outils: [...outils], consigne }, neuf);
      brouillon = null;
      signaler(`Agent enregistré : ${nom}`);
    });

  const supprimer = (nom: string) =>
    faire(async () => {
      agents = await supprimerAgent(nom);
      brouillon = null;
    });

  onMount(() => void faire(async () => void (agents = await listerAgents())));
</script>

<ASavoir>
  Un agent travaille seul sur une tâche que l'assistant lui confie, puis rend un rapport. Quatre sont livrés
  (explorateur, chercheur, relecteur, livreur) ; les tiens s'y ajoutent. Aucun n'a plus de droits que la conversation qui
  l'appelle, et ses écritures te demandent les mêmes accords.
</ASavoir>

{#if brouillon}
  <Panneau titre={brouillon.neuf ? 'Nouvel agent' : `Modifier ${brouillon.nom}`} accentue>
    <label>
      Nom (minuscules, chiffres, tirets)
      <input bind:value={brouillon.nom} disabled={!brouillon.neuf} spellcheck="false" />
    </label>
    <label>
      Quand l'appeler (l'assistant lit cette phrase pour le choisir)
      <input bind:value={brouillon.description} />
    </label>
    <fieldset>
      <legend>Ses outils</legend>
      {#each OUTILS_AGENT as outil (outil.id)}
        <label class="case">
          <input
            type="checkbox"
            checked={brouillon.outils.includes(outil.id)}
            onchange={(e) => {
              if (brouillon) brouillon.outils = basculerOutil(brouillon.outils, outil.id, e.currentTarget.checked);
            }}
          />
          {outil.titre} <span class="aide">{outil.aide}</span>
        </label>
      {/each}
    </fieldset>
    <label>
      Sa méthode ({brouillon.consigne.length.toLocaleString('fr-FR')} / 8 000)
      <textarea rows="10" bind:value={brouillon.consigne}></textarea>
    </label>
    <div class="actions">
      {#if !brouillon.neuf}
        <Bouton genre="discret" onclick={() => (aSupprimer = brouillon?.nom ?? null)}>Supprimer</Bouton>
      {/if}
      <span></span>
      <Bouton genre="discret" onclick={() => (brouillon = null)}>Annuler</Bouton>
      <Bouton genre="principal" onclick={() => void enregistrer()}>Enregistrer</Bouton>
    </div>
  </Panneau>
{:else}
  <div class="actions debut">
    <Bouton genre="principal" onclick={creer}>Créer un agent</Bouton>
  </div>
{/if}

<div class="grille">
  {#each agents as a (a.nom)}
    <Panneau titre={a.nom}>
      <p>{a.probleme ?? a.description}</p>
      <div class="actions">
        <span>{a.probleme ? 'Inutilisable : corrige-le' : a.outils.join(', ')}</span>
        <Bouton petit genre="discret" onclick={() => (brouillon = { ...a, outils: [...a.outils], neuf: false })}>
          Modifier
        </Bouton>
      </div>
    </Panneau>
  {/each}
</div>

{#if aSupprimer !== null}
  <Dialogue titre={`Supprimer ${aSupprimer}`} fermer={() => (aSupprimer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>L'agent « {aSupprimer} ». Une copie reste dans les sauvegardes (page « Journal »).</p>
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

  fieldset {
    margin: 0 0 10px;
    border: 1px solid var(--ligne);
    padding: 8px 10px;
  }

  legend {
    color: var(--texte-2);
    font-size: 12.5px;
  }

  fieldset .case {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
    color: var(--texte);
  }

  .aide {
    color: var(--texte-2);
  }
</style>
