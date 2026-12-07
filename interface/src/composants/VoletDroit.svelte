<!--
  Le panneau droit, à onglets. La 1.0 a « Environnement » et « Plan » ; les autres viennent avec l'agent
  (docs\FICHE.md, « Périmètre »). Il ne montre que ce qui existe vraiment.
-->
<script lang="ts">
  import { Panneau, SousOnglets, type Identite } from 'aria-interface';
  import { modele } from '../lib/modele.svelte';
  import { moteurs } from '../lib/moteurs.svelte';

  interface Props {
    identite: Identite | null;
  }

  let { identite }: Props = $props();

  const onglets = [
    { id: 'environnement', titre: 'Environnement' },
    { id: 'plan', titre: 'Plan' },
  ];
  let onglet = $state('environnement');
</script>

<aside class="volet" aria-label="Panneau de la conversation">
  <SousOnglets {onglets} bind:actif={onglet} />
  <div class="corps">
    {#if onglet === 'environnement'}
      <Panneau titre="Modèle">
        <dl>
          <dt>Nom</dt>
          <dd>{modele.charge?.nom ?? 'aucun'}</dd>
          {#if modele.charge}
            <dt>Lancé avec</dt>
            <dd>{modele.charge.moteur}</dd>
            <dt>Contexte</dt>
            <dd>{modele.charge.contexte.toLocaleString('fr-FR')}</dd>
          {/if}
          {#each moteurs.etat?.moteurs ?? [] as moteur (moteur.id)}
            <dt>{moteur.nom}</dt>
            <dd>{moteur.enService ?? 'pas encore installé'}</dd>
          {/each}
        </dl>
      </Panneau>
      <Panneau titre="Conversations">
        <p>Gardées sur ce PC, dans :</p>
        <p class="code">{identite ? `${identite.dossier}\\conversations` : '…'}</p>
      </Panneau>
    {:else}
      <Panneau titre="Plan">
        <p>Aucun plan : les étapes d'une tâche s'afficheront ici.</p>
      </Panneau>
    {/if}
  </div>
</aside>

<style>
  .volet {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    padding: 10px;
    border: 1px solid var(--ligne);
    background: var(--panneau);
  }

  .corps {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    overflow-y: auto;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 4px 14px;
    margin: 0;
  }

  dt {
    color: var(--texte-2);
  }

  dd {
    margin: 0;
    text-align: right;
    overflow-wrap: anywhere;
  }

  p {
    margin: 0 0 6px;
  }

  .code {
    color: var(--texte-2);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
