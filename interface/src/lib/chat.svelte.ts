// La discussion : le fil affiché et la réponse en cours. Elle continue si l'on change de page ou de conversation.
import { messageErreur } from 'aria-interface';
import {
  arreterReponse,
  envoyerMessage,
  lireAccord,
  lireMessages,
  repondreAccord,
  repondreQuestion,
  type Accord,
  type Envoi,
  type Message,
} from '../api';
import { suivreAgent, type AgentEnCours } from './agent';
import { chargerCompetences } from './competences.svelte';
import { ajouterSortie } from './duree';
import { derniereDemande } from './fil';
import { JOINTS_MAX, JointsGardes, ajouterJoints, sansEnvoyes } from './joints';
import { relire } from './modele.svelte';
import { vue } from './vue.svelte';

export const chat = $state({
  /** La conversation dont le fil est affiché. */
  id: null as number | null,
  messages: [] as Message[],
  /** La réponse qui arrive, et sa conversation. */
  enCours: null as { id: number; envoi: Envoi; demande: string; texte: string; reflexion: string; relu: boolean } | null,
  /** L'écriture qui attend ta réponse. */
  accord: null as Accord | null,
  /** Monte à chaque étape de l'agent : les listes qui en dépendent se relisent. */
  etapes: 0,
  /** Ce qui est écrit sous le fil, et s'il corrige la dernière demande. */
  saisie: '',
  correction: false,
  /** Les agents au travail pendant la réponse en cours. */
  agents: [] as AgentEnCours[],
  /** Ce que la commande en cours écrit. */
  sortie: '',
  /** Les fichiers à joindre à la prochaine demande, par leur chemin. */
  joints: [] as string[],
  /** Les tokens du contexte occupés après la dernière réponse. */
  occupe: null as number | null,
  erreur: '',
});

const jointsGardes = new JointsGardes();

export async function ouvrir(id: number | null): Promise<void> {
  if (chat.id === id) return;
  chat.joints = jointsGardes.changer(chat.id, id, $state.snapshot(chat.joints));
  chat.id = id;
  chat.messages = [];
  chat.occupe = null;
  chat.erreur = '';
  // Une correction commencée n'a de sens que dans sa conversation.
  if (chat.correction) annulerCorrection();
  if (id === null) return;
  try {
    const lus = await lireMessages(id);
    if (chat.id === id) chat.messages = lus;
  } catch (e) {
    chat.erreur = messageErreur(e);
  }
}

/** Ajoute des fichiers à joindre, et dit ceux qui n'ont pas tenu. */
export function joindre(chemins: string[]): void {
  const { joints, ignores } = ajouterJoints(chat.joints, chemins);
  chat.joints = joints;
  if (ignores > 0) chat.erreur = `${JOINTS_MAX} pièces au plus par demande : ${ignores} non ajoutée(s).`;
}

/** Les pièces parties quittent la conversation qui les a envoyées, affichée ou non. */
function oublierEnvoyes(id: number, envoyes: string[]): void {
  if (chat.id === id) chat.joints = sansEnvoyes(chat.joints, envoyes);
  else jointsGardes.retirer(id, envoyes);
}

export function corriger(): void {
  const derniere = derniereDemande(chat.messages);
  if (!derniere || chat.enCours !== null) return;
  chat.saisie = derniere.contenu;
  chat.correction = true;
}

export function annulerCorrection(): void {
  chat.correction = false;
  chat.saisie = '';
}

