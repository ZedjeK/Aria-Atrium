// L'état de la dictée, partagé par la page « Voix » des Réglages et le bouton de la saisie, et la capture du micro.
//
// Le son va du micro à un enregistrement en mémoire, puis à l'appli, qui le donne au modèle : il n'est écrit nulle part,
// ni sur le disque ni au journal. Le micro ne s'ouvre qu'à l'appui sur le bouton et se referme à la fin de la dictée.
import { messageErreur } from 'aria-interface';
import {
  etatVoix,
  installerVoix,
  libererDictee,
  preparerDictee,
  reglerVoix,
  retirerVoix,
  transcrireDictee,
  type EtatVoix,
} from '../api';
import {
  DELAI_AUTORISATION_MS,
  DUREE_MAX_S,
  DUREE_MIN_S,
  TAUX,
  assembler,
  avecDelai,
  enOctets,
  messageMicro,
  secondes,
} from './dictee';

export const voix = $state({
  etat: null as EtatVoix | null,
  /** Le téléchargement est en cours. */
  installation: false,
  /** Le dernier bilan ou la dernière erreur, montré sur la page « Voix ». */
  message: '',
  erreur: false,
});

function dire(message: string, erreur = false) {
  voix.message = message;
  voix.erreur = erreur;
}

export async function lire(): Promise<void> {
  try {
    voix.etat = await etatVoix();
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export async function installer(): Promise<void> {
  if (voix.installation) return;
  voix.installation = true;
  try {
    dire(await installerVoix());
  } catch (e) {
    dire(messageErreur(e), true);
  } finally {
    voix.installation = false;
    await lire();
  }
}

export async function retirer(): Promise<void> {
  try {
    voix.etat = await retirerVoix();
    dire('Le modèle de dictée est retiré.');
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export async function regler(actif: boolean, dechargerApresMinutes: number): Promise<void> {
  try {
    voix.etat = await reglerVoix(actif, dechargerApresMinutes);
  } catch (e) {
    dire(messageErreur(e), true);
    await lire();
  }
}

/** Où en est la dictée, pour le bouton de la saisie. */
export const dictee = $state({
  phase: 'repos' as 'repos' | 'demarrage' | 'ecoute' | 'transcription',
  /** Le temps écouté, en secondes. */
  ecoute: 0,
  /** Le modèle se charge pendant qu'on parle. */
  chargement: false,
});

let flux: MediaStream | null = null;
let contexte: AudioContext | null = null;
let morceaux: Float32Array[] = [];
let minuterie: ReturnType<typeof setInterval> | null = null;
let preparation: Promise<number> | null = null;
/** Le numéro de la dictée en cours : annuler le change, et ce qui arrive ensuite d'une dictée périmée est refermé. */
let tour = 0;
/** La fin automatique à la durée maximale : elle appelle la même fonction que le bouton. */
let finAutomatique: (() => void) | null = null;

/** Ferme le micro et vide l'enregistrement : à la fin d'une dictée, qu'elle ait réussi ou non. */
function fermer() {
  if (minuterie !== null) clearInterval(minuterie);
  minuterie = null;
  for (const piste of flux?.getTracks() ?? []) piste.stop();
  flux = null;
  void contexte?.close();
  contexte = null;
}

/**
 * Ouvre le micro et commence à écouter, et rend vrai. Le modèle se charge en même temps (3 à 5 s) : au moment où la
 * personne a fini de parler, il est prêt. `arretAuto` est appelé à la durée maximale, pour que la page termine comme au
 * clic. Rend faux si la dictée a été annulée pendant la demande d'autorisation de Windows.
 *
 * La première fois, WebView2 demande l'autorisation : la page attend la réponse au plus 30 s, et une autorisation qui
 * arrive après l'annulation ou le délai referme aussitôt le micro (il ne s'ouvre jamais sans que quelqu'un l'attende).
 */
export async function commencer(arretAuto: () => void): Promise<boolean> {
  if (dictee.phase !== 'repos') return false;
  dictee.phase = 'demarrage';
  morceaux = [];
  const mien = ++tour;
  const fermerSiPerime = (piste: MediaStream) => {
    if (mien !== tour) for (const p of piste.getTracks()) p.stop();
  };
  const demande = navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true },
    video: false,
  });
  // Un micro qui arrive après l'annulation ou le délai est refermé tout de suite.
  demande.then(fermerSiPerime, () => undefined);
  try {
    flux = await avecDelai(demande, DELAI_AUTORISATION_MS);
    if (mien !== tour) return false;
    contexte = new AudioContext({ sampleRate: TAUX });
    await contexte.audioWorklet.addModule('/capture-dictee.js');
    if (mien !== tour) return false;
    const source = contexte.createMediaStreamSource(flux);
    // Sans sortie : le son n'est jamais renvoyé dans les haut-parleurs.
    const noeud = new AudioWorkletNode(contexte, 'capture-dictee', { numberOfInputs: 1, numberOfOutputs: 0 });
    noeud.port.onmessage = (e: MessageEvent<Float32Array>) => {
      morceaux.push(e.data);
    };
    source.connect(noeud);
  } catch (e) {
    // Le délai passé, ou une autre erreur : plus rien ne doit rester ouvert, même si l'autorisation vient ensuite.
    if (mien === tour) {
      tour++;
      fermer();
      dictee.phase = 'repos';
      throw new Error(messageMicro(e));
    }
    return false;
  }
  dictee.ecoute = 0;
  dictee.chargement = true;
  preparation = preparerDictee();
  // Une erreur de chargement est dite à la fin de la dictée ; ici, on évite seulement un rejet sans écouteur.
  preparation.then(
    () => (dictee.chargement = false),
    () => (dictee.chargement = false),
  );
  finAutomatique = arretAuto;
  dictee.phase = 'ecoute';
  const debut = Date.now();
  minuterie = setInterval(() => {
    dictee.ecoute = (Date.now() - debut) / 1000;
    if (dictee.ecoute >= DUREE_MAX_S) finAutomatique?.();
  }, 250);
  return true;
}
/** Termine : ferme le micro et rend le texte dit (vide si rien n'a été entendu). */
export async function terminer(): Promise<string> {
  if (dictee.phase !== 'ecoute') return '';
  const attendu = preparation;
  fermer();
  finAutomatique = null;
  const son = assembler(morceaux);
  morceaux = [];
  if (secondes(son) < DUREE_MIN_S) {
    dictee.phase = 'repos';
    return '';
  }
  dictee.phase = 'transcription';
  try {
    // Le modèle est prêt, ou son erreur est dite ici : il est introuvable, altéré ou n'entre pas en mémoire.
    await attendu;
    return await transcrireDictee(enOctets(son));
  } finally {
    dictee.phase = 'repos';
    preparation = null;
  }
}

/** Abandonne : le micro se ferme, ce qui a été dit est oublié. */
export function annuler(): void {
  if (dictee.phase === 'repos') return;
  tour++;
  fermer();
  finAutomatique = null;
  morceaux = [];
  preparation = null;
  dictee.phase = 'repos';
}

/** Décharge le modèle tout de suite (la mémoire revient), sans attendre le délai. */
export async function decharger(): Promise<void> {
  try {
    await libererDictee();
  } finally {
    await lire();
  }
}
