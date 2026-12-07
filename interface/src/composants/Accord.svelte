<!--
  L'écriture qui attend une réponse : les différences, puis refuser, accepter, ou accepter pour toute la conversation.
  Tant qu'elle attend, c'est elle qui porte le bouton orange.
-->
<script lang="ts">
  import { Bouton, Panneau } from 'aria-interface';
  import type { Accord as Attente } from '../api';
  import { chat, repondre } from '../lib/chat.svelte';

  const accord = $derived(chat.accord && chat.accord.conversation === chat.id ? chat.accord : null);

  function titre(a: Attente): string {
    if (a.genre === 'web') return a.nom === 'Page' ? 'Lire cette page sur Internet ?' : 'Chercher ceci sur le web ?';
    if (a.genre === 'linux') return 'Exécuter cette commande dans le Linux, avec le réseau ?';
    if (a.genre === 'powershell') return 'Exécuter cette commande PowerShell ?';
    return `${a.nouveau ? 'Créer' : 'Modifier'} ${a.nom} ?`;
  }
</script>

{#if accord}
  <Panneau
    titre={titre(accord)}
    accentue
  >
    {#if accord.commande !== null}
      <pre class="differences commande">{accord.commande}</pre>
    {:else}
      <pre class="differences">{#each accord.lignes as ligne, i (i)}<span
            class:ajout={ligne.signe === '+'}
            class:retrait={ligne.signe === '-'}>{ligne.signe} {ligne.texte}
</span>{/each}</pre>
    {/if}
    <div class="actions">
      {#if accord.genre === 'web'}
        <span>
          Ce texte sortira de ton PC. « Toujours ici » laisse passer les suivants de cette conversation, sans les montrer.
        </span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton petit onclick={() => void repondre('toujours')}>Toujours ici</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Envoyer</Bouton>
      {:else if accord.commande !== null}
        <span>
          {accord.genre === 'linux'
            ? 'Avec le réseau, elle et ce qu\'elle lance peuvent envoyer sur Internet ce qui est dans le Linux.'
            : "Lis-la : une commande peut agir hors du dossier de travail, et ne s'annule pas."}
        </span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Exécuter</Bouton>
      {:else}
        <span>Rien n'est écrit sans ton accord. L'état d'avant est gardé.</span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton petit onclick={() => void repondre('toujours')}>Toujours ici</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Accepter</Bouton>
      {/if}
    </div>
  </Panneau>
{/if}

<style>
  .differences {
    max-height: 32vh;
    margin: 0;
    overflow: auto;
    padding: 8px 0;
    border: 1px solid var(--ligne);
    background: var(--fond);
    font-size: 12.5px;
    user-select: text;
  }

  span {
    display: block;
    padding: 0 10px;
    color: var(--texte-2);
    white-space: pre;
  }

  .commande {
    padding: 8px 10px;
    color: var(--texte);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .ajout {
    background: color-mix(in srgb, var(--cyan) 12%, transparent);
    color: var(--cyan);
  }

  .retrait {
    background: color-mix(in srgb, var(--rouge) 14%, transparent);
    color: var(--rouge);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 10px;
  }

  .actions span {
    margin-right: auto;
    padding: 0;
    white-space: normal;
    font-size: 12.5px;
  }
</style>
