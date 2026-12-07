<!--
  L'écriture qui attend une réponse : les différences, puis refuser, accepter, ou accepter pour toute la conversation.
  Tant qu'elle attend, c'est elle qui porte le bouton orange.
-->
<script lang="ts">
  import { Bouton, Panneau } from 'aria-interface';
  import { chat, repondre } from '../lib/chat.svelte';

  const accord = $derived(chat.accord && chat.accord.conversation === chat.id ? chat.accord : null);
</script>

{#if accord}
  <Panneau
    titre={accord.commande !== null
      ? 'Exécuter cette commande PowerShell ?'
      : `${accord.nouveau ? 'Créer' : 'Modifier'} ${accord.nom} ?`}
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
      {#if accord.commande !== null}
        <span>Lis-la : une commande peut agir hors du dossier de travail, et ne s'annule pas.</span>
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
