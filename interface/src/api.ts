// Les commandes Rust de l'appli que l'interface peut appeler (appli\src\commandes.rs), avec leurs types. Celles du
// socle viennent du paquet aria-interface. Une commande ajoutée ici doit aussi l'être dans appli\build.rs et dans
// appli\capabilities\principale.json.
import { Channel, invoke } from '@tauri-apps/api/core';

/** Une conversation et son classement (appli\src\conversations.rs). */
export interface Conversation {
  id: number;
  titre: string;
  section: string | null;
  epinglee: boolean;
  archivee: boolean;
  /** Millisecondes depuis 1970. */
  creee: number;
  /** Le dossier de travail de l'agent. */
  dossier: string | null;
  /** La carte d'agent choisie ; null : celle d'office. */
  agent: string | null;
  /** La commande PowerShell lancée après des écritures. */
  verification: string | null;
}

/** Un geste de classement. */
export type Changement =
  | { action: 'epingler'; valeur: boolean }
  | { action: 'archiver'; valeur: boolean }
  | { action: 'renommer'; titre: string }
  | { action: 'ranger'; section: string | null }
  | { action: 'agent'; nom: string | null }
  | { action: 'verification'; commande: string | null };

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
  /** Les versions que le ménage retirerait. */
  anciennes: string[];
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
  /** Le contexte retenu pour ce modèle. */
  contexteChoisi: number | null;
  /** Le modèle proposé d'office dans la conversation. */
  defaut: boolean;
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
  /** Le modèle comprend les images. */
  vision: boolean;
}

export const etatModele = (): Promise<ModeleCharge | null> => invoke<ModeleCharge | null>('etat_modele');

/** Rend la main quand le modèle répond ; cela peut prendre des minutes. */
export const chargerModele = (chemin: string, contexte: number): Promise<ModeleCharge> =>
  invoke<ModeleCharge>('charger_modele', { chemin, contexte });

export const dechargerModele = (): Promise<void> => invoke<void>('decharger_modele');

/** Un outil demandé par le modèle, et ce qu'il a donné (appli\src\messages.rs). */
export interface Appel {
  id: string;
  nom: string;
  /** En JSON, tels que le modèle les a écrits. */
  arguments: string;
  resultat: string;
  modification?: number;
  refuse: boolean;
}

/** Une pièce jointe d'une demande (appli\\src\\pieces.rs). */
export interface Piece {
  nom: string;
  genre: 'texte' | 'image';
  taille: number;
}

export interface Message {
  pieces?: Piece[];
  /** « verification » et « resume » sont ajoutés par l'appli. */
  role: 'user' | 'assistant' | 'verification' | 'resume';
  contenu: string;
  reflexion?: string;
  date: number;
  appels?: Appel[];
}

/** Ce qui arrive pendant la réponse (appli\src\discussion.rs). */
export type Morceau =
  | { genre: 'texte'; texte: string }
  | { genre: 'reflexion'; texte: string }
  | { genre: 'contexte'; occupe: number }
  /** Un message de plus est enregistré. */
  | { genre: 'etape' }
  /** Un accord est attendu. */
  | { genre: 'accord' }
  /** Une page vient d'être fabriquée ou refaite. */
  | { genre: 'artefact'; numero: number };

export const lireMessages = (id: number): Promise<Message[]> => invoke<Message[]>('lire_messages', { id });

/** Une nouvelle demande, la dernière corrigée, ou une autre réponse à la dernière (appli\src\commandes.rs). */
export type Envoi = 'nouveau' | 'corriger' | 'regenerer';

/** Envoie la demande au modèle chargé ; rend le fil complet une fois la réponse finie ou arrêtée. */
export function envoyerMessage(
  demande: {
    id: number;
    texte: string;
    preset: string;
    envoi: Envoi;
    /** « Plan d'abord » : l'agent ne change rien. */
    plan: boolean;
    /** Les fichiers désignés par « Joindre » ou déposés sur la fenêtre. */
    joints: string[];
  },
  recevoir: (morceau: Morceau) => void,
): Promise<Message[]> {
  const canal = new Channel<Morceau>();
  canal.onmessage = recevoir;
  return invoke<Message[]>('envoyer_message', { demande, canal });
}

export const arreterReponse = (): Promise<void> => invoke<void>('arreter_reponse');

/** Une façon de répondre (appli\src\presets.rs). */
export interface Preset {
  id: string;
  nom: string;
  temperature: number;
  topP: number;
  topK: number;
  minP: number;
  presencePenalty: number;
  repeatPenalty: number;
  maxTokens: number;
  /** null : une graine tirée à chaque réponse. */
  graine: number | null;
  /** null : le modèle décide de réfléchir ou non. */
  reflexion: boolean | null;
}

export interface Presets {
  /** Le preset choisi d'office. */
  defaut: string;
  presets: Preset[];
  /** Données au modèle au début de chaque conversation. */
  instructions: string;
}

