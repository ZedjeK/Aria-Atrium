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
  /** « Écrire sans demander » dans le dossier de travail. */
  sansDemander: boolean;
  /** « Livrer sur GitHub » depuis le dossier de travail. */
  livrer: boolean;
  /** La commande PowerShell lancée après des écritures. */
  verification: string | null;
  /** « Plan d'abord » : le modèle lit et propose, sans rien écrire ni exécuter, jusqu'à la validation du plan. */
  planDAbord: boolean;
  /** Conversation privée : ni souvenirs, ni fiche « Toi ». */
  privee: boolean;
}

/** Un geste de classement. */
export type Changement =
  | { action: 'epingler'; valeur: boolean }
  | { action: 'archiver'; valeur: boolean }
  | { action: 'renommer'; titre: string }
  | { action: 'ranger'; section: string | null }
  | { action: 'droits'; sansDemander: boolean; livrer: boolean }
  | { action: 'verification'; commande: string | null }
  | { action: 'plan'; valeur: boolean }
  | { action: 'privee'; valeur: boolean };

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
export const chargerModele = (chemin: string): Promise<ModeleCharge> =>
  invoke<ModeleCharge>('charger_modele', { chemin });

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
  /** Pour un appel d'agent : les outils qu'il a lui-même appelés. */
  sous?: Appel[];
  /** Ce que « retenir » ou « oublier » a changé. */
  souvenir?: TraceSouvenir;
}

export type CategorieSouvenir = 'toi' | 'preferences' | 'projets' | 'decisions' | 'relation';

/** Ce que l'appli se rappelle de l'utilisateur (appli\src\souvenirs.rs). */
export interface Souvenir {
  id: number;
  sujet: string;
  texte: string;
  categorie: CategorieSouvenir;
  /** Millisecondes depuis 1970. */
  cree: number;
  modifie: number;
}

/** Avant et après un « retenir » ou un « oublier ». */
export interface TraceSouvenir {
  avant?: Souvenir;
  apres?: Souvenir;
  annule: boolean;
}

/** La fiche « Toi », que seul l'utilisateur remplit. */
export interface Toi {
  prenom: string;
  metier: string;
  gouts: string;
  aPropos: string;
  vouvoiement: boolean;
  grammaire: 'nonPrecise' | 'masculin' | 'feminin' | 'neutre';
}

export interface EtatSouvenirs {
  /** Éteint, ni les souvenirs ni la fiche ne sont donnés au modèle. */
  actifs: boolean;
  souvenirs: Souvenir[];
  toi: Toi;
}

export const lireSouvenirs = (): Promise<EtatSouvenirs> => invoke<EtatSouvenirs>('lire_souvenirs');

export const reglerSouvenirs = (actifs: boolean): Promise<EtatSouvenirs> =>
  invoke<EtatSouvenirs>('regler_souvenirs', { actifs });

export const enregistrerToi = (fiche: Toi): Promise<Toi> => invoke<Toi>('enregistrer_toi', { fiche });

/** Ajoute (« numero » nul) ou corrige un souvenir à la main. */
export const enregistrerSouvenir = (
  numero: number | null,
  sujet: string,
  texte: string,
  categorie: CategorieSouvenir,
): Promise<EtatSouvenirs> => invoke<EtatSouvenirs>('enregistrer_souvenir', { numero, sujet, texte, categorie });

export const supprimerSouvenir = (numero: number): Promise<EtatSouvenirs> =>
  invoke<EtatSouvenirs>('supprimer_souvenir', { numero });

/** Défait un changement de souvenir noté dans le fil ; rend le fil à jour. */
export const annulerSouvenir = (id: number, appel: string): Promise<Message[]> =>
  invoke<Message[]>('annuler_souvenir', { id, appel });

/** Une pièce jointe d'une demande (appli\\src\\pieces.rs). */
export interface Piece {
  nom: string;
  genre: 'texte' | 'image';
  /** Le nom de la copie gardée avec la conversation. */
  fichier: string;
  taille: number;
}

/** Une image de la conversation, en adresse `data:` (appli\\src\\pieces.rs). */
export function lireImage(id: number, fichier: string): Promise<string> {
  return invoke<string>('lire_image', { id, fichier });
}

