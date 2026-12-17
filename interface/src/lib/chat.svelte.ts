// La discussion : le fil affiché et la réponse en cours. Elle continue si l'on change de page ou de conversation.
import { choisirEnregistrement, messageErreur, notifier } from 'aria-interface';
import {
  annulerSouvenir as annulerDansLeFil,
  arreterReponse,
  envoyerMessage,
  exporterConversation,
  lireAccord,
  lireMessages,
  rembobiner as rembobinerFil,
  resumerMaintenant as resumerFil,
  repondreAccord,
  repondreQuestion,
  type Accord,
  type Envoi,
  type Message,
} from '../api';
import type { AgentEnCours } from './agent';
import { chargerCompetences } from './competences.svelte';
import { nomDeFichier, peutExporter } from './exporter';
import { avisRembobinage, derniereDemande } from './fil';
import { JOINTS_MAX, JointsGardes, ajouterJoints, sansEnvoyes } from './joints';
import { relire } from './modele.svelte';
import { evenementDeLAccord, prevenir, type Evenement } from './notifications';
import { nouvelleReponse, recevoir, type Reponse } from './reponses';
import { OccupationsGardees, peutResumer } from './contexte';
import { vue } from './vue.svelte';

export const chat = $state({
  /** La conversation dont le fil est affiché. */
  id: null as number | null,
  messages: [] as Message[],
  /** Les réponses qui arrivent, par conversation. */
  reponses: {} as Record<number, Reponse>,
  /** La réponse de la conversation affichée, s'il y en a une. */
  get enCours(): Reponse | null {
    return this.id === null ? null : (this.reponses[this.id] ?? null);
  },
  /** Une réponse arrive quelque part : le modèle ne change pas pendant ce temps. */
  get moteurOccupe(): boolean {
    return Object.keys(this.reponses).length > 0;
  },
  /** L'écriture qui attend ta réponse. */
  accord: null as Accord | null,
  /** Monte à chaque étape de l'agent : les listes qui en dépendent se relisent. */
  etapes: 0,
  /** Ce qui est écrit sous le fil, et le rang de la demande qu'il corrige. */
  saisie: '',
  correction: null as number | null,
  /** Les agents au travail dans la conversation affichée. */
  get agents(): AgentEnCours[] {
    return this.enCours?.agents ?? [];
  },
  /** Ce que la commande en cours de la conversation affichée écrit. */
  get sortie(): string {
    return this.enCours?.sortie ?? '';
  },
  /** Les fichiers à joindre à la prochaine demande, par leur chemin. */
  joints: [] as string[],
  /** Les tokens du contexte occupés après la dernière réponse. */
  occupe: null as number | null,
  /** Un résumé demandé par « Résumer maintenant » est en route, pour cette conversation. */
  enResume: null as number | null,
  /** Pourquoi le dernier « Résumer maintenant » a échoué : montré sous le bouton, pas au bas du fil. */
  erreurResume: '',
  /** Ce que dit le dernier geste sur la conversation (export, retour en arrière). Un export est en route si `enExport`. */
  avis: '',
  enExport: false,
  erreur: '',
});

const jointsGardes = new JointsGardes();
const occupationsGardees = new OccupationsGardees();
/** Les erreurs d'une réponse arrivées pendant qu'on regardait une autre conversation : montrées en y revenant. */
const erreursGardees = new Map<number, string>();

/** Prévient l'utilisateur qu'il doit regarder : rien n'est montré fenêtre devant ; sinon un clic revient sur `id`. */
function avertir(evenement: Evenement, id: number): void {
  void prevenir(evenement, id, notifier, (conversation) => {
    vue.choisie = conversation;
  });
}

