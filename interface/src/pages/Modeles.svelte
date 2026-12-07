<!--
  La page « Modèles ». Pour l'instant, les moteurs qui feront tourner les modèles ; la liste des modèles vient ensuite.
-->
<script lang="ts">
  import { ASavoir, Bandeau, Bouton, Panneau, TacheEnCours, octetsLisibles, taches } from 'aria-interface';
  import { basculer, installer, moteurs, reglerMaj, verifier } from '../lib/moteurs.svelte';
  import { LIBELLES, aFaire } from '../lib/resume';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  const liste = $derived(moteurs.etat?.moteurs ?? []);
  const principal = $derived(aFaire(liste));
  /** Les bandeaux fermés d'un clic, jusqu'à la prochaine ouverture de la page. */
  let lus = $state<string[]>([]);
  const majeurs = $derived(liste.filter((m) => m.situation === 'versionMajeure' && !lus.includes(m.id)));
</script>

<h1>Modèles</h1>
<p class="sous-titre">Les moteurs qui font tourner tes modèles. La liste de tes modèles arrive ensuite.</p>

{#each majeurs as moteur (moteur.id)}
  <Bandeau
    etiquette="Version majeure"
    texte={`${moteur.nom} ${moteur.publiee} est publié. Il n'est ni téléchargé ni lancé : Pilote doit d'abord le valider.`}
  >
    <Bouton genre="discret" petit onclick={() => (lus = [...lus, moteur.id])}>Compris</Bouton>
  </Bandeau>
{/each}

<ASavoir>
  Pilote demande leur dernière version à GitHub à chaque lancement. La première installation attend ton clic. Les
  versions précédentes restent sur le disque.
</ASavoir>

{#each liste as moteur (moteur.id)}
  <Panneau titre={moteur.nom} accentue={moteur.id === principal}>
    <dl>
      <dt>En service</dt>
      <dd class="code">{moteur.enService ?? 'aucune'}</dd>
      <dt>Dernière publiée</dt>
      <dd class="code">{moteur.publiee ?? 'à vérifier'}</dd>
      <dt>État</dt>
      <dd>{LIBELLES[moteur.situation]}</dd>
    </dl>
    {#each Object.values(taches).filter((t) => t.libelle === `Moteur ${moteur.nom}`) as tache (tache.id)}
      <TacheEnCours {tache} {signaler} />
    {/each}
    <div class="actions">
      {#if moteur.situation === 'ecartee'}
        <Bouton onclick={() => void basculer(moteur.id, false)}>Remettre {moteur.publiee}</Bouton>
      {:else if moteur.precedente}
        <Bouton genre="discret" onclick={() => void basculer(moteur.id, true)}>Revenir à {moteur.precedente}</Bouton>
      {/if}
      {#if moteur.taille !== null && (moteur.situation === 'absent' || moteur.situation === 'miseAJour')}
        <Bouton
          genre={moteur.id === principal ? 'principal' : 'secondaire'}
          desactive={moteurs.installation !== null}
          onclick={() => void installer(moteur.id)}
        >
          {moteur.situation === 'absent' ? 'Installer' : 'Mettre à jour'} ({octetsLisibles(moteur.taille)})
        </Bouton>
      {/if}
    </div>
  </Panneau>
{/each}

<div class="bas">
  <label>
    <input
      type="checkbox"
      checked={moteurs.etat?.majAuLancement ?? true}
      disabled={!moteurs.etat}
      onchange={(e) => void reglerMaj(e.currentTarget.checked)}
    />
    Mettre à jour les moteurs au lancement
  </label>
  <Bouton desactive={moteurs.verification} onclick={() => void verifier()}>
    {moteurs.verification ? 'Vérification…' : 'Vérifier maintenant'}
  </Bouton>
</div>

{#if moteurs.message}
  <p class="message" class:erreur={moteurs.erreur} role="status">{moteurs.message}</p>
{/if}

<style>
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 20px;
    margin: 0;
  }

  dt {
    color: var(--texte-2);
  }

  dd {
    margin: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 12px;
    margin-top: 12px;
  }

  .bas {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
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
