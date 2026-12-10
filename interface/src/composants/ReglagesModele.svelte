<!--
  La fiche d'un modèle : son seul réglage, du contexte aux options du moteur, chacune commentée. Un champ vide laisse
  faire.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, messageErreur } from 'aria-interface';
  import { enregistrerReglageModele, lireReglageModele, type Modele, type Reglage, type ReglageModele } from '../api';
  import { demandeRechargement, grouper, remplis, siVide } from '../lib/fiche';
  import { chat } from '../lib/chat.svelte';
  import { charger, lireListe, modele as etat } from '../lib/modele.svelte';

  interface Props {
    modele: Modele;
    fermer: () => void;
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { modele, fermer, signaler }: Props = $props();

  const TAILLES = [4096, 8192, 16384, 32768, 50176, 65536, 131072, 262144];

  let lu = $state.raw<ReglageModele | null>(null);
  let contexte = $state(65536);
  let valeurs = $state<Record<string, string>>({});
  let recherche = $state('');

  const charge = $derived(etat.charge?.chemin === modele.chemin);
  const groupes = $derived(lu ? grouper(lu.reglages, valeurs, recherche) : []);
  const tailles = $derived(
    [...new Set([...TAILLES.filter((t) => !lu?.contexteMax || t <= lu.contexteMax), contexte])].sort((a, b) => a - b),
  );
  const regles = $derived(Object.keys(remplis(valeurs)).length);
  const aRecharger = $derived(
    lu !== null && (contexte !== lu.contexte || demandeRechargement(lu.valeurs, remplis(valeurs))),
  );

  async function lire() {
    try {
      lu = await lireReglageModele(modele.chemin);
      contexte = lu.contexte;
      valeurs = { ...lu.valeurs };
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function enregistrer(puisRecharger = false) {
    try {
      await enregistrerReglageModele(modele.chemin, contexte, remplis($state.snapshot(valeurs)));
      const recharge = puisRecharger && charge;
      signaler(
        charge && aRecharger && !recharge
          ? 'Enregistré. Les options du moteur attendront le prochain chargement.'
          : 'Enregistré.',
      );
      await lire();
      await lireListe();
      if (recharge) await charger(modele.chemin);
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  onMount(() => void lire());
</script>

<div class="entete">
  <Bouton petit genre="discret" onclick={fermer}>← Mes modèles</Bouton>
  <h2>{modele.nom}</h2>
</div>

<ASavoir>
  Un seul réglage par modèle. Un champ vide laisse faire. Les réglages de réponse servent dès l'enregistrement, les
  options du moteur au chargement. Le réseau, les clés, les outils du moteur et les fichiers ne se règlent pas ici.
</ASavoir>

{#if !lu}
  <p>Lecture des réglages…</p>
{:else}
  <input type="search" placeholder="Chercher un réglage" aria-label="Chercher un réglage" bind:value={recherche} />

  {#snippet champ(reglage: Reglage)}
    <div class="champ" class:regle={!!valeurs[reglage.cle]}>
      <label for={reglage.cle}>{reglage.titre}</label>
      {#if reglage.forme === 'choix' || reglage.forme === 'bascule' || reglage.forme === 'drapeau'}
        <select id={reglage.cle} bind:value={() => valeurs[reglage.cle] ?? '', (v) => (valeurs[reglage.cle] = v)}>
          <option value="">{siVide(reglage)}</option>
          {#if reglage.forme === 'choix'}
            {#each reglage.choix ?? [] as valeur (valeur)}
              <option value={valeur}>{valeur}</option>
            {/each}
          {:else if reglage.forme === 'bascule'}
            <option value="oui">Oui</option>
            <option value="non">Non</option>
          {:else}
            <option value="oui">Activé</option>
          {/if}
        </select>
      {:else}
        <input
          id={reglage.cle}
          type="text"
          inputmode={reglage.forme === 'liste' ? 'text' : 'decimal'}
          placeholder={siVide(reglage)}
          bind:value={() => valeurs[reglage.cle] ?? '', (v) => (valeurs[reglage.cle] = v)}
        />
      {/if}
      <small>{reglage.aide}</small>
      {#if reglage.attention}<small class="attention">Attention : {reglage.attention}</small>{/if}
      <small class="code">{reglage.cle}</small>
    </div>
  {/snippet}

  <Panneau titre="Contexte" accentue>
    <div class="champ">
      <label for="contexte">Taille du contexte (tokens)</label>
      <select id="contexte" bind:value={contexte}>
        {#each tailles as taille (taille)}
          <option value={taille}>{taille.toLocaleString('fr-FR')}</option>
        {/each}
      </select>
      <small>
        Ce que le modèle garde en tête : conversation, fichiers, pages.{lu.contexteMax
          ? ` Ce modèle va jusqu'à ${lu.contexteMax.toLocaleString('fr-FR')}.`
          : ''}
      </small>
      <small class="attention">
        Attention : plus grand prend plus de mémoire vidéo ; si elle manque, le modèle déborde en mémoire vive et ralentit
        fortement.
      </small>
    </div>
  </Panneau>

  {#each groupes as groupe (groupe.titre)}
    <Panneau titre={groupe.titre}>
      <div class="champs">
        {#each groupe.essentiels as reglage (reglage.cle)}{@render champ(reglage)}{/each}
      </div>
      {#if groupe.avances.length > 0}
        <details open={groupe.avancesRegles > 0}>
          <summary>
            Réglages avancés ({groupe.avances.length}){groupe.avancesRegles > 0 ? `, ${groupe.avancesRegles} réglé(s)` : ''}
          </summary>
          <div class="champs">
            {#each groupe.avances as reglage (reglage.cle)}{@render champ(reglage)}{/each}
          </div>
        </details>
      {/if}
    </Panneau>
  {:else}
    <p>Aucun réglage ne répond à cette recherche.</p>
  {/each}

  <div class="actions">
    <span class="compte">{regles === 0 ? 'Rien de réglé' : `${regles} réglage(s) à toi`}</span>
    <Bouton genre="discret" desactive={regles === 0} onclick={() => (valeurs = {})}>Tout remettre d'origine</Bouton>
    {#if charge}
      <Bouton desactive={etat.enCours !== null || chat.enCours !== null} onclick={() => void enregistrer(true)}>
        Enregistrer et recharger
      </Bouton>
    {/if}
    <Bouton genre="principal" onclick={() => void enregistrer()}>Enregistrer</Bouton>
  </div>
{/if}

<style>
  .entete {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
  }

  h2 {
    margin: 0;
    font-size: 18px;
    overflow-wrap: anywhere;
  }

  input,
  select {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  .champs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 18px;
  }

  .champ {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .champ.regle label {
    color: var(--cyan);
  }

  .champ.regle input,
  .champ.regle select {
    border-color: var(--cyan);
  }

  small {
    color: var(--texte-2);
    font-size: 11.5px;
  }

  small.attention {
    color: var(--ambre);
  }

  small.code {
    opacity: 0.7;
  }

  details {
    margin-top: 14px;
  }

  summary {
    cursor: pointer;
    color: var(--texte-2);
  }

  details .champs {
    margin-top: 14px;
  }

  /* Toujours à portée, même au bas d'une longue fiche. */
  .actions {
    position: sticky;
    bottom: 0;
    /* Devant les panneaux, qui ont leur propre plan. */
    z-index: 2;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    padding: 10px 0;
    background: var(--fond);
  }

  .compte {
    margin-right: auto;
    color: var(--texte-2);
    font-size: 12.5px;
  }
</style>
