<!--
  L'onglet « Extensions » : les serveurs MCP que tu branches. Chacun est un programme lancé avec tes droits : la ligne
  exacte est montrée avant l'ajout, et il reste éteint tant que tu ne l'actives pas.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Dialogue, Panneau, messageErreur } from 'aria-interface';
  import {
    activerExtension,
    ajouterExtensions,
    apercuExtensions,
    journalExtension,
    listerExtensions,
    outilsExtension,
    reglerOutilExtension,
    retirerExtension,
    type Extension,
    type ModeOutil,
    type OutilExtension,
  } from '../api';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const EXEMPLE = '{ "mcpServers": { "heure": { "command": "uvx", "args": ["mcp-server-time"] } } }';

  let liste = $state.raw<Extension[]>([]);
  let texte = $state('');
  let proposes = $state.raw<Extension[] | null>(null);
  let aRetirer = $state<string | null>(null);
  /** Le serveur dont les outils sont montrés, et ce qu'on en sait. */
  let ouvert = $state<string | null>(null);
  let outils = $state.raw<OutilExtension[] | null>(null);
  let dit = $state('');

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function voir(nom: string) {
    ouvert = nom;
    outils = null;
    dit = '';
    try {
      const lus = await outilsExtension(nom);
      if (ouvert === nom) outils = lus;
    } catch (e) {
      if (ouvert !== nom) return;
      const fin = await journalExtension(nom).catch(() => '');
      dit = [messageErreur(e), fin].filter(Boolean).join('\n\n');
    }
  }

  const basculer = (extension: Extension) =>
    faire(async () => {
      liste = await activerExtension(extension.nom, !extension.actif);
      if (!extension.actif) await voir(extension.nom);
      else if (ouvert === extension.nom) ouvert = null;
    });

  const regler = (nom: string, outil: OutilExtension, mode: ModeOutil) =>
    faire(async () => {
      await reglerOutilExtension(nom, outil.nom, mode);
      outils = (outils ?? []).map((o) => (o.nom === outil.nom ? { ...o, mode } : o));
    });

  onMount(() => void faire(async () => void (liste = await listerExtensions())));
</script>

<ASavoir>
  Des serveurs MCP donnent de nouveaux outils au modèle. Un serveur est un programme qui tourne sur ton PC avec tes
  droits, sans bac à sable : n'ajoute que ceux en qui tu as confiance. Mets les jetons dans « env » : ils sont chiffrés ;
  les arguments, eux, restent en clair.
</ASavoir>

<Panneau titre="Tes serveurs">
  {#if liste.length === 0}
    <p class="discret">Aucun serveur branché.</p>
  {/if}
  {#each liste as extension (extension.nom)}
    <div class="serveur">
      <div class="ligne">
        <label>
          <input type="checkbox" checked={extension.actif} onchange={() => void basculer(extension)} />
          {extension.nom}
        </label>
        <span class="actions">
          {#if extension.actif}
            <Bouton genre="discret" petit onclick={() => (ouvert === extension.nom ? (ouvert = null) : void voir(extension.nom))}>
              Ses outils
            </Bouton>
          {/if}
          <Bouton genre="discret" petit onclick={() => (aRetirer = extension.nom)}>Retirer</Bouton>
        </span>
      </div>
      <p class="code">{extension.commande}</p>
      {#if extension.variables.length > 0}
        <p class="discret">Variables chiffrées : {extension.variables.join(', ')}</p>
      {/if}
      {#if ouvert === extension.nom}
        {#if dit}
          <pre>{dit}</pre>
        {:else if !outils}
          <p class="discret">Démarrage du serveur… Le premier peut prendre une minute.</p>
        {:else if outils.length === 0}
          <p class="discret">Ce serveur n'offre aucun outil.</p>
        {:else}
          <p class="discret">Chaque outil coûte de la place dans le contexte : éteins ceux dont tu ne te sers pas.</p>
          {#each outils as outil (outil.nom)}
            <div class="outil">
              <select
                aria-label={`Accord pour ${outil.nom}`}
                value={outil.mode}
                onchange={(e) => void regler(extension.nom, outil, e.currentTarget.value as ModeOutil)}
              >
                <option value="demander">Demander</option>
                <option value="toujours">Toujours</option>
                <option value="non">Éteint</option>
              </select>
              <span class="code">{outil.nom}</span>
              <span class="discret">{outil.description}</span>
            </div>
          {/each}
        {/if}
      {/if}
    </div>
  {/each}
</Panneau>

<Panneau titre="Ajouter" accentue>
  <textarea aria-label="Configuration à ajouter" rows="6" spellcheck="false" placeholder={EXEMPLE} bind:value={texte}
  ></textarea>
  <p class="discret">
    Colle la configuration « mcpServers » donnée par le serveur. Seuls les serveurs lancés sur ce PC sont pris pour
    l'instant.
  </p>
  <div class="actions bas">
    <Bouton
      genre="principal"
      desactive={!texte.trim()}
      onclick={() => void faire(async () => void (proposes = await apercuExtensions(texte)))}
    >
      Voir ce qui sera lancé
    </Bouton>
  </div>
</Panneau>

{#if proposes}
  <Dialogue titre="Ajouter ces serveurs" fermer={() => (proposes = null)}>
    <ASavoir>Ils arriveront éteints. Les activer lance ces programmes avec tes droits.</ASavoir>
    <Panneau titre="Ce qui sera lancé" accentue>
      {#each proposes as p (p.nom)}
        <p>{p.nom}</p>
        <p class="code">{p.commande}</p>
        {#if p.variables.length > 0}<p class="discret">Variables chiffrées : {p.variables.join(', ')}</p>{/if}
      {/each}
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (proposes = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          proposes = null;
          void faire(async () => {
            liste = await ajouterExtensions(texte);
            texte = '';
            signaler('Ajouté, éteint : coche-le pour l’activer.');
          });
        }}
      >
        Ajouter
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

{#if aRetirer}
  {@const nom = aRetirer}
  <Dialogue titre={`Retirer ${nom}`} fermer={() => (aRetirer = null)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>Ce serveur de ta liste, et ses variables chiffrées. Le programme lui-même n'est pas désinstallé.</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aRetirer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          const cible = nom;
          aRetirer = null;
          void faire(async () => void (liste = await retirerExtension(cible)));
        }}
      >
        Retirer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  .serveur {
    padding: 8px 0;
    border-bottom: 1px solid var(--ligne);
  }

  .ligne {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  label {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .actions {
    display: flex;
    gap: 10px;
  }

  .actions.bas {
    justify-content: flex-end;
    margin-top: 10px;
  }

  .outil {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 10px;
    padding: 4px 0;
  }

  .outil .discret {
    flex: 1;
    min-width: 200px;
    font-size: 12.5px;
  }

  select,
  textarea {
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  textarea {
    width: 100%;
    font-family: var(--mono, monospace);
    font-size: 12.5px;
    resize: vertical;
  }

  pre {
    max-height: 30vh;
    overflow: auto;
    border: 1px solid var(--ligne);
    padding: 8px;
    color: var(--ambre);
    font-size: 12px;
    white-space: pre-wrap;
    user-select: text;
  }

  .code {
    margin: 4px 0;
    overflow-wrap: anywhere;
  }
</style>
