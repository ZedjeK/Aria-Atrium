<!--
  La liste des conversations : « Nouvelle », la recherche, puis les parties repliables. Le bouton « ⋯ » ou un clic
  droit ouvre les gestes de classement.
-->
<script lang="ts">
  import { Bouton, Dialogue } from 'aria-interface';
  import type { Changement, Conversation } from '../api';
  import { grouper, sections } from '../lib/classement';
  import { vue } from '../lib/vue.svelte';

  interface Props {
    conversations: Conversation[];
    choisie: number | null;
    nouvelle: () => void;
    classer: (id: number, changement: Changement) => void;
  }

  let { conversations, choisie, nouvelle, classer }: Props = $props();

  const groupes = $derived(grouper(conversations, vue.recherche));

  let menu = $state<{ conversation: Conversation; x: number; y: number } | null>(null);
  let saisie = $state<{ genre: 'titre' | 'section'; id: number; texte: string } | null>(null);

  function ouvrirMenu(conversation: Conversation, evenement: MouseEvent) {
    evenement.preventDefault();
    evenement.stopPropagation();
    const cible = (evenement.currentTarget as HTMLElement).getBoundingClientRect();
    // Au clavier, le clic n'a pas de position : le menu s'ouvre sous le bouton.
    menu = { conversation, x: evenement.clientX || cible.left, y: evenement.clientY || cible.bottom };
  }

  function faire(changement: Changement) {
    if (menu) classer(menu.conversation.id, changement);
    menu = null;
  }

  function demander(genre: 'titre' | 'section') {
    if (menu) {
      const texte = genre === 'titre' ? menu.conversation.titre : '';
      saisie = { genre, id: menu.conversation.id, texte };
    }
    menu = null;
  }

  function valider(evenement: SubmitEvent) {
    evenement.preventDefault();
    if (!saisie || !saisie.texte.trim()) return;
    classer(
      saisie.id,
      saisie.genre === 'titre'
        ? { action: 'renommer', titre: saisie.texte }
        : { action: 'ranger', section: saisie.texte },
    );
    saisie = null;
  }

  /** Le menu reste dans la fenêtre : il remonte ou se décale s'il dépasserait. */
  function garderVisible(noeud: HTMLElement) {
    const cadre = noeud.getBoundingClientRect();
    if (cadre.right > window.innerWidth) noeud.style.left = `${Math.max(4, window.innerWidth - cadre.width - 4)}px`;
    if (cadre.bottom > window.innerHeight) noeud.style.top = `${Math.max(4, window.innerHeight - cadre.height - 4)}px`;
    noeud.querySelector('button')?.focus();
  }

  /** Après le dialogue du socle, qui donne d'abord le curseur à son cadre. */
  const prendreLeCurseur = (champ: HTMLInputElement) => void setTimeout(() => champ.select());
</script>

<svelte:window
  onclick={() => (menu = null)}
  onresize={() => (menu = null)}
  onkeydown={(e) => {
    if (e.key === 'Escape') menu = null;
  }}
/>

