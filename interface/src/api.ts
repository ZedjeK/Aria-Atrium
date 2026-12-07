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

export type Situation = 'absent' | 'aJour' | 'miseAJour' | 'ecartee' | 'versionMajeure' | 'inconnue';

/** Un moteur sur ce PC et ce qui est publié (appli\src\moteurs). */
export interface EtatMoteur {
  id: string;
  nom: string;
  enService: string | null;
  /** La version à laquelle « Revenir » ramène. */
  precedente: string | null;
  publiee: string | null;
  /** Ce qu'il faudrait télécharger, en octets. */
  taille: number | null;
  situation: Situation;
}

export interface EtatMoteurs {
  majAuLancement: boolean;
  moteurs: EtatMoteur[];
  erreurs: string[];
}

export const etatMoteurs = (): Promise<EtatMoteurs> => invoke<EtatMoteurs>('etat_moteurs');

/** Demande à GitHub la dernière version des moteurs ; rien n'est téléchargé. */
export const verifierMoteurs = (): Promise<EtatMoteurs> => invoke<EtatMoteurs>('verifier_moteurs');

/** Installe la version trouvée par la dernière vérification. */
export const installerMoteur = (moteur: string): Promise<string> => invoke<string>('installer_moteur', { moteur });

export const basculerMoteur = (moteur: string, revenir: boolean): Promise<EtatMoteurs> =>
  invoke<EtatMoteurs>('basculer_moteur', { moteur, revenir });

export const reglerMajMoteurs = (valeur: boolean): Promise<EtatMoteurs> =>
  invoke<EtatMoteurs>('regler_maj_moteurs', { valeur });