export interface Message {
  pieces?: Piece[];
  /** « verification » et « resume » sont ajoutés par l'appli. */
  role: 'user' | 'assistant' | 'verification' | 'resume';
  contenu: string;
  reflexion?: string;
  /** La réponse s'est arrêtée à la longueur maximale. */
  coupee?: boolean;
  date: number;
  appels?: Appel[];
}

/** Ce qui arrive pendant la réponse (appli\src\discussion.rs). */
export type Morceau =
  /** Toutes les places du moteur sont prises : la réponse attend son tour. */
  | { genre: 'attente' }
  | { genre: 'texte'; texte: string }
  | { genre: 'reflexion'; texte: string }
  | { genre: 'contexte'; occupe: number }
  /** Un message de plus est enregistré. */
  | { genre: 'coupee' }
  | { genre: 'etape' }
  /** Un accord est attendu. */
  | { genre: 'accord' }
  /** Une page vient d'être fabriquée ou refaite. */
  | { genre: 'artefact'; numero: number }
  /** Un agent travaille ; « outil » est vide quand il commence, « fini » quand il a rendu son rapport. */
  | { genre: 'agent'; agent: string; outil: string; sujet: string }
  /** Ce qu'une commande en cours vient d'écrire. */
  | { genre: 'sortie'; texte: string };

export const lireMessages = (id: number): Promise<Message[]> => invoke<Message[]>('lire_messages', { id });

/** Ce qu'un retour en arrière a fait (appli\src\commandes.rs). */
export interface Rembobinage {
  messages: Message[];
  /** Le nombre d'écritures défaites, et les fichiers laissés tels quels parce qu'ils ont changé depuis. */
  defaites: number;
  gardes: string[];
}

/**
 * Retire une demande et tout ce qui la suit ; une copie du fil est gardée. Avec `defaire`, les écritures faites depuis
 * sont défaites aussi (appli\src\commandes.rs).
 */
export const rembobiner = (id: number, index: number, defaire: boolean): Promise<Rembobinage> =>
  invoke<Rembobinage>('rembobiner', { id, index, defaire });

/** Écrit la conversation en Markdown dans le fichier choisi par « Enregistrer sous » (appli\src\commandes.rs). */
export const exporterConversation = (id: number, chemin: string): Promise<void> =>
  invoke<void>('exporter_conversation', { id, chemin });

/** Résume la conversation maintenant, sans attendre le seuil du résumé automatique (appli\src\commandes.rs). */
export const resumerMaintenant = (id: number): Promise<Message[]> =>
  invoke<Message[]>('resumer_maintenant', { id });

/** Une nouvelle demande, une demande corrigée, ou une autre réponse (appli\src\commandes.rs). */
export type Envoi = 'nouveau' | 'corriger' | 'regenerer';

/** Envoie la demande au modèle chargé ; rend le fil complet une fois la réponse finie ou arrêtée. */
export function envoyerMessage(
  demande: {
    id: number;
    texte: string;
    envoi: Envoi;
    /** Les fichiers désignés par « Joindre » ou déposés sur la fenêtre. */
    joints: string[];
    /** La demande à corriger ou à reprendre, par son rang dans le fil ; la dernière si rien n'est dit. */
    index?: number | undefined;
  },
  recevoir: (morceau: Morceau) => void,
): Promise<Message[]> {
  const canal = new Channel<Morceau>();
  canal.onmessage = recevoir;
  return invoke<Message[]>('envoyer_message', { demande, canal });
}

export const arreterReponse = (id: number): Promise<void> => invoke<void>('arreter_reponse', { id });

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
  genre:
    | 'ecriture'
    | 'powershell'
    | 'linux'
    | 'web'
    | 'question'
    | 'verification'
    | 'extension'
    | 'site'
    | 'engagement'
    | 'main'
    | 'competence'
    | 'souvenir';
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
  /** « ancienne » : installée par une autre version d'Atrium, à refaire. */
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

/** Un agent écrit par l'utilisateur (appli\src\agents_perso.rs). */
export interface AgentPerso {
  nom: string;
  description: string;
  outils: string[];
  consigne: string;
  /** Pourquoi le fichier n'est pas utilisable ; absent pour un agent sain. */
  probleme?: string;
}