/** Envoie la demande ; rend faux si rien n'est parti, pour que la saisie soit gardée. */
export async function envoyer(id: number, demande: string, envoi: Envoi = 'nouveau'): Promise<boolean> {
  if (chat.enCours !== null) return false;
  const derniere = derniereDemande(chat.messages);
  // Une « correction » sans changement demande simplement une autre réponse.
  if (envoi === 'corriger' && derniere?.contenu === demande) envoi = 'regenerer';
  if (envoi === 'regenerer') demande = derniere?.contenu ?? demande;
  chat.erreur = '';
  chat.agents = [];
  chat.sortie = '';
  chat.enCours = { id, envoi, demande, texte: '', reflexion: '', relu: false };
  let parti = false;
  const joints = envoi === 'regenerer' ? [] : $state.snapshot(chat.joints);
  try {
    const message = { id, texte: demande, envoi, joints };
    const fil = await envoyerMessage(message, (morceau) => {
      parti = true;
      if (!chat.enCours) return;
      // L'assistant reprend la parole : les agents qui ont fini sont rangés dans le fil.
      if ((morceau.genre === 'texte' || morceau.genre === 'reflexion') && chat.agents.every((a) => a.fini)) {
        chat.agents = [];
      }
      if (morceau.genre === 'agent') suivreAgent(chat.agents, morceau.agent, morceau.outil, morceau.sujet);
      else if (morceau.genre === 'texte') chat.enCours.texte += morceau.texte;
      else if (morceau.genre === 'reflexion') chat.enCours.reflexion += morceau.texte;
      else if (morceau.genre === 'contexte') chat.occupe = morceau.occupe;
      else if (morceau.genre === 'accord') void lireAccord().then((a) => (chat.accord = a));
      else if (morceau.genre === 'artefact') montrer(morceau.numero);
      else if (morceau.genre === 'sortie') chat.sortie = ajouterSortie(chat.sortie, morceau.texte);
      else {
        chat.sortie = '';
        void etape(id);
      }
    });
    if (chat.id === id) chat.messages = fil;
    oublierEnvoyes(id, joints);
    // Le modèle a pu en créer une : « / » doit la proposer.
    void chargerCompetences().catch(() => {});
    return true;
  } catch (e) {
    chat.erreur = messageErreur(e);
    // Le moteur a pu s'arrêter : la barre du haut ne doit pas continuer à le dire chargé.
    void relire();
    // La demande a pu être enregistrée avant l'échec : le disque fait foi.
    try {
      const fil = await lireMessages(id);
      parti ||= envoi !== 'regenerer' && fil.at(-1)?.contenu === demande;
      if (chat.id === id) chat.messages = fil;
      // La demande enregistrée porte déjà ses pièces : les garder les joindrait une seconde fois.
      if (parti) oublierEnvoyes(id, joints);
    } catch {
      // L'erreur d'origine est déjà affichée.
    }
    return parti;
  } finally {
    chat.enCours = null;
    chat.accord = null;
    chat.agents = [];
    chat.sortie = '';
    chat.etapes++;
  }
}

/** Une page vient d'être fabriquée : le panneau droit s'ouvre dessus. */
function montrer(numero: number): void {
  vue.artefact = numero;
  vue.onglet = 'artefact';
  vue.voletLarge = true;
  vue.voletEtroit = true;
  chat.etapes++;
}

/** Un message de plus est sur le disque : le fil le montre, et la bulle en cours repart de zéro. */
async function etape(id: number): Promise<void> {
  try {
    const fil = await lireMessages(id);
    if (chat.id === id) chat.messages = fil;
    if (chat.enCours?.id === id) Object.assign(chat.enCours, { texte: '', reflexion: '', relu: true });
    chat.etapes++;
  } catch (e) {
    chat.erreur = messageErreur(e);
  }
}

export async function repondre(choix: 'oui' | 'toujours' | 'non'): Promise<void> {
  const accord = chat.accord;
  if (!accord) return;
  chat.accord = null;
  try {
    await repondreAccord(accord.numero, choix);
  } catch (e) {
    chat.erreur = messageErreur(e);
  }
}

export async function repondreALaQuestion(reponse: string): Promise<void> {
  const accord = chat.accord;
  if (!accord || !reponse.trim()) return;
  chat.accord = null;
  try {
    await repondreQuestion(accord.numero, reponse);
  } catch (e) {
    chat.erreur = messageErreur(e);
  }
}

export async function regenerer(): Promise<void> {
  if (chat.id !== null) await envoyer(chat.id, '', 'regenerer');
}

export async function arreter(): Promise<void> {
  try {
    await arreterReponse();
  } catch (e) {
    chat.erreur = messageErreur(e);
  }
}
