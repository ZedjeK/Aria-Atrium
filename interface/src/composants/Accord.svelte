<!--
  L'écriture qui attend une réponse : les différences, puis refuser, accepter, ou accepter pour toute la conversation.
  Tant qu'elle attend, c'est elle qui porte le bouton orange.
-->
<script lang="ts">
  import { Bouton, Panneau } from 'aria-interface';
  import type { Accord as Attente } from '../api';
  import { chat, repondre, repondreALaQuestion } from '../lib/chat.svelte';

  const accord = $derived(chat.accord && chat.accord.conversation === chat.id ? chat.accord : null);

  let autre = $state('');

  function titre(a: Attente): string {
    if (a.genre === 'question') return a.nom;
    if (a.genre === 'verification') return 'Lancer la vérification ?';
    if (a.genre === 'extension') return `Appeler ${a.nom} ?`;
    if (a.genre === 'site' || a.genre === 'engagement' || a.genre === 'competence' || a.genre === 'souvenir') return a.nom;
    if (a.genre === 'main') return 'À toi, dans le navigateur';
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
    {#if accord.genre === 'question'}
      <div class="choix">
        {#each accord.choix as choix (choix)}
          <Bouton petit onclick={() => void repondreALaQuestion(choix)}>{choix}</Bouton>
        {/each}
      </div>
      <form
        class="autre"
        onsubmit={(e) => {
          e.preventDefault();
          void repondreALaQuestion(autre);
          autre = '';
        }}
      >
        <input aria-label="Autre réponse" placeholder="Autre réponse, puis Entrée" bind:value={autre} />
      </form>
    {:else if accord.commande !== null}
      <pre class="differences commande">{accord.commande}</pre>
    {:else}
      <pre class="differences">{#each accord.lignes as ligne, i (i)}<span
            class:ajout={ligne.signe === '+'}
            class:retrait={ligne.signe === '-'}>{ligne.signe} {ligne.texte}
</span>{/each}</pre>
    {/if}
    <div class="actions">
      {#if accord.genre === 'question'}
        <span>L'agent attend ta réponse ; « Arrêter » met fin à la demande.</span>
      {:else if accord.genre === 'web'}
        <span>
          Ce texte sortira de ton PC. « Toujours ici » laisse passer les suivants de cette conversation, sans les montrer.
        </span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton petit onclick={() => void repondre('toujours')}>Toujours ici</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Envoyer</Bouton>
      {:else if accord.genre === 'site'}
        <span>« Toujours ici » laisse le modèle ouvrir et remplir ce site pour cette conversation.</span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton petit onclick={() => void repondre('toujours')}>Toujours ici</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Autoriser</Bouton>
      {:else if accord.genre === 'engagement'}
        <span>Ce geste engage et ne s'annule peut-être pas. Regarde la fenêtre du navigateur avant d'accepter.</span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Faire</Bouton>
      {:else if accord.genre === 'main'}
        <span>Fais-le dans la fenêtre du navigateur : le modèle attend et ne voit pas ce que tu tapes.</span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Abandonner</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>C'est fait</Bouton>
      {:else if accord.genre === 'souvenir'}
        <span>
          Cette conversation a lu autre chose que toi (fichier, page, outil) : vérifie que ça vient bien de toi.
        </span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Accepter</Bouton>
      {:else if accord.genre === 'competence'}
        <span>Lis tout : le modèle suivra ces instructions. Tu pourras les modifier dans « Compétences ».</span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Enregistrer</Bouton>
      {:else if accord.genre === 'extension'}
        <span>
          Ce serveur reçoit ceci et agit avec tes droits. « Toujours ici » laisse passer cet outil dans cette conversation.
        </span>
        <Bouton genre="discret" petit onclick={() => void repondre('non')}>Refuser</Bouton>
        <Bouton petit onclick={() => void repondre('toujours')}>Toujours ici</Bouton>
        <Bouton genre="principal" petit onclick={() => void repondre('oui')}>Appeler</Bouton>
      {:else if accord.commande !== null}
        <span>
          {accord.genre === 'verification'
            ? 'Des écritures sont parties sans que tu les voies : cette commande exécuterait ce code.'
            : accord.genre === 'linux'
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
  .choix {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .autre input {
    width: 100%;
    margin-top: 10px;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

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
