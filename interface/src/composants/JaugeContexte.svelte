<!--
  La jauge du contexte : ce que la conversation occupe du contexte du modèle, et le repère où elle est résumée.
-->
<script lang="ts">
  import { jaugeContexte, SEUIL_RESUME_POURCENT } from '../lib/contexte';

  interface Props {
    /** Les jetons occupés après la dernière réponse ; `null` tant qu'aucune réponse ne les a mesurés. */
    occupe: number | null;
    /** La taille du contexte du modèle chargé. */
    total: number;
    /** Le bouton « Résumer maintenant » : absent sans cette propriété. */
    resumer?: { possible: boolean; enCours: boolean; erreur: string; surClic: () => void };
  }

  let { occupe, total, resumer }: Props = $props();

  const jauge = $derived(jaugeContexte(occupe, total));
</script>

<div class="jauge {jauge.niveau}">
  <div
    class="piste"
    role="progressbar"
    aria-label="Contexte occupé"
    aria-valuemin={0}
    aria-valuemax={total}
    aria-valuenow={occupe ?? undefined}
    aria-valuetext={jauge.texte}
  >
    <div class="plein" style:--part="{jauge.part}%"></div>
    <span class="repere" style:--repere="{SEUIL_RESUME_POURCENT}%" aria-hidden="true"></span>
  </div>
  <p class="chiffre">{jauge.texte}</p>
  <p class="aide">{jauge.aide}</p>
  {#if resumer}
    <button type="button" class="action resumer" disabled={!resumer.possible} onclick={resumer.surClic}>
      {resumer.enCours ? 'Résumé en cours…' : 'Résumer maintenant'}
    </button>
    {#if resumer.erreur}<p class="erreur" role="alert">{resumer.erreur}</p>{/if}
  {/if}
</div>

<style>
  .jauge {
    --couleur: var(--cyan);
  }

  .attention {
    --couleur: var(--ambre);
  }

  .resume {
    --couleur: var(--rouge);
  }

  .piste {
    position: relative;
    height: 10px;
    border: 1px solid var(--ligne);
    background: var(--fond);
  }

  .plein {
    width: var(--part);
    height: 100%;
    background: var(--couleur);
    transition: width 0.4s ease;
  }

  /* Le trait où l'agent résume la conversation. */
  .repere {
    position: absolute;
    top: -3px;
    bottom: -3px;
    left: var(--repere);
    width: 2px;
    background: var(--texte-2);
  }

  .chiffre {
    margin: 8px 0 2px;
    color: var(--couleur);
  }

  .aide {
    margin: 0;
    color: var(--texte-2);
    font-size: 12px;
  }

  .resumer {
    margin-top: 10px;
  }

  .erreur {
    margin: 8px 0 0;
    color: var(--rouge);
    font-size: 12px;
  }

  @media (prefers-reduced-motion: reduce) {
    .plein {
      transition: none;
    }
  }
</style>