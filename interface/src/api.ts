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

/** Un modèle GGUF trouvé sur le PC (appli\src\modeles). */
export interface Modele {
  chemin: string;
  nom: string;
  source: string;
  /** Octets, tous les morceaux compris. */
  taille: number;
  contexte: number | null;
  vision: boolean;
  /** Seul le fork de PrismML sait le lire. */
  fork: boolean;
  probleme: string | null;
}

/** Un dossier où l'appli cherche des modèles. */
export interface Source {
  nom: string;
  chemin: string;
  ajoutee: boolean;
  presente: boolean;
}

export interface Inventaire {
  modeles: Modele[];
  sources: Source[];
}

export const listerModeles = (): Promise<Inventaire> => invoke<Inventaire>('lister_modeles');

/** Le dossier doit avoir été désigné dans la fenêtre « Choisir un dossier » (choisirDossier du socle). */
export const ajouterDossierModeles = (chemin: string): Promise<Inventaire> =>
  invoke<Inventaire>('ajouter_dossier_modeles', { chemin });

/** Retire le dossier de la liste, sans toucher à son contenu. */
export const retirerDossierModeles = (chemin: string): Promise<Inventaire> =>
  invoke<Inventaire>('retirer_dossier_modeles', { chemin });

/** Le modèle chargé ou en train de l'être (appli\src\commandes.rs). */
export interface ModeleCharge {
  chemin: string;
  nom: string;
  /** Le moteur et sa version. */
  moteur: string;
  contexte: number;
  pret: boolean;
}

export const etatModele = (): Promise<ModeleCharge | null> => invoke<ModeleCharge | null>('etat_modele');

/** Rend la main quand le modèle répond ; cela peut prendre des minutes. */
export const chargerModele = (chemin: string, contexte: number): Promise<ModeleCharge> =>
  invoke<ModeleCharge>('charger_modele', { chemin, contexte });

export const dechargerModele = (): Promise<void> => invoke<void>('decharger_modele');
