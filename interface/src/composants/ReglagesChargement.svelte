<!--
  L'onglet « Chargement » : ce que le moteur reçoit au chargement d'un modèle. Vide veut dire « il décide ».
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, messageErreur } from 'aria-interface';
  import { enregistrerReglageModele, lireReglageModele, type Chargement } from '../api';
  import { charger, lireListe, modele } from '../lib/modele.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const AUTOMATIQUE: Chargement = {
    couchesGpu: null,
    expertsEnMemoire: null,
    flashAttention: null,
    cache: null,
    fils: null,
    lot: null,
  };
  const TAILLES = [4096, 8192, 16384, 32768, 50176, 65536, 131072];

  let chemin = $state('');
  let contexte = $state(8192);
  let reglage = $state<Chargement>({ ...AUTOMATIQUE });
  const choisi = $derived(modele.liste.find((m) => m.chemin === chemin) ?? null);
  const tailles = $derived([...new Set([...TAILLES, contexte])].sort((a, b) => a - b));
  const charge = $derived(modele.charge?.chemin === chemin);

  async function ouvrir(nouveau: string) {
    chemin = nouveau;
    try {
      const lu = await lireReglageModele(nouveau);
      if (chemin !== nouveau) return;
      contexte = lu.contexte ?? 8192;
      reglage = lu.chargement;
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  async function enregistrer(): Promise<boolean> {
    try {
      await enregistrerReglageModele(chemin, contexte, $state.snapshot(reglage));
      signaler('Réglages enregistrés pour le prochain chargement.');
      await lireListe();
      return true;
    } catch (e) {
      signaler(messageErreur(e), true);
      return false;
    }
  }

  /** « 0 » : le chargement reprend le contexte et les réglages qui viennent d'être retenus. */
  async function recharger() {
    if (await enregistrer()) await charger(chemin);
  }

  onMount(async () => {
    if (modele.liste.length === 0) await lireListe();
    const premier = modele.charge?.chemin ?? modele.defaut?.chemin ?? modele.liste[0]?.chemin;
    if (premier) await ouvrir(premier);
  });
</script>

<ASavoir>
  Retenus pour chaque modèle, appliqués à son prochain chargement. Un champ vide laisse le moteur décider : si un modèle
  ne se charge plus, « Tout automatique » le remet d'aplomb.
</ASavoir>

{#if modele.liste.length === 0}
  <p>Aucun modèle trouvé : voir la page « Modèles ».</p>
{:else}
  <label class="modele">
    Modèle
    <select value={chemin} onchange={(e) => void ouvrir(e.currentTarget.value)}>
      {#each modele.liste as m (m.chemin)}
        <option value={m.chemin}>{m.nom}</option>
      {/each}
    </select>
  </label>

  {#if choisi}
    <Panneau titre="Au chargement" accentue>
      <div class="champs">
        <label>
          Contexte (tokens)
          <select bind:value={contexte}>
            {#each tailles as taille (taille)}
              <option value={taille}>{taille.toLocaleString('fr-FR')}</option>
            {/each}
          </select>
          <small>Plus grand : conversations et pages plus longues, plus de mémoire.</small>
        </label>
        <label>
          Couches sur la carte graphique
          <input type="number" min="0" max="999" placeholder="Automatique" bind:value={reglage.couchesGpu} />
          <small>Automatique : autant qu'il en tient.</small>
        </label>
        <label>
          Experts en mémoire vive (modèles MoE)
          <input type="number" min="0" max="999" placeholder="Aucun" bind:value={reglage.expertsEnMemoire} />
          <small>Libère la carte au prix de la vitesse. Sans effet sur un modèle non MoE.</small>
        </label>
        <label>
          Flash Attention
          <select bind:value={reglage.flashAttention}>
            <option value={null}>Automatique</option>
            <option value={true}>Oui</option>
            <option value={false}>Non</option>
          </select>
        </label>
        <label>
          Cache K/V
          <select bind:value={reglage.cache}>
            <option value={null}>Automatique</option>
            <option value="f16">f16 (précis)</option>
            <option value="q8_0">q8 (moitié moins de mémoire)</option>
            <option value="q4_0">q4 (quart, moins fidèle)</option>
          </select>
          <small>Plus petit : plus de contexte tient sur la carte.</small>
        </label>
        <label>
          Fils du processeur
          <input type="number" min="1" max="256" placeholder="Automatique" bind:value={reglage.fils} />
        </label>
        <label>
          Taille de lot
          <input type="number" min="32" max="8192" placeholder="2 048" bind:value={reglage.lot} />
        </label>
      </div>
      <div class="actions">
        <Bouton genre="discret" onclick={() => (reglage = { ...AUTOMATIQUE })}>Tout automatique</Bouton>
        {#if charge}
          <Bouton desactive={modele.enCours !== null} onclick={() => void recharger()}>Enregistrer et recharger</Bouton>
        {/if}
        <Bouton genre="principal" onclick={() => void enregistrer()}>Enregistrer</Bouton>
      </div>
    </Panneau>
  {/if}
{/if}

<style>
  .modele {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .champs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 14px;
  }

  .champs label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--texte-2);
    font-size: 12.5px;
  }

  .champs input {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 6px 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
  }

  small {
    font-size: 11.5px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 14px;
  }
</style>