export const listerAgents = (): Promise<AgentPerso[]> => invoke<AgentPerso[]>('lister_agents');

export const enregistrerAgent = (agent: AgentPerso, neuf: boolean): Promise<AgentPerso[]> =>
  invoke<AgentPerso[]>('enregistrer_agent', { agent, neuf });

export const supprimerAgent = (nom: string): Promise<AgentPerso[]> => invoke<AgentPerso[]>('supprimer_agent', { nom });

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

/** Un réglage du catalogue (appli\src\modeles\fiche.rs). Une clé en « -- » est une option du moteur. */
export interface Reglage {
  cle: string;
  titre: string;
  groupe: string;
  essentiel: boolean;
  aide: string;
  attention: string;
  /** Ce qui se passe quand le champ reste vide. */
  vide: string;
  forme: 'entier' | 'decimal' | 'choix' | 'bascule' | 'drapeau' | 'liste';
  /** Les valeurs d'un « choix ». */
  choix?: string[];
  /** La valeur qui sert quand le champ reste vide, pour les réponses. */
  origine: string | null;
}

/** La fiche d'un modèle : son seul réglage. */
export interface ReglageModele {
  contexte: number;
  contexteMax: number | null;
  valeurs: Record<string, string>;
  reglages: Reglage[];
}

export const lireReglageModele = (chemin: string): Promise<ReglageModele> =>
  invoke<ReglageModele>('lire_reglage_modele', { chemin });

export const enregistrerReglageModele = (
  chemin: string,
  contexte: number,
  valeurs: Record<string, string>,
): Promise<void> => invoke<void>('enregistrer_reglage_modele', { chemin, contexte, valeurs });

export const lireInstructions = (): Promise<string> => invoke<string>('lire_instructions');

export const enregistrerInstructions = (instructions: string): Promise<string> =>
  invoke<string>('enregistrer_instructions', { instructions });

