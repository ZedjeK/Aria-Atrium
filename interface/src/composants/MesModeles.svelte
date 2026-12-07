<!--
  L'onglet « Mes modèles » : les GGUF trouvés, lus là où ils sont, et les dossiers où l'appli cherche.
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
    definirModeleDefaut,
    listerModeles,
    rangerModeles,
    retirerDossierModeles,
    type Inventaire,
    type Modele,
  } from '../api';
  import { charger, decharger, modele as etat, relire, retenirListe } from '../lib/modele.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let inventaire = $state.raw<Inventaire | null>(null);
  let occupe = $state(false);

  async function faire(action: () => Promise<Inventaire>) {
    occupe = true;
    try {
      inventaire = await action();
      retenirListe(inventaire.modeles);
    } catch (e) {
      signaler(messageErreur(e), true);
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

  const contextes = [4096, 8192, 16384, 32768, 50176, 65536, 131072];

  async function mettreParDefaut(choisi: Modele) {
    await faire(() => definirModeleDefaut(choisi.chemin));
  }

  onMount(() => {
    void relire();
    void faire(listerModeles);
  });
</script>

<ASavoir>Tes modèles sont lus là où ils sont : rien n'est déplacé sans ton accord, et rien n'est supprimé.</ASavoir>

<Panneau titre={inventaire ? `Mes modèles (${inventaire.modeles.length})` : 'Mes modèles'} accentue>
  {#if !inventaire}
    <p class="discret">Recherche des modèles…</p>
  {:else if inventaire.modeles.length === 0}
    <p class="discret">Aucun modèle trouvé. Ajoute le dossier qui contient tes fichiers GGUF.</p>
  {:else}
    <label class="contexte">
      Contexte au chargement
      <select bind:value={etat.contexte}>
        <option value={0}>Celui du modèle (65 536 d'office)</option>
        {#each contextes as taille (taille)}
          <option value={taille}>{taille.toLocaleString('fr-FR')}</option>
        {/each}
      </select>
    </label>
    {#each Object.values(taches).filter((t) => t.libelle === 'Chargement du modèle') as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    {#if etat.erreur}<p class="erreur" role="alert">{etat.erreur}</p>{/if}
    <ul class="modeles">
      {#each inventaire.modeles as modele (modele.chemin)}
        {@const charge = etat.charge?.chemin === modele.chemin}
        <li title={modele.chemin}>
          <div class="texte">
          <span class="nom">{modele.nom}</span>
          <span class="detail">
            {octetsLisibles(modele.taille)} · {modele.fork ? 'fork PrismML' : 'llama.cpp'}{modele.vision
              ? ' · vision'
              : ''}{modele.contexte ? ` · contexte ${modele.contexte.toLocaleString('fr-FR')}` : ''} · {modele.source}{modele.contexteChoisi
              ? ` · chargé avec ${modele.contexteChoisi.toLocaleString('fr-FR')}`
              : ''}
          </span>
          {#if modele.probleme}<span class="probleme">{modele.probleme}</span>{/if}
          </div>
          {#if modele.defaut}
            <span class="charge">par défaut</span>
          {:else}
            <Bouton genre="discret" petit desactive={occupe} onclick={() => void mettreParDefaut(modele)}>
              Par défaut
            </Bouton>
          {/if}
          {#if charge && etat.charge?.pret}
            <span class="charge">chargé</span>
            <Bouton petit onclick={() => void decharger()}>Décharger</Bouton>
          {:else}
            <Bouton
              petit
              desactive={etat.enCours !== null || modele.probleme !== null}
              onclick={() => void charger(modele.chemin)}
            >
              {etat.enCours === modele.chemin ? 'Chargement…' : 'Charger'}
            </Bouton>
          {/if}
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
      {anciens.length} modèle(s), {octetsLisibles(anciens.reduce((total, m) => total + m.taille, 0))}, sont dans le dossier
      de données de Pilote : désinstaller en effaçant les données les emporterait.
    </p>
    <div class="actions">
      <Bouton desactive={occupe} onclick={() => (confirmer = true)}>Ranger dans le dossier commun</Bouton>
    </div>
  </Panneau>
{/if}
{#if rangement}<p class="discret" role="status">{rangement}</p>{/if}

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
    align-items: center;
    gap: 12px;
    padding: 8px 0;
    border-bottom: 1px solid var(--ligne);
  }

  .texte {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .contexte {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--texte-2);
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
