<!--
  Les conversations dans le menu latéral : la liste est là sur toutes les pages. Choisir une conversation ou en créer une
  ouvre la page « Conversations » ; le reste (ranger, renommer, supprimer) se fait sans quitter la page en cours.
-->
<script lang="ts">
  import { onMount } from 'svelte';
  import { ecouter, type Outils } from 'aria-interface';
  import { chat } from '../lib/chat.svelte';
  import { conversationsQuiRepondent } from '../lib/reponses';
  import { charger, classer, conversations, gererSection, nouvelle, supprimer } from '../lib/conversations.svelte';
  import { vue } from '../lib/vue.svelte';
  import ListeConversations from './ListeConversations.svelte';

  interface Props {
    outils: Outils;
  }

  let { outils }: Props = $props();

  onMount(() => {
    void charger(outils.signaler);
    // Un fil restauré depuis le Journal revient dans la liste tout de suite.
    const restauration = ecouter('restauree', () => void charger(outils.signaler));
    return () => void restauration.then((arreter) => arreter());
  });

  /** La page de la conversation : on y arrive d'où qu'on soit. */
  const PAGE = 'conversations';
</script>

<ListeConversations
  conversations={conversations.liste}
  choisie={conversations.courante?.id ?? null}
  attend={chat.accord?.conversation ?? null}
  repondent={conversationsQuiRepondent(chat.reponses)}
  choisir={(id) => {
    vue.choisie = id;
    outils.ouvrir(PAGE);
  }}
  nouvelle={async () => {
    await nouvelle(outils.signaler);
    outils.ouvrir(PAGE);
  }}
  classer={(id, changement) => classer(outils.signaler, id, changement)}
  creees={conversations.creees}
  gererSection={(changement) => void gererSection(outils.signaler, changement)}
  supprimer={(id) => void supprimer(outils.signaler, id)}
/>
