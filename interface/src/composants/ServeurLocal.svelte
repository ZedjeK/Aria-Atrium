<!--
  L'onglet « Serveur local » : laisser les autres programmes du PC (Claude Code, les kits d'OpenAI et d'Anthropic, un
  éditeur) parler au modèle chargé dans Atrium. Coupé d'office ; sur la boucle locale seulement ; derrière un jeton.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau } from 'aria-interface';
  import { PORT_D_OFFICE, exemples, portPermis } from '../lib/passerelle';
  import {
    cacherJeton,
    copier,
    lirePasserelle,
    montrerJeton,
    passerelle,
    regler,
    renouveler,
  } from '../lib/passerelle.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const etat = $derived(passerelle.etat);
  let port = $state(String(PORT_D_OFFICE));
  const portValide = $derived(portPermis(port));
  const liste = $derived(etat ? exemples(etat.adresse, passerelle.jeton || '<ton jeton>') : []);

  $effect(() => {
    if (etat) port = String(etat.port);
  });

  $effect(() => {
    if (passerelle.message) signaler(passerelle.message, passerelle.erreur);
  });

  onMount(() => {
    void lirePasserelle();
    // Un modèle se charge ou se décharge pendant qu'on regarde : l'état se relit de temps en temps.
    const minuterie = setInterval(() => void lirePasserelle(), 5000);
    return () => {
      clearInterval(minuterie);
      cacherJeton();
    };
  });
</script>

<ASavoir>
  Le serveur local laisse un autre programme de ce PC (Claude Code, un éditeur, un script) parler au modèle que tu as
  chargé dans Atrium, avec l'API d'OpenAI ou celle d'Anthropic. Il est coupé tant que tu ne le coches pas, n'écoute
  que sur ce PC (jamais sur ton réseau), et demande un jeton que toi seul copies. Atrium ne garde rien de ce qui
  passe : le journal ne note que la route, le code et la durée.
</ASavoir>

<Panneau titre="Serveur local" accentue={etat !== null && etat.actif && !etat.ecoute}>
  {#if etat === null}
    <p class="discret">Lecture de l'état…</p>
  {:else}
    <label class="ligne">
      <input
        type="checkbox"
        checked={etat.actif}
        disabled={passerelle.occupe || (!etat.actif && portValide === null)}
        onchange={(e) => void regler(e.currentTarget.checked, portValide ?? PORT_D_OFFICE)}
      />
      Ouvrir le serveur local
    </label>
    <label class="ligne">
      Port
      <input
        class="nombre"
        type="text"
        inputmode="numeric"
        value={port}
        aria-label="Port du serveur local, de 1024 à 65535"
        aria-invalid={portValide === null}
        oninput={(e) => (port = e.currentTarget.value)}
        onchange={() => {
          if (portValide !== null && etat.actif) void regler(true, portValide);
        }}
      />
      (d'office {PORT_D_OFFICE})
    </label>
    {#if portValide === null}
      <p class="message erreur" role="status">Un port de 1024 à 65535, autre que 8701 (celui du moteur).</p>
    {/if}
    <dl>
      <dt>État</dt>
      <dd>
        {#if etat.ecoute}
          Ouvert sur <span class="code">{etat.adresse}</span>
        {:else if etat.actif}
          Demandé, mais fermé{etat.erreur ? ` : ${etat.erreur}` : ''}
        {:else}
          Fermé
        {/if}
      </dd>
      <dt>Modèle</dt>
      <dd>
        {#if etat.modeleCharge}
          Chargé : les demandes sont servies.
        {:else}
          Aucun modèle chargé : les programmes reçoivent « 503 ». Charge-en un dans « Modèles ».
        {/if}
      </dd>
    </dl>
  {/if}
</Panneau>

{#if etat?.ecoute}
  <Panneau titre="Jeton">
    <p>
      Les programmes présentent ce jeton à chaque demande. Il est chiffré par Windows, jamais écrit en clair sur le
      disque, et ne s'affiche que sur ton clic.
    </p>
    {#if passerelle.jeton}
      <p class="code jeton">{passerelle.jeton}</p>
    {/if}
    <div class="actions">
      {#if passerelle.jeton}
        <Bouton genre="discret" onclick={() => cacherJeton()}>Cacher</Bouton>
        <Bouton genre="discret" onclick={() => void copier(passerelle.jeton, 'Jeton')}>Copier le jeton</Bouton>
      {:else}
        <Bouton genre="discret" onclick={() => void montrerJeton()}>Afficher le jeton</Bouton>
      {/if}
      <Bouton genre="discret" onclick={() => void renouveler()}>Renouveler</Bouton>
    </div>
  </Panneau>

  <Panneau titre="Comment s'y brancher">
    {#each liste as e (e.titre)}
      <div class="exemple">
        <h3>{e.titre}</h3>
        <pre class="code">{e.texte}</pre>
        <p class="discret">{e.explication}</p>
        <div class="actions">
          <Bouton genre="discret" petit onclick={() => void copier(e.texte, e.titre)}>Copier</Bouton>
        </div>
      </div>
    {/each}
    <p class="discret">
      Le nom du modèle que le programme demande est ignoré : c'est toujours le modèle chargé dans Atrium qui répond. Un
      petit modèle local déçoit souvent avec Claude Code : il lui faut les outils et un long contexte. Quand tu discutes
      dans Atrium, les demandes des autres programmes attendent (« 429 », ils réessaient d'eux-mêmes).
    </p>
  </Panneau>
{/if}

<style>
  .ligne {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 6px 0;
  }

  .nombre {
    width: 6em;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 12px;
  }

  .jeton {
    overflow-wrap: anywhere;
  }

  .exemple {
    margin-bottom: 14px;
  }

  .exemple h3 {
    margin: 0 0 4px;
    font-size: 1em;
  }

  pre {
    margin: 0;
    padding: 8px 10px;
    overflow-x: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .message {
    margin: 0;
    color: var(--texte-2);
  }

  .message.erreur {
    color: var(--rouge);
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 16px;
    margin: 8px 0 0;
  }

  dt {
    color: var(--texte-2);
  }

  dd {
    margin: 0;
  }
</style>
