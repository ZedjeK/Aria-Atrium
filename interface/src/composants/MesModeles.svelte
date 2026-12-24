<!--
  L'onglet « Modèles » : les GGUF trouvés, lus là où ils sont, et les dossiers où l'appli cherche. Un clic sur un modèle
  ouvre sa fiche.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import {
    ASavoir,
    Bouton,
    Dialogue,
    Panneau,
    TacheEnCours,
    choisirDossier,
    messageErreur,
    octetsLisibles,
    taches,
  } from 'aria-interface';
  import {
    ajouterDossierModeles,
    apercuSuppressionModele,
    definirModeleDefaut,
    listerModeles,
    rangerModeles,
    retirerDossierModeles,
    supprimerModele,
    type Inventaire,
    type Modele,
  } from '../api';
  import { chat } from '../lib/chat.svelte';
  import { charger, decharger, modele as etat, relire, retenirListe } from '../lib/modele.svelte';
  import ReglagesModele from './ReglagesModele.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let inventaire = $state.raw<Inventaire | null>(null);
  let occupe = $state(false);
  /** Pourquoi la liste n'a pas pu se lire (un `modeles.json` illisible, par exemple) : sans lui, la page attendrait sans fin. */
  let echecListe = $state('');

  async function faire(action: () => Promise<Inventaire>) {
    occupe = true;
    try {
      inventaire = await action();
      // Le bandeau du bas portait cet échec : il part avec lui, sans effacer un autre message.
      if (echecListe) signaler('');
      echecListe = '';
      retenirListe(inventaire.modeles);
    } catch (e) {
      echecListe = messageErreur(e);
      signaler(echecListe, true);
    } finally {
      occupe = false;
    }
  }

  /** Les modèles encore dans le dossier de la 0.27, qui est aussi celui des données de l'appli. */
  const anciens = $derived(inventaire?.modeles.filter((m) => m.source === 'Pilote 0.27') ?? []);
  let confirmer = $state(false);
  let rangement = $state('');

  async function ranger() {
    confirmer = false;
    occupe = true;
    try {
      rangement = await rangerModeles();
    } catch (e) {
      signaler(messageErreur(e), true);
    } finally {
      occupe = false;
    }
    await faire(listerModeles);
  }

  async function ajouter() {
    try {
      const chemin = await choisirDossier('Choisir un dossier de modèles');
      if (chemin !== null) await faire(() => ajouterDossierModeles(chemin));
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  /** Le modèle à supprimer, avec les fichiers qui partiraient. */
  let aSupprimer = $state.raw<{ modele: Modele; fichiers: { nom: string; taille: number }[] } | null>(null);

  async function demanderSuppression(modele: Modele) {
    try {
      aSupprimer = { modele, fichiers: await apercuSuppressionModele(modele.chemin) };
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function supprimer(modele: Modele) {
    aSupprimer = null;
    occupe = true;
    try {
      const { inventaire: lus, reste } = await supprimerModele(modele.chemin);
      inventaire = lus;
      echecListe = '';
      retenirListe(lus.modeles);
      signaler(reste ?? `${modele.nom} est à la Corbeille.`, reste !== null);
    } catch (e) {
      // Un refus de la Corbeille n'est pas un échec de la liste : elle reste telle quelle.
      signaler(messageErreur(e), true);
    } finally {
      occupe = false;
    }
  }

  /** Le modèle dont la fiche est ouverte. */
  let fiche = $state.raw<Modele | null>(null);

  function fermerFiche() {
    fiche = null;
    void faire(listerModeles);
  }

  async function mettreParDefaut(choisi: Modele) {
    await faire(() => definirModeleDefaut(choisi.chemin));
  }

  onMount(() => {
    void relire();
    void faire(listerModeles);
  });
</script>

{#if fiche}
  <ReglagesModele modele={fiche} fermer={fermerFiche} {signaler} />
{:else}
<ASavoir>Tes modèles sont lus là où ils sont : rien n'est déplacé ni supprimé sans ton accord.</ASavoir>

<Panneau titre={inventaire ? `Mes modèles (${inventaire.modeles.length})` : 'Mes modèles'} accentue>
  {#if !inventaire && echecListe}
    <p class="erreur" role="alert">{echecListe}</p>
    <Bouton petit desactive={occupe} onclick={() => void faire(listerModeles)}>Réessayer</Bouton>
  {:else if !inventaire}
    <p class="discret">Recherche des modèles…</p>
  {:else if inventaire.modeles.length === 0}
    <p class="discret">Aucun modèle trouvé. Ajoute le dossier qui contient tes fichiers GGUF.</p>
  {:else}
    {#each Object.values(taches).filter((t) => t.libelle === 'Chargement du modèle') as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    {#if etat.erreur}<p class="erreur" role="alert">{etat.erreur}</p>{/if}
    <ul class="modeles">
      {#each inventaire.modeles as modele (modele.chemin)}
        {@const charge = etat.charge?.chemin === modele.chemin}
        <li title={modele.chemin}>
          <div class="texte">
          <button type="button" class="nom" onclick={() => (fiche = modele)}>{modele.nom}</button>
          <span class="detail">
            {octetsLisibles(modele.taille)} · {modele.fork ? 'fork PrismML' : 'llama.cpp'}{modele.vision
              ? ' · vision'
              : ''}{modele.contexte ? ` · contexte ${modele.contexte.toLocaleString('fr-FR')}` : ''} · {modele.source}{modele.contexteChoisi
              ? ` · réglé à ${modele.contexteChoisi.toLocaleString('fr-FR')}`
              : ''}
          </span>
          {#if modele.probleme}<span class="probleme">{modele.probleme}</span>{/if}
          </div>
          <Bouton genre="discret" petit onclick={() => (fiche = modele)}>Régler</Bouton>
          {#if modele.defaut}
            <span class="charge">par défaut</span>
          {:else}
            <Bouton genre="discret" petit desactive={occupe} onclick={() => void mettreParDefaut(modele)}>
              Par défaut
            </Bouton>
          {/if}
          {#if charge && etat.charge?.pret}
            <span class="charge">chargé</span>
            <Bouton petit desactive={chat.moteurOccupe} onclick={() => void decharger()}>Décharger</Bouton>
          {:else}
            <Bouton
              petit
              desactive={etat.enCours !== null || chat.moteurOccupe || modele.probleme !== null}
              onclick={() => void charger(modele.chemin)}
            >
              {etat.enCours === modele.chemin ? 'Chargement…' : 'Charger'}
            </Bouton>
          {/if}
          <Bouton
            genre="discret"
            petit
            desactive={occupe || charge || etat.enCours === modele.chemin}
            onclick={() => void demanderSuppression(modele)}
          >
            Supprimer
          </Bouton>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="actions">
    <Bouton genre="discret" desactive={occupe} onclick={() => void faire(listerModeles)}>Actualiser</Bouton>
    <Bouton genre="principal" desactive={occupe} onclick={() => void ajouter()}>Ajouter un dossier</Bouton>
  </div>
</Panneau>

{#if anciens.length > 0}
  <Panneau titre="Modèles encore dans la 0.27">
    <p>
      {anciens.length} modèle(s), {octetsLisibles(anciens.reduce((total, m) => total + m.taille, 0))}, sont encore dans le
      dossier de la 0.27 (<code>.Aria-Pilote</code>) : les ranger ici les garde, même si tu supprimes un jour ce dossier.
    </p>
    <div class="actions">
      <Bouton desactive={occupe} onclick={() => (confirmer = true)}>Ranger dans le dossier commun</Bouton>
    </div>
  </Panneau>
{/if}
{#if rangement}<p class="discret" role="status">{rangement}</p>{/if}

{#if aSupprimer}
  {@const cible = aSupprimer}
  <Dialogue titre={`Supprimer ${cible.modele.nom}`} fermer={() => (aSupprimer = null)}>
    <ASavoir>
      Ce modèle est dans « {cible.modele.source} » : les autres applis qui s'en servent le perdront aussi. La place se
      libère quand tu vides la Corbeille.
    </ASavoir>
    <Panneau titre="Ce qui part à la Corbeille" accentue>
      <ul class="liste-simple">
        {#each cible.fichiers as fichier (fichier.nom)}
          <li><span class="code">{fichier.nom}</span> ({octetsLisibles(fichier.taille)})</li>
        {/each}
      </ul>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aSupprimer = null)}>Annuler</Bouton>
      <Bouton genre="principal" onclick={() => void supprimer(cible.modele)}>Mettre à la Corbeille</Bouton>
    {/snippet}
  </Dialogue>
{/if}

{#if confirmer}
  <Dialogue titre="Ranger les modèles dans le dossier commun" fermer={() => (confirmer = false)}>
    <ASavoir>Ferme d'abord la 0.27 si elle tourne : un fichier ouvert ne se déplace pas.</ASavoir>
    <Panneau titre="Ce qui va se passer" accentue>
      <ul class="liste-simple">
        <li>Les fichiers de <span class="code">models\</span> de la 0.27 vont dans <span class="code">.Aria\modeles</span>.</li>
        <li>Le nouveau dossier est ajouté aux réglages de la 0.27, après une copie : elle retrouve ses modèles.</li>
        <li>Rien n'est supprimé, et aucun fichier déjà là n'est remplacé.</li>
      </ul>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (confirmer = false)}>Annuler</Bouton>
      <Bouton genre="principal" onclick={() => void ranger()}>Ranger</Bouton>
    {/snippet}
  </Dialogue>
{/if}

{#if inventaire}
  <Panneau titre="Dossiers de modèles">
    <ul class="dossiers">
      {#each inventaire.sources as source (source.chemin)}
        <li>
          <div>
            <span class="nom">{source.nom}</span>
            <span class="detail code">{source.chemin}{source.presente ? '' : ' (absent)'}</span>
          </div>
          {#if source.ajoutee}
            <Bouton genre="discret" petit onclick={() => void faire(() => retirerDossierModeles(source.chemin))}>
              Retirer
            </Bouton>
          {/if}
        </li>
      {/each}
    </ul>
  </Panneau>
{/if}
{/if}

<style>
  ul {
    display: flex;
    flex-direction: column;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .liste-simple {
    gap: 6px;
    padding-left: 18px;
    list-style: disc;
  }

  .modeles li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 8px 0;
    border-bottom: 1px solid var(--ligne);
  }

  /* Sous cette largeur, le nom garde sa ligne et les boutons passent dessous. */
  .texte {
    display: flex;
    flex: 1 1 240px;
    flex-direction: column;
    min-width: 0;
  }

  button.nom {
    align-self: flex-start;
    border: 0;
    padding: 0;
    background: none;
    color: var(--texte);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  button.nom:hover,
  button.nom:focus-visible {
    color: var(--cyan);
  }

  .charge {
    color: var(--cyan);
    font-size: 12.5px;
  }

  .erreur {
    color: var(--rouge);
    overflow-wrap: anywhere;
  }

  .dossiers li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 0;
  }

  .dossiers div {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .nom {
    overflow-wrap: anywhere;
  }

  .detail {
    color: var(--texte-2);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }

  .probleme {
    color: var(--ambre);
    font-size: 12.5px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 14px;
  }
</style>