export const lirePresets = (): Promise<Presets> => invoke<Presets>('lire_presets');

export const definirModeleDefaut = (chemin: string): Promise<Inventaire> =>
  invoke<Inventaire>('definir_modele_defaut', { chemin });

export const nettoyerMoteur = (moteur: string): Promise<EtatMoteurs> =>
  invoke<EtatMoteurs>('nettoyer_moteur', { moteur });

/** Range les modèles de la 0.27 dans le dossier commun ; rend le bilan. */
export const rangerModeles = (): Promise<string> => invoke<string>('ranger_modeles');

export const choisirDossierTravail = (id: number, chemin: string): Promise<Conversation[]> =>
  invoke<Conversation[]>('choisir_dossier_travail', { id, chemin });

export const retirerDossierTravail = (id: number): Promise<Conversation[]> =>
  invoke<Conversation[]>('retirer_dossier_travail', { id });

/** Une écriture qui attend l'accord de l'utilisateur. */
export interface Accord {
  numero: number;
  conversation: number;
  nom: string;
  nouveau: boolean;
  lignes: { signe: string; texte: string }[];
  /** La commande à exécuter, quand ce n'est pas une écriture. */
  commande: string | null;
  /** « linux » : commande avec réseau ; « web » : ce qui sort du PC. */
  genre: 'ecriture' | 'powershell' | 'linux' | 'web' | 'question' | 'verification';
  /** Les réponses proposées d'une question. */
  choix: string[];
}

export const lireAccord = (): Promise<Accord | null> => invoke<Accord | null>('lire_accord');

export const repondreAccord = (numero: number, choix: 'oui' | 'toujours' | 'non'): Promise<void> =>
  invoke<void>('repondre_accord', { numero, choix });

export interface Modification {
  numero: number;
  chemin: string;
  nom: string;
  avant: string | null;
  annulee: boolean;
}

export const listerModifications = (id: number): Promise<Modification[]> =>
  invoke<Modification[]>('lister_modifications', { id });

export const annulerModification = (id: number, numero: number): Promise<Modification[]> =>
  invoke<Modification[]>('annuler_modification', { id, numero });

/** Le Linux isolé de l'agent (appli\src\linux). */
export interface EtatLinux {
  installee: boolean;
  majAuLancement: boolean;
  emplacement: string;
  /** « ancienne » : installée par une autre version de Pilote, à refaire. */
  recherche: 'absente' | 'ancienne' | 'prete';
  proposerRecherche: boolean;
}

export const etatLinux = (): Promise<EtatLinux> => invoke<EtatLinux>('etat_linux');

export const reglerMajLinux = (valeur: boolean): Promise<EtatLinux> =>
  invoke<EtatLinux>('regler_maj_linux', { valeur });

export const installerLinux = (): Promise<EtatLinux> => invoke<EtatLinux>('installer_linux');

/** Rend le bilan. */
export const majLinux = (): Promise<string> => invoke<string>('maj_linux');

export const retirerLinux = (): Promise<EtatLinux> => invoke<EtatLinux>('retirer_linux');

export const installerRecherche = (): Promise<EtatLinux> => invoke<EtatLinux>('installer_recherche');

export const reglerRecherche = (valeur: boolean): Promise<EtatLinux> =>
  invoke<EtatLinux>('regler_recherche', { valeur });

/** Une compétence au format SKILL.md (appli\src\competences). */
export interface Competence {
  nom: string;
  description: string;
  corps: string;
  /** Livrée avec l'appli : la modifier en crée une à toi. */
  livree: boolean;
  active: boolean;
}

export const listerCompetences = (): Promise<Competence[]> => invoke<Competence[]>('lister_competences');

export const activerCompetence = (nom: string, active: boolean): Promise<Competence[]> =>
  invoke<Competence[]>('activer_competence', { nom, active });

export const enregistrerCompetence = (
  nom: string,
  description: string,
  corps: string,
  neuve: boolean,
): Promise<Competence[]> => invoke<Competence[]>('enregistrer_competence', { nom, description, corps, neuve });

export const supprimerCompetence = (nom: string): Promise<Competence[]> =>
  invoke<Competence[]>('supprimer_competence', { nom });

/** Le fichier doit avoir été désigné dans la fenêtre « Ouvrir » (choisirFichiers du socle). Rien n'est enregistré. */
export const importerCompetence = (chemin: string): Promise<Competence> =>
  invoke<Competence>('importer_competence', { chemin });

/** Une page fabriquée par le modèle (appli\src\artefacts.rs). */
export interface Artefact {
  numero: number;
  conversation: number;
  titre: string;
  /** Millisecondes depuis 1970. */
  date: number;
  /** Le fichier que son cadre charge. */
  chemin: string;
}

export const listerArtefacts = (): Promise<Artefact[]> => invoke<Artefact[]>('lister_artefacts');