/** Un dépôt GGUF de Hugging Face (appli\src\decouvrir.rs). */
export interface Depot {
  id: string;
  telechargements: number;
  aimes: number;
  licence: string | null;
  /** Il faut un compte : Atrium ne le télécharge pas. */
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

/** Le compte Hugging Face enregistré : son nom, jamais le jeton. */
export interface CompteHuggingFace {
  nom: string | null;
}

export const compteHuggingFace = (): Promise<CompteHuggingFace> => invoke<CompteHuggingFace>('compte_huggingface');

export const enregistrerJetonHuggingFace = (jeton: string): Promise<CompteHuggingFace> =>
  invoke<CompteHuggingFace>('enregistrer_jeton_huggingface', { jeton });

export const oublierJetonHuggingFace = (): Promise<void> => invoke<void>('oublier_jeton_huggingface');

/** Ouvre dans le navigateur la page d'un dépôt, ou sans dépôt celle des jetons. */
export const ouvrirHuggingFace = (depot: string | null): Promise<void> => invoke<void>('ouvrir_huggingface', { depot });

/** Ce que ce compte peut faire d'un dépôt à conditions (appli\src\decouvrir.rs). */
export type AccesModele = 'ouvert' | 'conditions' | 'jeton';

export const accesModele = (depot: string, commit: string): Promise<AccesModele> =>
  invoke<AccesModele>('acces_modele', { depot, commit });

/** Rend le bilan : ce qui a été téléchargé, et où. */
export const telechargerModele = (depot: string, commit: string, version: string, vision: boolean): Promise<string> =>
  invoke<string>('telecharger_modele', { depot, commit, version, vision });

export interface ReglagesAgent {
  delaiMinutes: number;
  langue: string;
  resultats: number;
  /** Proposer le navigateur piloté au modèle. */
  navigateur: boolean;
  /** Les adresses du réseau local qu'il peut ouvrir. */
  exceptions: string[];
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

/** Les fichiers que la suppression d'un modèle emporterait. */
export const apercuSuppressionModele = (chemin: string): Promise<{ nom: string; taille: number }[]> =>
  invoke<{ nom: string; taille: number }[]>('apercu_suppression_modele', { chemin });

/** La liste à jour, et ce qui n'a pas pu partir à la Corbeille, avec sa raison (`null` si tout y est). */
export interface ModeleSupprime {
  inventaire: Inventaire;
  reste: string | null;
}

/** Met le modèle à la Corbeille de Windows. Échoue si rien n'a bougé : le message dit pourquoi. */
export const supprimerModele = (chemin: string): Promise<ModeleSupprime> =>
  invoke<ModeleSupprime>('supprimer_modele', { chemin });

/** Un serveur MCP branché (appli\src\mcp). */
export interface Extension {
  nom: string;
  /** La ligne exacte qui est lancée. */
  commande: string;
  /** Les noms de ses variables ; les valeurs restent chiffrées. */
  variables: string[];
  actif: boolean;
}

export type ModeOutil = 'demander' | 'toujours' | 'non';

export interface OutilExtension {
  nom: string;
  description: string;
  mode: ModeOutil;
}

export const listerExtensions = (): Promise<Extension[]> => invoke<Extension[]>('lister_extensions');

/** Un connecteur du catalogue (appli\src\mcp\catalogue.rs). */
export interface Connecteur {
  id: string;
  nom: string;
  editeur: string;
  quoi: string;
  prerequis: string;
  version: string;
  /** Ce qui sera pris sur Internet ; `taille` en octets, un ordre de grandeur si elle n'est pas exacte. */
  telechargements: { quoi: string; adresse: string; taille: number; exacte: boolean }[];
  /** S'il faut un jeton, comment le créer. */
  aideJeton: string | null;
  ajoute: boolean;
}

export const catalogueConnecteurs = (): Promise<Connecteur[]> => invoke<Connecteur[]>('catalogue_connecteurs');

export const installerConnecteur = (id: string, jeton: string): Promise<void> =>
  invoke<void>('installer_connecteur', { id, jeton });

/** Ouvre dans le navigateur la page où créer le jeton d'un connecteur. */
export const ouvrirPageJeton = (id: string): Promise<void> => invoke<void>('ouvrir_page_jeton', { id });

/** Ce qu'une configuration collée ajouterait, sans rien lancer. */
export const apercuExtensions = (texte: string): Promise<Extension[]> =>
  invoke<Extension[]>('apercu_extensions', { texte });

export const ajouterExtensions = (texte: string): Promise<Extension[]> =>
  invoke<Extension[]>('ajouter_extensions', { texte });

export const activerExtension = (nom: string, actif: boolean): Promise<Extension[]> =>
  invoke<Extension[]>('activer_extension', { nom, actif });

export const retirerExtension = (nom: string): Promise<Extension[]> =>
  invoke<Extension[]>('retirer_extension', { nom });

export const outilsExtension = (nom: string): Promise<OutilExtension[]> =>
  invoke<OutilExtension[]>('outils_extension', { nom });

export const reglerOutilExtension = (nom: string, outil: string, mode: ModeOutil): Promise<void> =>
  invoke<void>('regler_outil_extension', { nom, outil, mode });

export const journalExtension = (nom: string): Promise<string> => invoke<string>('journal_extension', { nom });

/** Ouvre ou retrouve le terminal d'une conversation : rend ce qu'il a déjà affiché, la suite passe par `recevoir`. */
export function ouvrirTerminal(
  id: number,
  colonnes: number,
  lignes: number,
  recevoir: (texte: string) => void,
): Promise<string> {
  const canal = new Channel<string>();
  canal.onmessage = recevoir;
  return invoke<string>('terminal_ouvrir', { id, colonnes, lignes, canal });
}

export const ecrireTerminal = (id: number, texte: string): Promise<void> =>
  invoke<void>('terminal_ecrire', { id, texte });

export const tailleTerminal = (id: number, colonnes: number, lignes: number): Promise<void> =>
  invoke<void>('terminal_taille', { id, colonnes, lignes });

export const fermerTerminal = (id: number): Promise<void> => invoke<void>('terminal_fermer', { id });

/** Une fenêtre à part, après l'accord de Windows. */
export const ouvrirPowershellAdmin = (): Promise<void> => invoke<void>('ouvrir_powershell_admin');

/** Une commande laissée en arrière-plan (appli\srcrriere_plan.rs). */
export interface TacheFond {
  numero: number;
  commande: string;
  /** Millisecondes depuis 1970. */
  debut: number;
  sortie: string;
  /** null tant qu'elle tourne. */
  fin: string | null;
}

export const listerArrierePlan = (id: number): Promise<TacheFond[]> => invoke<TacheFond[]>('lister_arriere_plan', { id });

export const arreterArrierePlan = (id: number, numero: number): Promise<TacheFond[]> =>
  invoke<TacheFond[]>('arreter_arriere_plan', { id, numero });

/** `change` est appelé quand une sortie bouge ; une nouvelle écoute remplace la précédente. */
export function suivreArrierePlan(change: () => void): Promise<void> {
  const canal = new Channel<null>();
  canal.onmessage = change;
  return invoke<void>('suivre_arriere_plan', { canal });
}

/** Le navigateur piloté, une seconde fenêtre de l'appli. */
export interface EtatNavigateur {
  propose: boolean;
  ouvert: boolean;
  mainPrise: boolean;
}

export const etatNavigateur = (): Promise<EtatNavigateur> => invoke<EtatNavigateur>('etat_navigateur');

export const mainNavigateur = (prise: boolean): Promise<EtatNavigateur> =>
  invoke<EtatNavigateur>('main_navigateur', { prise });

/** Efface cookies, connexions et historique du navigateur piloté. */
export const viderNavigateur = (): Promise<void> => invoke<void>('vider_navigateur');

/** Ce que la dictée a installé (appli\src\voix\installation.rs). */
export interface InstallationVoix {
  /** Le modèle et les DLL sont là, aux bonnes tailles. */
  installee: boolean;
  modelePresent: boolean;
  moteurPresent: boolean;
  /** Ce qui reste à télécharger, en octets. */
  aTelecharger: number;
  /** Ce que l'installation occupe sur le disque, en octets. */
  surLeDisque: number;
  /** Le modèle seul, en octets : ce que « Retirer le modèle » supprime. */
  tailleModele: number;
  dossierModele: string;
}

/** La dictée : ce qui est installé, ses deux réglages, et si le modèle est en mémoire. */
export interface EtatVoix {
  installation: InstallationVoix;
  /** Montrer le bouton de dictée dans la saisie. */
  actif: boolean;
  /** Décharger le modèle (environ 0,7 Go) après ce nombre de minutes sans dicter. */
  dechargerApresMinutes: number;
  chargee: boolean;
  modele: string;
  /** Montrer le bouton « Lire » sur les réponses du modèle. */
  lectureActive: boolean;
  /** La vitesse de lecture : 1 est la vitesse normale, de 0,5 à 2. */
  vitesseLecture: number;
  /** Le nom de la voix de Windows choisie ; vide : la première voix française du poste. */
  voixLecture: string;
  /** Qui lit les réponses : la voix de Windows, ou la voix premium (Ming) une fois installée. */
  moteurLecture: 'windows' | 'ming';
  /** La voix intégrée de Ming choisie. */
  voixMing: string;
}

export const etatVoix = (): Promise<EtatVoix> => invoke<EtatVoix>('etat_voix');

/** Télécharge le moteur et le modèle (taille et empreinte vérifiées) ; la progression passe par les tâches. */
export const installerVoix = (): Promise<string> => invoke<string>('installer_voix');

export const retirerVoix = (): Promise<EtatVoix> => invoke<EtatVoix>('retirer_voix');

export const reglerVoix = (actif: boolean, dechargerApresMinutes: number): Promise<EtatVoix> =>
  invoke<EtatVoix>('regler_voix', { actif, dechargerApresMinutes });

/** Règle la lecture à voix haute : le bouton, la vitesse, la voix de Windows, qui lit et la voix de Ming. */
export const reglerLecture = (
  active: boolean,
  vitesse: number,
  voix: string,
  moteur: 'windows' | 'ming',
  voixMing: string,
): Promise<EtatVoix> => invoke<EtatVoix>('regler_lecture', { active, vitesse, voix, moteur, voixMing });

/** La carte graphique NVIDIA du poste, d'après son pilote. */
export interface CarteVoix {
  nom: string;
  memoireMo: number;
  pilote: string;
}

export interface InstallationVoixPremium {
  installee: boolean;
  moteurPresent: boolean;
  modelePresent: boolean;
  /** Ce qui reste à télécharger, en octets. */
  aTelecharger: number;
  /** Ce que l'installation occupe sur le disque, en octets. */
  surLeDisque: number;
  carte: CarteVoix | null;
  /** Pourquoi cette carte ne convient pas (ou pourquoi on n'en voit pas) : dit avant tout téléchargement. */
  carteRefus: string | null;
  /** Les autres applis Aria qui occupent la mémoire vidéo en ce moment. */
  autresApplis: string[];
}

export interface EtatVoixPremium {
  installation: InstallationVoixPremium;
  /** La voix est chargée sur la carte graphique en ce moment. */
  chargee: boolean;
  /** Les voix de Ming que l'appli propose, et celle d'office. */
  voix: string[];
  voixDOffice: string;
}

export const etatVoixPremium = (): Promise<EtatVoixPremium> => invoke<EtatVoixPremium>('etat_voix_premium');

/** Télécharge et pose Python, ses bibliothèques et le modèle (environ 5,2 Go) ; la progression passe par les tâches. */
export const installerVoixPremium = (): Promise<string> => invoke<string>('installer_voix_premium');

export const retirerVoixPremium = (): Promise<EtatVoixPremium> => invoke<EtatVoixPremium>('retirer_voix_premium');

/** Charge la voix sur la carte (de 3 à 10 s) ; rend le temps pris en millisecondes, 0 si elle l'était déjà. */
export const preparerVoixPremium = (): Promise<number> => invoke<number>('preparer_voix_premium');

/** Décharge la voix : la mémoire vidéo revient. */
export const libererVoixPremium = (): Promise<void> => invoke<void>('liberer_voix_premium');

/** Le son d'une phrase : la fréquence (4 octets, petit-boutiste) puis des échantillons 16 bits, un canal. */
export const direPremium = (texte: string, voix: string): Promise<ArrayBuffer> =>
  invoke<ArrayBuffer>('dire_premium', { texte, voix });

/** Charge le modèle maintenant (3 à 5 s) ; rend le temps pris en millisecondes, 0 s'il l'était déjà. */
export const preparerDictee = (): Promise<number> => invoke<number>('preparer_dictee');

/** Décharge le modèle tout de suite. */
export const libererDictee = (): Promise<void> => invoke<void>('liberer_dictee');

/** Le texte d'un enregistrement : 16 kHz, un canal, des `f32` petit-boutistes, envoyés bruts (pas de JSON). */
export const transcrireDictee = (son: Uint8Array): Promise<string> => invoke<string>('transcrire_dictee', son);

/** Le serveur local : ce que la page « Serveur local » montre. */
export interface EtatPasserelle {
  /** La case est cochée. */
  actif: boolean;
  port: number;
  /** Le port écoute vraiment. */
  ecoute: boolean;
  /** L'adresse à donner aux programmes. */
  adresse: string;
  /** Pourquoi elle n'écoute pas alors que la case est cochée. */
  erreur: string | null;
  /** Un modèle est chargé et prêt : sans lui, la passerelle répond 503. */
  modeleCharge: boolean;
}

export const etatPasserelle = (): Promise<EtatPasserelle> => invoke<EtatPasserelle>('etat_passerelle');

/** Coche ou décoche le serveur local, et règle son port. */
export const reglerPasserelle = (active: boolean, port: number): Promise<EtatPasserelle> =>
  invoke<EtatPasserelle>('regler_passerelle', { active, port });

/** Le jeton du serveur local : montré sur demande seulement. */
export const lireJetonPasserelle = (): Promise<string> => invoke<string>('lire_jeton_passerelle');

/** Remplace le jeton : les programmes qui avaient l'ancien sont refusés tout de suite. */
export const renouvelerJetonPasserelle = (): Promise<string> => invoke<string>('renouveler_jeton_passerelle');
