// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json.
import { invoke } from '@tauri-apps/api/core';

/** Une conversation et son classement (appli\src\conversations.rs). */
export interface Conversation {
  id: number;
  titre: string;
  section: string | null;
  epinglee: boolean;
  archivee: boolean;
  /** Millisecondes depuis 1970. */
  creee: number;
}

/** Un geste de classement. */
export type Changement =
  | { action: 'epingler'; valeur: boolean }
  | { action: 'archiver'; valeur: boolean }
  | { action: 'renommer'; titre: string }
  | { action: 'ranger'; section: string | null };

export const listerConversations = (): Promise<Conversation[]> => invoke<Conversation[]>('lister_conversations');

export const creerConversation = (): Promise<Conversation> => invoke<Conversation>('creer_conversation');

/** Rend la liste à jour. */
export const classerConversation = (id: number, changement: Changement): Promise<Conversation[]> =>
  invoke<Conversation[]>('classer_conversation', { id, changement });