export const sourceArtefact = (numero: number): Promise<string> => invoke<string>('source_artefact', { numero });

export const supprimerArtefact = (numero: number): Promise<Artefact[]> =>
  invoke<Artefact[]>('supprimer_artefact', { numero });

/** Les réglages de chargement d'un modèle ; null : le moteur décide (appli\src\modeles\chargement_regle.rs). */
export interface Chargement {
  couchesGpu: number | null;
  expertsEnMemoire: number | null;
  flashAttention: boolean | null;
  cache: 'f16' | 'q8_0' | 'q4_0' | null;
  fils: number | null;
  lot: number | null;
}

export const lireReglageModele = (chemin: string): Promise<{ contexte: number; chargement: Chargement }> =>
  invoke('lire_reglage_modele', { chemin });

export const enregistrerReglageModele = (chemin: string, contexte: number, chargement: Chargement): Promise<void> =>
  invoke<void>('enregistrer_reglage_modele', { chemin, contexte, chargement });

/** Un identifiant vide ajoute un preset. */
export const enregistrerPreset = (preset: Preset): Promise<Presets> => invoke<Presets>('enregistrer_preset', { preset });

export const supprimerPreset = (id: string): Promise<Presets> => invoke<Presets>('supprimer_preset', { id });

export const choisirPreset = (id: string): Promise<Presets> => invoke<Presets>('choisir_preset', { id });

export const enregistrerInstructions = (instructions: string): Promise<Presets> =>
  invoke<Presets>('enregistrer_instructions', { instructions });

/** Un dépôt GGUF de Hugging Face (appli\src\decouvrir.rs). */
export interface Depot {
  id: string;
  telechargements: number;
  aimes: number;
  licence: string | null;
  /** Il faut un compte : Pilote ne le télécharge pas. */
  restreint: boolean;
  modifie: string;
}

export interface FicheModele {
  id: string;
  commit: string;
  restreint: boolean;
  licence: string | null;
  contexte: number | null;
  versions: { nom: string; taille: number }[];
  vision: { taille: number } | null;
  /** La mémoire de la carte graphique en octets. */
  carte: number | null;
}

export const chercherModeles = (texte: string): Promise<Depot[]> => invoke<Depot[]>('chercher_modeles', { texte });

export const ficheModele = (depot: string): Promise<FicheModele> => invoke<FicheModele>('fiche_modele', { depot });

/** Rend le bilan : ce qui a été téléchargé, et où. */
export const telechargerModele = (depot: string, commit: string, version: string, vision: boolean): Promise<string> =>
  invoke<string>('telecharger_modele', { depot, commit, version, vision });

/** Une carte d'agent (appli\src\cartes) : l'appli impose ses droits, le modèle suit son texte. */
export type Autonomie = 'lecture' | 'demander' | 'ecriture';
export type Famille = 'fichiers' | 'powershell' | 'linux' | 'web' | 'artefacts' | 'competences' | 'memoire' | 'github';

export interface Carte {
  nom: string;
  description: string;
  autonomie: Autonomie;
  outils: Famille[];
  etapes: number;
  corps: string;
  livree: boolean;
}

export const listerCartes = (): Promise<Carte[]> => invoke<Carte[]>('lister_cartes');

export const enregistrerCarte = (carte: Carte, neuve: boolean): Promise<Carte[]> =>
  invoke<Carte[]>('enregistrer_carte', { carte, neuve });

export const supprimerCarte = (nom: string): Promise<Carte[]> => invoke<Carte[]>('supprimer_carte', { nom });

export interface ReglagesAgent {
  delaiMinutes: number;
  langue: string;
  resultats: number;
}

export const lireReglagesAgent = (): Promise<ReglagesAgent> => invoke<ReglagesAgent>('lire_reglages_agent');

export const enregistrerReglagesAgent = (reglages: ReglagesAgent): Promise<ReglagesAgent> =>
  invoke<ReglagesAgent>('enregistrer_reglages_agent', { reglages });

export const oublierAccords = (): Promise<void> => invoke<void>('oublier_accords');

export const repondreQuestion = (numero: number, reponse: string): Promise<void> =>
  invoke<void>('repondre_question', { numero, reponse });

/** Un geste sur une section de la liste. Retirer une section ne supprime aucune conversation. */
export type ChangementSection =
  | { action: 'creer'; nom: string }
  | { action: 'renommer'; ancien: string; nom: string }
  | { action: 'retirer'; nom: string };

export const listerSections = (): Promise<string[]> => invoke<string[]>('lister_sections');

export const changerSection = (changement: ChangementSection): Promise<string[]> =>
  invoke<string[]>('changer_section', { changement });

/** Rend la liste à jour. Une copie du fil est gardée dans les sauvegardes. */
export const supprimerConversation = (id: number): Promise<Conversation[]> =>
  invoke<Conversation[]>('supprimer_conversation', { id });
