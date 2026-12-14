<!--
  L'onglet « Arrière-plan » : les commandes que le modèle a laissées tourner, avec ton accord, et la fin de leur sortie.
-->
<script lang="ts">
  import { Bouton, Panneau, messageErreur } from 'aria-interface';
  import { arreterArrierePlan, listerArrierePlan, suivreArrierePlan, type TacheFond } from '../api';
  import { chat } from '../lib/chat.svelte';
  import { depuis } from '../lib/duree';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let taches = $state.raw<TacheFond[]>([]);
  let maintenant = $state(Date.now());

  const dire = (e: unknown) => signaler(messageErreur(e), true);

  async function relire() {
    const id = chat.id;
    if (id === null) {
      taches = [];
      return;
    }
    const lues = await listerArrierePlan(id);
    if (chat.id === id) {
      taches = lues;
      maintenant = Date.now();
    }
  }

  $effect(() => {
    // Relues quand la conversation change, à chaque étape de l'agent, et quand une sortie bouge.
    void [chat.id, chat.etapes];
    void relire().catch(dire);
  });

  $effect(() => void suivreArrierePlan(() => void relire().catch(dire)).catch(dire));

  async function arreter(numero: number) {
    if (chat.id === null) return;
    try {
      taches = await arreterArrierePlan(chat.id, numero);
    } catch (e) {
      dire(e);
    }
  }
</script>

{#each taches as tache (tache.numero)}
  <Panneau titre={`Tâche n° ${tache.numero} : ${tache.fin ?? `en cours depuis ${depuis(tache.debut, maintenant)}`}`}>
    <p class="code">{tache.commande}</p>
    {#if tache.sortie}<pre>{tache.sortie}</pre>{/if}
    {#if tache.fin === null}
      <div class="actions">
        <Bouton genre="discret" petit onclick={() => void arreter(tache.numero)}>Arrêter</Bouton>
      </div>
    {/if}
  </Panneau>
{:else}
  <Panneau titre="Arrière-plan">
    <p>Rien ne tourne. Demande par exemple au modèle de lancer un serveur et de le laisser tourner.</p>
  </Panneau>
{/each}

<style>
  .code {
    margin: 0 0 6px;
    overflow-wrap: anywhere;
  }

  /* Ancré en bas : la sortie suit sa fin, et reste où tu l'as remontée pour relire. */
  pre {
    display: flex;
    flex-direction: column-reverse;
    max-height: 30vh;
    margin: 0;
    overflow: auto;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    font-size: 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 8px;
  }
</style>
