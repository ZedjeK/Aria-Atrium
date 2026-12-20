<!--
  La liste des conversations : « Nouvelle », « Section », la recherche, puis les parties repliables. Une conversation
  se range en la glissant sur le titre d'une partie ; le bouton « ⋯ » ou un clic droit ouvre les autres gestes.

  Le glisser suit la souris par les événements de pointeur : celui du navigateur est pris par le dépôt de fichiers.
-->
<script lang="ts">
  import { Bouton, Dialogue } from 'aria-interface';
  import type { Changement, ChangementSection, Conversation } from '../api';
  import { deposer, grouper, sections } from '../lib/classement';
  import { vue } from '../lib/vue.svelte';

  interface Props {
    conversations: Conversation[];
    choisie: number | null;
    /** La conversation où l'agent attend ton accord. */
    attend: number | null;
    /** Les conversations où une réponse arrive. */
    repondent: number[];
    choisir: (id: number) => void;
    nouvelle: () => Promise<void> | void;
    classer: (id: number, changement: Changement) => Promise<void> | void;
    /** Les sections créées, même vides. */
    creees: string[];
    gererSection: (changement: ChangementSection) => void;
    supprimer: (id: number) => void;
  }

  let { conversations, choisie, attend, repondent, choisir, nouvelle, classer, creees, gererSection, supprimer }: Props = $props();

  /** La conversation qu'on glisse, où est la souris, et la partie survolée. */
  let glisse = $state<{ conversation: Conversation; x: number; y: number; cible: string | null } | null>(null);
  let appui: { conversation: Conversation; x: number; y: number } | null = null;
  /** Le clic qui suit un glisser ne doit pas ouvrir la conversation. */
  let vientDeGlisser = false;

  const groupes = $derived(grouper(conversations, vue.recherche, creees, glisse !== null));

  let menuSection = $state<{ nom: string; x: number; y: number } | null>(null);
  let aSupprimer = $state<Conversation | null>(null);

  function appuyer(conversation: Conversation, evenement: PointerEvent) {
    if (evenement.button === 0) appui = { conversation, x: evenement.clientX, y: evenement.clientY };
  }

  function bouger(evenement: PointerEvent) {
    const depart = glisse?.conversation ?? appui?.conversation;
    if (!depart) return;
    // Un clic qui tremble reste un clic.
    if (!glisse && appui && Math.hypot(evenement.clientX - appui.x, evenement.clientY - appui.y) < 6) return;
    const partie = document.elementFromPoint(evenement.clientX, evenement.clientY)?.closest('[data-partie]');
    glisse = {
      conversation: depart,
      x: evenement.clientX,
      y: evenement.clientY,
      cible: partie?.getAttribute('data-partie') ?? null,
    };
  }

  async function lacher() {
    const fin = glisse;
    appui = null;
    glisse = null;
    if (!fin) return;
    vientDeGlisser = true;
    setTimeout(() => (vientDeGlisser = false));
    if (fin.cible === null) return;
    for (const geste of deposer(fin.conversation, fin.cible)) await classer(fin.conversation.id, geste);
  }

  let menu = $state<{ conversation: Conversation; x: number; y: number } | null>(null);
  /** `id` null : une section créée ou renommée sans conversation. */
  let saisie = $state<{ genre: 'titre' | 'section'; id: number | null; ancien?: string; texte: string } | null>(null);

  function ouvrirMenu(conversation: Conversation, evenement: MouseEvent) {
    evenement.preventDefault();
    evenement.stopPropagation();
    const cible = (evenement.currentTarget as HTMLElement).getBoundingClientRect();
    // Un seul menu à la fois : le clic est arrêté ici, donc celui d'une section ne se fermerait pas tout seul.
    menuSection = null;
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
    if (saisie.id === null) {
      gererSection(
        saisie.ancien === undefined
          ? { action: 'creer', nom: saisie.texte }
          : { action: 'renommer', ancien: saisie.ancien, nom: saisie.texte },
      );
    } else {
      void classer(
        saisie.id,
        saisie.genre === 'titre'
          ? { action: 'renommer', titre: saisie.texte }
          : { action: 'ranger', section: saisie.texte },
      );
    }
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
  onclick={() => {
    menu = null;
    menuSection = null;
  }}
  onresize={() => (menu = null)}
  onpointermove={bouger}
  onpointerup={() => void lacher()}
  onpointercancel={() => {
    appui = null;
    glisse = null;
  }}
  onkeydown={(e) => {
    if (e.key !== 'Escape') return;
    menu = null;
    menuSection = null;
    appui = null;
    glisse = null;
  }}
/>

<section class="liste" aria-label="Conversations">
  <div class="haut">
    <div class="boutons">
      <Bouton petit onclick={nouvelle}>Nouvelle</Bouton>
      <Bouton petit genre="discret" onclick={() => (saisie = { genre: 'section', id: null, texte: '' })}>+ Section</Bouton>
    </div>
    <input type="search" placeholder="Chercher" aria-label="Chercher une conversation" bind:value={vue.recherche} />
  </div>

  <div class="parties">
    {#each groupes as groupe (groupe.cle)}
      {@const replie = vue.replies[groupe.cle] === true && vue.recherche.trim() === ''}
      <div class="entete" data-partie={groupe.cle} class:cible={glisse?.cible === groupe.cle}>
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
        {#if groupe.cle.startsWith('section:')}
          <button
            type="button"
            class="plus"
            aria-label={`Gérer la section ${groupe.titre}`}
            aria-haspopup="menu"
            onclick={(e) => {
              e.stopPropagation();
              const cadre = e.currentTarget.getBoundingClientRect();
              menu = null;
              menuSection = { nom: groupe.titre, x: cadre.left, y: cadre.bottom };
            }}>⋯</button
          >
        {/if}
      </div>
      {#if !replie}
        <ul data-partie={groupe.cle}>
          {#each groupe.conversations as conversation (conversation.id)}
            <li class:active={conversation.id === choisie}>
              <button
                type="button"
                class="titre"
                title={conversation.titre}
                aria-current={conversation.id === choisie ? 'true' : undefined}
                onpointerdown={(e) => appuyer(conversation, e)}
                onclick={() => {
                  if (!vientDeGlisser) choisir(conversation.id);
                }}
                oncontextmenu={(e) => ouvrirMenu(conversation, e)}>{conversation.titre}</button
              >
              {#if conversation.id === attend}
                <span class="attend">accord ?</span>
              {:else if repondent.includes(conversation.id)}
                <span class="repond" title="Une réponse arrive">…</span>
              {/if}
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
</section>

{#if menu}
  {@const courante = menu.conversation}
  <div class="menu" role="menu" style:left={`${menu.x}px`} style:top={`${menu.y}px`} use:garderVisible>
    <button type="button" role="menuitem" onclick={() => faire({ action: 'epingler', valeur: !courante.epinglee })}>
      {courante.epinglee ? 'Désépingler' : 'Épingler'}
    </button>
    {#each sections(conversations, creees).filter((s) => s !== courante.section) as section (section)}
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
    <button
      type="button"
      role="menuitem"
      class="supprimer"
      onclick={() => {
        aSupprimer = courante;
        menu = null;
      }}
    >
      Supprimer…
    </button>
  </div>
{/if}

{#if menuSection}
  {@const nom = menuSection.nom}
  <div class="menu" role="menu" style:left={`${menuSection.x}px`} style:top={`${menuSection.y}px`} use:garderVisible>
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        saisie = { genre: 'section', id: null, ancien: nom, texte: nom };
        menuSection = null;
      }}
    >
      Renommer la section…
    </button>
    <button
      type="button"
      role="menuitem"
      onclick={() => {
        gererSection({ action: 'retirer', nom });
        menuSection = null;
      }}
    >
      Retirer la section
    </button>
  </div>
{/if}

{#if glisse}
  <div class="fantome" style:left={`${glisse.x + 10}px`} style:top={`${glisse.y + 6}px`} aria-hidden="true">
    {glisse.conversation.titre}
  </div>
{/if}

{#if aSupprimer}
  {@const cible = aSupprimer}
  <Dialogue titre="Supprimer la conversation" fermer={() => (aSupprimer = null)}>
    <p>« {cible.titre} » et ses pièces jointes seront supprimées. Les fichiers écrits par l'agent et ses artefacts restent.</p>
    <p class="vide">Une copie du fil reste dans les sauvegardes : la restaurer depuis le « Journal » la fait revenir.</p>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          // Lu avant de fermer : `cible` se vide avec le dialogue.
          const { id } = cible;
          aSupprimer = null;
          supprimer(id);
        }}
      >
        Supprimer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

{#if saisie}
  <Dialogue
    titre={saisie.genre === 'titre' ? 'Renommer la conversation' : saisie.ancien ? 'Renommer la section' : 'Nouvelle section'}
    fermer={() => (saisie = null)}
  >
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
  /* Le menu du socle est déjà un panneau, et il défile seul : la liste n'a ni cadre ni fond à elle. Un filet sur toute
     la largeur la sépare des pages, comme celui qui précède le Journal. */
  .liste {
    display: flex;
    flex-direction: column;
    padding-top: 12px;
    border-top: 1px solid var(--ligne);
  }

  .haut {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 12px 10px;
  }

  .haut input {
    width: 100%;
    font-size: 13px;
  }

  .parties {
    padding-bottom: 8px;
  }

  button {
    border: 0;
    background: none;
    color: var(--texte);
    font-family: var(--police);
    cursor: pointer;
  }

  .boutons {
    display: flex;
    gap: 8px;
  }

  .entete {
    display: flex;
    align-items: flex-end;
  }

  .entete.cible {
    background: color-mix(in srgb, var(--cyan) 16%, transparent);
    outline: 1px dashed var(--cyan);
  }

  .fantome {
    position: fixed;
    z-index: 20;
    max-width: 220px;
    overflow: hidden;
    border: 1px solid var(--cyan);
    padding: 4px 10px;
    background: var(--panneau);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
    pointer-events: none;
  }

  .menu button.supprimer {
    color: var(--rouge);
  }

  .titre {
    touch-action: none;
    user-select: none;
  }

  .partie {
    flex: 1;
    min-width: 0;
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

  .repond {
    flex: none;
    color: var(--cyan);
    font-size: 13px;
  }

  .attend {
    flex: none;
    color: var(--orange);
    font-size: 11px;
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
