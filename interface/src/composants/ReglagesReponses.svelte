<!--
  L'onglet « Instructions » : les instructions permanentes et les presets.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, messageErreur } from 'aria-interface';
  import {
    choisirPreset,
    enregistrerInstructions,
    enregistrerPreset,
    lirePresets,
    supprimerPreset,
    type Preset,
    type Presets,
  } from '../api';
  import { appliquerPresets } from '../lib/chat.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let tous = $state.raw<Presets | null>(null);
  let brouillon = $state<Preset | null>(null);
  let instructions = $state('');
  let aSupprimer = $state<Preset | null>(null);

  const NOMBRES = [
    { cle: 'temperature', titre: 'Température', pas: 0.05, aide: 'Haute : plus d’imagination.' },
    { cle: 'topP', titre: 'Top-p', pas: 0.01, aide: '' },
    { cle: 'topK', titre: 'Top-k', pas: 1, aide: '' },
    { cle: 'minP', titre: 'Min-p', pas: 0.01, aide: '' },
    { cle: 'repeatPenalty', titre: 'Pénalité de répétition', pas: 0.01, aide: '1 : aucune.' },
    { cle: 'presencePenalty', titre: 'Pénalité de présence', pas: 0.1, aide: '0 : aucune.' },
    { cle: 'maxTokens', titre: 'Longueur maximale (tokens)', pas: 256, aide: '' },
  ] as const;

  function montrer(lus: Presets, id: string) {
    tous = lus;
    appliquerPresets(lus);
    const choisi = lus.presets.find((p) => p.id === id) ?? lus.presets[0];
    brouillon = choisi ? { ...choisi } : null;
  }

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  const enregistrer = () =>
    faire(async () => {
      if (!brouillon) return;
      const neuf = brouillon.id === '';
      const lus = await enregistrerPreset($state.snapshot(brouillon));
      montrer(lus, neuf ? (lus.presets.at(-1)?.id ?? '') : brouillon.id);
      signaler('Preset enregistré.');
    });

  onMount(
    () =>
      void faire(async () => {
        const lus = await lirePresets();
        instructions = lus.instructions;
        montrer(lus, lus.defaut);
      }),
  );
</script>

<ASavoir>
  Les instructions accompagnent chaque conversation. Un preset règle la façon de répondre ; celui d’office est choisi à
  l’ouverture, et chaque demande peut en prendre un autre.
</ASavoir>

<Panneau titre="Tes instructions au modèle">
  <textarea
    aria-label="Instructions permanentes"
    rows="4"
    placeholder="Par exemple : tutoie-moi, réponds court, je suis sous Windows 11."
    bind:value={instructions}
  ></textarea>
  <div class="actions">
    <Bouton
      onclick={() =>
        void faire(async () => {
          const lus = await enregistrerInstructions(instructions);
          instructions = lus.instructions;
          tous = lus;
          signaler('Instructions enregistrées.');
        })}
    >
      Enregistrer les instructions
    </Bouton>
  </div>
</Panneau>

{#if tous && brouillon}
  <Panneau titre="Preset" accentue>
    <div class="choix">
      <select
        aria-label="Preset"
        value={brouillon.id}
        onchange={(e) => tous && montrer(tous, e.currentTarget.value)}
      >
        {#each tous.presets as p (p.id)}
          <option value={p.id}>{p.nom}{p.id === tous.defaut ? ' (d’office)' : ''}</option>
        {/each}
        {#if brouillon.id === ''}
          <option value="">Nouveau preset</option>
        {/if}
      </select>
      <Bouton
        petit
        onclick={() => brouillon && (brouillon = { ...brouillon, id: '', nom: `${brouillon.nom} (copie)` })}
      >
        Dupliquer
      </Bouton>
      {#if brouillon.id !== '' && brouillon.id !== tous.defaut}
        <Bouton
          petit
          genre="discret"
          onclick={() =>
            void faire(async () => {
              const id = brouillon?.id ?? '';
              montrer(await choisirPreset(id), id);
            })}
        >
          Choisir d’office
        </Bouton>
      {/if}
    </div>
    <div class="champs">
      <label>
        Nom
        <input bind:value={brouillon.nom} />
      </label>
      {#each NOMBRES as champ (champ.cle)}
        <label>
          {champ.titre}
          <input type="number" step={champ.pas} bind:value={brouillon[champ.cle]} />
          {#if champ.aide}<small>{champ.aide}</small>{/if}
        </label>
      {/each}
      <label>
        Graine
        <input type="number" min="0" step="1" placeholder="Au hasard" bind:value={brouillon.graine} />
        <small>Fixée : la même demande redonne la même réponse.</small>
      </label>
      <label>
        Réflexion
        <select bind:value={brouillon.reflexion}>
          <option value={null}>Le modèle décide</option>
          <option value={true}>Toujours</option>
          <option value={false}>Jamais</option>
        </select>
      </label>
    </div>
    <div class="actions">
      {#if brouillon.id !== '' && tous.presets.length > 1}
        <Bouton genre="discret" onclick={() => (aSupprimer = brouillon)}>Supprimer</Bouton>
      {/if}
      <Bouton genre="principal" onclick={() => void enregistrer()}>Enregistrer le preset</Bouton>
    </div>
  </Panneau>
{/if}

{#if aSupprimer}
  {@const cible = aSupprimer}
  <Dialogue titre={`Supprimer « ${cible.nom} »`} fermer={() => (aSupprimer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>Ce preset. Une copie de tes presets reste dans les sauvegardes (page « Journal »).</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          // Lu avant de fermer : `cible` se vide avec le dialogue.
          const { id } = cible;
          aSupprimer = null;
          void faire(async () => {
            const lus = await supprimerPreset(id);
            montrer(lus, lus.defaut);
          });
        }}
      >
        Supprimer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  textarea {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
    resize: vertical;
  }

  .choix {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
  }

  .champs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px;
  }

  .champs label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .champs input {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  small {
    font-size: 11.5px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 12px;
  }
</style>
