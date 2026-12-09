<!--
  L'onglet « Instructions » : ce que tout modèle reçoit au début de chaque conversation.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ASavoir, Bouton, Panneau, messageErreur } from 'aria-interface';
  import { enregistrerInstructions, lireInstructions } from '../api';

  interface Props {
    signaler: (texte: string, erreur?: boolean) => void;
  }

  let { signaler }: Props = $props();

  let instructions = $state('');

  async function faire(geste: () => Promise<void>) {
    try {
      await geste();
    } catch (e) {
      signaler(messageErreur(e), true);
    }
  }

  onMount(() => void faire(async () => void (instructions = await lireInstructions())));
</script>

<ASavoir>
  Elles accompagnent chaque conversation, quel que soit le modèle. La façon de répondre se règle dans la fiche de chaque
  modèle, onglet « Modèles ».
</ASavoir>

<Panneau titre="Tes instructions au modèle" accentue>
  <textarea
    aria-label="Instructions permanentes"
    rows="6"
    placeholder="Par exemple : tutoie-moi, réponds court, je suis sous Windows 11."
    bind:value={instructions}
  ></textarea>
  <div class="actions">
    <Bouton
      genre="principal"
      onclick={() =>
        void faire(async () => {
          instructions = await enregistrerInstructions(instructions);
          signaler('Instructions enregistrées.');
        })}
    >
      Enregistrer
    </Bouton>
  </div>
</Panneau>

<style>
  textarea {
    width: 100%;
    border: 1px solid var(--ligne);
    padding: 8px;
    background: var(--fond);
    color: var(--texte);
    font: inherit;
    resize: vertical;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 12px;
  }
</style>
