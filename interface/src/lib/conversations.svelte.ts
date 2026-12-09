// Les conversations et leurs sections, partagées entre la liste du menu latéral et la page « Conversations » : les
// deux montrent le même état, la page n'est pas toujours à l'écran quand on range ou qu'on crée une conversation.
import { messageErreur } from 'aria-interface';
import {
  changerSection,
  classerConversation,
  creerConversation,
  listerConversations,
  listerSections,
  supprimerConversation,
  type Changement,
  type ChangementSection,
  type Conversation,
} from '../api';
import { aMontrer } from './classement';
import { vue } from './vue.svelte';

/** Où dire une erreur : la ligne d'état de la fenêtre. */
type Signaler = (texte: string, erreur?: boolean) => void;

class Conversations {
  /** Toutes les conversations, archivées comprises. Elles se remplacent en entier, jamais à la main. */
  liste = $state.raw<Conversation[]>([]);
  /** Les sections créées, même vides. */
  creees = $state.raw<string[]>([]);
  /** Celle qu'on montre : la choisie si elle existe encore, sinon la plus récente hors archives. */
  courante = $derived(aMontrer(this.liste, vue.choisie));
}

export const conversations = new Conversations();

/** Une action qui parle au cœur : l'erreur va à la ligne d'état, jamais plus loin. */
async function essayer(signaler: Signaler, action: () => Promise<void>): Promise<void> {
  try {
    await action();
  } catch (e: unknown) {
    signaler(messageErreur(e), true);
  }
}

/** Au lancement : la liste d'abord, pour qu'elle s'affiche sans attendre les sections. */
export const charger = (signaler: Signaler): Promise<void> =>
  essayer(signaler, async () => {
    conversations.liste = await listerConversations();
    conversations.creees = await listerSections();
  });

/** Les listes se relisent après une réponse : une conversation neuve a pris son titre. */
export const relireListe = (signaler: Signaler): Promise<void> =>
  essayer(signaler, async () => {
    conversations.liste = await listerConversations();
  });

export const nouvelle = (signaler: Signaler): Promise<void> =>
  essayer(signaler, async () => {
    const creee = await creerConversation();
    conversations.liste = [...conversations.liste, creee];
    vue.choisie = creee.id;
    vue.recherche = '';
    vue.replies['sans'] = false;
  });

export const gererSection = (signaler: Signaler, changement: ChangementSection): Promise<void> =>
  essayer(signaler, async () => {
    conversations.creees = await changerSection(changement);
    conversations.liste = await listerConversations();
  });

export const supprimer = (signaler: Signaler, id: number): Promise<void> =>
  essayer(signaler, async () => {
    conversations.liste = await supprimerConversation(id);
    if (vue.choisie === id) vue.choisie = null;
  });

export const classer = (signaler: Signaler, id: number, changement: Changement): Promise<void> => {
  // La conversation affichée le reste, même si ce geste la change de place dans la liste.
  vue.choisie = conversations.courante?.id ?? null;
  return essayer(signaler, async () => {
    conversations.liste = await classerConversation(id, changement);
  });
};
