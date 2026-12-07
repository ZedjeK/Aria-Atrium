<!--
  La page « Linux isolé » : la distribution où l'agent essaie ce qu'il écrit, à l'écart de Windows.
-->
<script lang="ts">
  import { ASavoir, Bouton, Dialogue, Panneau, TacheEnCours, taches } from 'aria-interface';
  import { installer, installerWeb, linux, mettreAJour, proposer, reglerMaj, retirer } from '../lib/linux.svelte';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const installee = $derived(linux.etat?.installee ?? false);
  const enCours = $derived(
    Object.values(taches).filter((t) => t.libelle === 'Linux isolé' || t.libelle === 'Mise à jour du Linux'),
  );
  const recherche = $derived(Object.values(taches).filter((t) => t.libelle === 'Recherche web'));
  let aConfirmer = $state(false);
</script>

<h1>Linux isolé</h1>

<ASavoir>
  Une Debian à part, dans WSL, où l'agent peut essayer du code sans toucher à Windows : tes disques n'y sont pas montés
  et les programmes de Windows ne s'y lancent pas. Ses commandes y sont libres mais sans réseau ; celles qui veulent
  Internet attendent ton accord. C'est une barrière solide, pas une machine virtuelle étanche.
</ASavoir>

<Panneau titre="La distribution « Aria-Pilote »" accentue={linux.etat !== null && !installee}>
  {#if linux.etat === null}
    <p>Lecture de ce PC…</p>
  {:else if installee}
    <p>Installée, avec Python et git. Son disque est dans :</p>
    <p class="code">{linux.etat.emplacement}</p>
    <p class="discret">
      La désinstallation d'Aria Pilote ne la retire pas de WSL : retire-la d'abord ici si tu veux tout effacer.
    </p>
  {:else}
    <p>Pas encore installée. Pilote télécharge l'image officielle de Debian (85 Mo, vérifiée), la crée, puis y installe
      Python et git depuis les serveurs de Debian (environ 65 Mo). WSL doit déjà être en place sur ce PC.</p>
  {/if}
  {#each enCours as tache (tache.id)}
    <TacheEnCours {tache} {signaler} />
  {/each}
  <div class="actions">
    {#if installee}
      <Bouton genre="discret" desactive={linux.occupe !== null} onclick={() => (aConfirmer = true)}>Retirer</Bouton>
      <Bouton desactive={linux.occupe !== null} onclick={() => void mettreAJour()}>
        {linux.occupe === 'mise à jour' ? 'Mise à jour…' : 'Mettre à jour maintenant'}
      </Bouton>
    {:else if linux.etat !== null}
      <Bouton genre="principal" desactive={linux.occupe !== null} onclick={() => void installer()}>
        {linux.occupe === 'installation' ? 'Installation…' : 'Installer'}
      </Bouton>
    {/if}
  </div>
</Panneau>

{#if installee}
  <Panneau titre="Recherche web" accentue={linux.etat?.recherche !== 'prete'}>
    {#if linux.etat?.recherche === 'prete'}
      <p>
        SearXNG est installé dans ce Linux. Le modèle peut chercher et lire une page, même sans dossier de travail ; tu
        vois chaque requête et chaque adresse avant qu'elles partent.
      </p>
      <label>
        <input
          type="checkbox"
          checked={linux.etat.proposerRecherche}
          onchange={(e) => void proposer(e.currentTarget.checked)}
        />
        Proposer la recherche web au modèle
      </label>
    {:else}
      <p>
        Pas installée. Pilote télécharge SearXNG depuis GitHub et ses paquets Python depuis PyPI (environ 45 Mo,
        versions figées et vérifiées), dans ce Linux. Les requêtes partiront de ton PC vers les moteurs de recherche.
      </p>
    {/if}
    {#each recherche as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    {#if linux.etat?.recherche !== 'prete'}
      <div class="actions">
        <Bouton genre="principal" desactive={linux.occupe !== null} onclick={() => void installerWeb()}>
          {linux.occupe === 'recherche' ? 'Installation…' : 'Installer la recherche'}
        </Bouton>
      </div>
    {/if}
  </Panneau>
{/if}

<label>
  <input
    type="checkbox"
    checked={linux.etat?.majAuLancement ?? true}
    disabled={!linux.etat}
    onchange={(e) => void reglerMaj(e.currentTarget.checked)}
  />
  Mettre à jour le Linux à chaque ouverture (sans changer de version de Debian)
</label>

{#if linux.message}
  <p class="message" class:erreur={linux.erreur} role="status">{linux.message}</p>
{/if}

{#if aConfirmer}
  <Dialogue titre="Retirer le Linux isolé" fermer={() => (aConfirmer = false)}>
    <Panneau titre="Ce qui sera supprimé" accentue>
      <p>La distribution « Aria-Pilote » et tout ce que l'agent y a déposé ou produit.</p>
      <p class="discret">Tes dossiers Windows ne sont pas touchés. Ça ne s'annule pas ; elle se réinstalle.</p>
    </Panneau>
    {#snippet pied()}
      <Bouton genre="discret" onclick={() => (aConfirmer = false)}>Annuler</Bouton>
      <Bouton
        genre="principal"
        onclick={() => {
          aConfirmer = false;
          void retirer();
        }}
      >
        Retirer
      </Bouton>
    {/snippet}
  </Dialogue>
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 12px;
  }

  label {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .message {
    margin: 0;
    color: var(--texte-2);
  }

  .message.erreur {
    color: var(--rouge);
  }
</style>