export async function ouvrir(id: number | null): Promise<void> {
  if (chat.id === id) return;
  chat.joints = jointsGardes.changer(chat.id, id, $state.snapshot(chat.joints));
  chat.id = id;
  chat.messages = [];
  chat.erreurResume = '';
  chat.avis = '';
  chat.occupe = occupationsGardees.lire(id);
  chat.erreur = (id !== null && erreursGardees.get(id)) || '';
  if (id !== null) erreursGardees.delete(id);
  // Une correction commencée n'a de sens que dans sa conversation.
  if (chat.correction !== null) annulerCorrection();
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

export function corriger(index: number): void {
  const demande = chat.messages[index];
  if (demande?.role !== 'user' || chat.enCours !== null) return;
  chat.saisie = demande.contenu;
  chat.correction = index;
}

/** Défait ce que le modèle vient de retenir ou d'oublier. */
export async function annulerSouvenir(appel: string): Promise<void> {
  const id = chat.id;
  if (id === null || chat.enCours !== null) return;
  chat.erreur = '';
  try {
    const fil = await annulerDansLeFil(id, appel);
    if (chat.id === id) chat.messages = fil;
  } catch (e) {
    if (chat.id === id) chat.erreur = messageErreur(e);
  }
}

export function annulerCorrection(): void {
  chat.correction = null;
  chat.saisie = '';
}

/**
 * Revient juste avant une demande, et la remet dans la saisie ; rend vrai si c'est fait. Avec `defaire`, les fichiers
 * écrits depuis reviennent aussi à leur état d'avant.
 */
export async function rembobiner(index: number, defaire = false): Promise<boolean> {
  const id = chat.id;
  const demande = chat.messages[index];
  if (id === null || demande?.role !== 'user' || chat.enCours !== null) return false;
  chat.erreur = '';
  chat.avis = '';
  try {
    const fait = await rembobinerFil(id, index, defaire);
    if (chat.id !== id) return false;
    chat.messages = fait.messages;
    chat.avis = avisRembobinage(fait.defaites, fait.gardes);
    chat.saisie = demande.contenu;
    chat.correction = null;
    chat.etapes++;
    return true;
  } catch (e) {
    chat.erreur = messageErreur(e);
    return false;
  }
}

/**
 * Résume la conversation maintenant. Le fil reste entier ; le résumé s'y ajoute. Le relevé du contexte est oublié : le
 * vrai chiffre revient avec la réponse suivante.
 */
export async function resumerMaintenant(): Promise<void> {
  const id = chat.id;
  if (id === null || !peutResumer(chat.messages, chat.enCours !== null, chat.enResume !== null)) return;
  chat.erreurResume = '';
  chat.enResume = id;
  try {
    const fil = await resumerFil(id);
    occupationsGardees.oublier(id);
    if (chat.id === id) {
      chat.messages = fil;
      chat.occupe = null;
      chat.etapes++;
    }
  } catch (e) {
    if (chat.id === id) chat.erreurResume = messageErreur(e);
  } finally {
    chat.enResume = null;
  }
}

/** Exporte la conversation affichée en Markdown, dans le fichier que l'utilisateur choisit. Annuler n'écrit rien. */
export async function exporter(titre: string): Promise<void> {
  const id = chat.id;
  if (id === null || !peutExporter(chat.messages, chat.enExport)) return;
  chat.avis = '';
  chat.enExport = true;
  try {
    const chemin = await choisirEnregistrement({
      titre: 'Exporter la conversation',
      nomPropose: nomDeFichier(titre),
      filtres: [{ nom: 'Markdown', extensions: ['md'] }],
    });
    if (chemin === null) return;
    await exporterConversation(id, chemin);
    if (chat.id === id) chat.avis = 'Conversation exportée.';
  } catch (e) {
    if (chat.id === id) chat.avis = messageErreur(e);
  } finally {
    chat.enExport = false;
  }
}

/** Envoie la demande ; rend faux si rien n'est parti, pour que la saisie soit gardée. */
export async function envoyer(
  id: number,
  demande: string,
  envoi: Envoi = 'nouveau',
  index?: number,
): Promise<boolean> {
  if (chat.reponses[id]) return false;
  const rang = envoi === 'nouveau' ? undefined : (index ?? derniereDemande(chat.messages)?.index);
  const visee = rang === undefined ? undefined : chat.messages[rang];
  // Une « correction » sans changement demande simplement une autre réponse.
  if (envoi === 'corriger' && visee?.contenu === demande) envoi = 'regenerer';
  if (envoi === 'regenerer') demande = visee?.contenu ?? demande;
  chat.erreur = '';
  chat.reponses[id] = nouvelleReponse(id, envoi, demande, rang);
  let parti = false;
  const joints = envoi === 'regenerer' ? [] : $state.snapshot(chat.joints);
  try {
    const message = { id, texte: demande, envoi, joints, index: rang };
    const fil = await envoyerMessage(message, (morceau) => {
      parti = true;
      const reponse = chat.reponses[id];
      if (!reponse || recevoir(reponse, morceau)) return;
      if (morceau.genre === 'contexte') {
        occupationsGardees.retenir(id, morceau.occupe);
        if (chat.id === id) chat.occupe = morceau.occupe;
      } else if (morceau.genre === 'accord') {
        void lireAccord().then((a) => {
          chat.accord = a;
          if (a) avertir(evenementDeLAccord(a.genre), a.conversation);
        });
      } else if (morceau.genre === 'artefact') {
        if (chat.id === id) montrer(morceau.numero);
      } else {
        reponse.sortie = '';
        void etape(id);
      }
    });
    if (chat.id === id) chat.messages = fil;
    oublierEnvoyes(id, joints);
    // Le modèle a pu en créer une : « / » doit la proposer.
    void chargerCompetences().catch(() => {});
    avertir('fini', id);
    return true;
  } catch (e) {
    const erreur = messageErreur(e);
    if (chat.id === id) chat.erreur = erreur;
    else erreursGardees.set(id, erreur);
    avertir('erreur', id);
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
    delete chat.reponses[id];
    if (chat.accord?.conversation === id) chat.accord = null;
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
    const reponse = chat.reponses[id];
    if (reponse) Object.assign(reponse, { texte: '', reflexion: '', relu: true });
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

export async function regenerer(index: number): Promise<void> {
  if (chat.id !== null) await envoyer(chat.id, '', 'regenerer', index);
}

/** Arrête la réponse de la conversation affichée, et elle seule. */
export async function arreter(): Promise<void> {
  if (chat.id === null) return;
  try {
    await arreterReponse(chat.id);
  } catch (e) {
    chat.erreur = messageErreur(e);
  }
}