<aside class="liste" aria-label="Conversations">
  <div class="haut">
    <Bouton petit onclick={nouvelle}>Nouvelle</Bouton>
    <input type="search" placeholder="Chercher" aria-label="Chercher une conversation" bind:value={vue.recherche} />
  </div>

  <div class="parties">
    {#each groupes as groupe (groupe.cle)}
      {@const replie = vue.replies[groupe.cle] === true && vue.recherche.trim() === ''}
      <button
        type="button"
        class="partie"
        aria-expanded={!replie}
        onclick={() => (vue.replies[groupe.cle] = vue.replies[groupe.cle] !== true)}
      >
        <span aria-hidden="true">{replie ? '▸' : '▾'}</span>
        <span class="nom">{groupe.titre}</span>
        <span class="code">{groupe.conversations.length}</span>
      </button>
      {#if !replie}
        <ul>
          {#each groupe.conversations as conversation (conversation.id)}
            <li class:active={conversation.id === choisie}>
              <button
                type="button"
                class="titre"
                title={conversation.titre}
                aria-current={conversation.id === choisie ? 'true' : undefined}
                onclick={() => (vue.choisie = conversation.id)}
                oncontextmenu={(e) => ouvrirMenu(conversation, e)}>{conversation.titre}</button
              >
              <button
                type="button"
                class="plus"
                aria-label={`Classer la conversation ${conversation.titre}`}
                aria-haspopup="menu"
                onclick={(e) => ouvrirMenu(conversation, e)}>⋯</button
              >
            </li>
          {/each}
        </ul>
      {/if}
    {:else}
      <p class="vide">{vue.recherche.trim() ? 'Aucune conversation trouvée.' : 'Aucune conversation.'}</p>
    {/each}
  </div>
</aside>

{#if menu}
  {@const courante = menu.conversation}
  <div class="menu" role="menu" style:left={`${menu.x}px`} style:top={`${menu.y}px`} use:garderVisible>
    <button type="button" role="menuitem" onclick={() => faire({ action: 'epingler', valeur: !courante.epinglee })}>
      {courante.epinglee ? 'Désépingler' : 'Épingler'}
    </button>
    {#each sections(conversations).filter((s) => s !== courante.section) as section (section)}
      <button type="button" role="menuitem" onclick={() => faire({ action: 'ranger', section })}>
        Ranger dans « {section} »
      </button>
    {/each}
    <button type="button" role="menuitem" onclick={() => demander('section')}>Nouvelle section…</button>
    {#if courante.section !== null}
      <button type="button" role="menuitem" onclick={() => faire({ action: 'ranger', section: null })}>
        Retirer de la section
      </button>
    {/if}
    <button type="button" role="menuitem" onclick={() => demander('titre')}>Renommer…</button>
    <button type="button" role="menuitem" onclick={() => faire({ action: 'archiver', valeur: !courante.archivee })}>
      {courante.archivee ? 'Sortir des archives' : 'Archiver'}
    </button>
  </div>
{/if}

{#if saisie}
  <Dialogue titre={saisie.genre === 'titre' ? 'Renommer la conversation' : 'Nouvelle section'} fermer={() => (saisie = null)}>
    <form id="saisie-classement" onsubmit={valider}>
      <label>
        {saisie.genre === 'titre' ? 'Titre' : 'Nom de la section'}
        <input
          type="text"
          maxlength={saisie.genre === 'titre' ? 120 : 60}
          bind:value={saisie.texte}
          use:prendreLeCurseur
        />
      </label>
    </form>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (saisie = null)}>Annuler</Bouton>
      <!-- Le bouton est hors du formulaire : il le valide par ce clic, la touche Entrée par le formulaire. -->
      <Bouton
        genre="principal"
        desactive={!saisie?.texte.trim()}
        onclick={() => (document.getElementById('saisie-classement') as HTMLFormElement).requestSubmit()}
      >
        Valider
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  .liste {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border: 1px solid var(--ligne);
    background: var(--panneau);
  }

  .haut {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
  }

  .haut input {
    width: 100%;
    font-size: 13px;
  }

  .parties {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: 8px;
  }

  button {
    border: 0;
    background: none;
    color: var(--texte);
    font-family: var(--police);
    cursor: pointer;
  }

  .partie {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 10px 12px 3px;
    color: var(--texte-2);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-align: left;
    text-transform: uppercase;
  }

  .partie .nom {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    border-left: 3px solid transparent;
  }

  li.active {
    border-left-color: var(--cyan);
    background: color-mix(in srgb, var(--cyan) 7%, transparent);
  }

  .titre {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    padding: 5px 4px 5px 10px;
    font-size: 13px;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  li.active .titre {
    color: var(--cyan);
  }

  .plus {
    padding: 2px 10px;
    color: var(--texte-2);
    opacity: 0.55;
  }

  li:hover .plus,
  .plus:focus-visible {
    opacity: 1;
  }

  .vide {
    margin: 12px;
    color: var(--texte-2);
    font-size: 13px;
  }

  .menu {
    position: fixed;
    z-index: 15;
    display: flex;
    flex-direction: column;
    min-width: 200px;
    max-width: 280px;
    max-height: calc(100vh - 8px);
    overflow-y: auto;
    padding: 4px 0;
    border: 1px solid var(--cyan);
    background: var(--panneau);
  }

  .menu button {
    flex: none;
    overflow: hidden;
    padding: 7px 14px;
    font-size: 13px;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .menu button:hover,
  .menu button:focus-visible {
    background: color-mix(in srgb, var(--cyan) 10%, transparent);
    outline: none;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
</style>
