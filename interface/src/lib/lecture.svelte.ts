// L'état de la lecture à voix haute, partagé par le fil des réponses et la page « Voix » des Réglages.
//
// La voix est celle de Windows, installée sur le poste, que la page fait parler par la synthèse vocale du navigateur :
// le texte ne sort pas du PC, aucun fichier n'est écrit, aucun port n'est ouvert. Une voix en ligne est refusée.
import { messageErreur } from 'aria-interface';
import { reglerLecture } from '../api';
import { bornerVitesse, choisirVoix, fragmenter, texteALire, voixLocalesFrancaises } from './lecture';
import { lire as lireEtatVoix, voix } from './voix.svelte';

/** L'identifiant sous lequel l'exemple de la page « Voix » se lit. */
export const EXEMPLE = 'exemple';
const TEXTE_EXEMPLE = "Bonjour, je suis la voix qui lit les réponses d'Atrium. Tout se passe sur ton PC.";

export const lecture = $state({
  /** La réponse qu'on lit en ce moment, vide au repos. */
  id: '',
  /** Les noms des voix françaises du poste ; vide tant qu'elles ne sont pas lues. */
  voix: [] as string[],
  /** Les voix sont lues : sans cela, « aucune voix » voudrait dire « pas encore lue ». */
  voixLues: false,
  /** Le temps entre l'ordre de lire et le premier son de la dernière lecture, en millisecondes. */
  demarrageMs: null as number | null,
  /** Ce qui a empêché la lecture, montré sous le bouton de la réponse concernée. */
  erreur: '',
  /** La réponse (ou l'exemple) dont la lecture a échoué. */
  erreurId: '',
});

function echec(id: string, message: string): void {
  lecture.erreur = message;
  lecture.erreurId = id;
}

/** Le numéro de la lecture en cours : un arrêt le change, et les évènements d'une lecture périmée sont ignorés. */
let jeton = 0;

const synthese = (): SpeechSynthesis | null =>
  typeof window !== 'undefined' && 'speechSynthesis' in window ? window.speechSynthesis : null;

/** Les voix du système. Elles se chargent à l'ouverture de la page : on attend leur annonce, deux secondes au plus. */
function voixDuSysteme(): Promise<SpeechSynthesisVoice[]> {
  const s = synthese();
  if (!s) return Promise.resolve([]);
  const deja = s.getVoices();
  if (deja.length > 0) return Promise.resolve(deja);
  return new Promise((resolu) => {
    let minuterie: ReturnType<typeof setTimeout> | undefined;
    const fin = () => {
      clearTimeout(minuterie);
      s.removeEventListener('voiceschanged', fin);
      resolu(s.getVoices());
    };
    s.addEventListener('voiceschanged', fin);
    minuterie = setTimeout(fin, 2000);
  });
}

/** Lit les réglages de la voix et les voix françaises du poste. À appeler quand on affiche un bouton de lecture. */
export async function preparerLecture(): Promise<void> {
  if (!voix.etat) await lireEtatVoix();
  const locales = voixLocalesFrancaises(await voixDuSysteme());
  lecture.voix = locales.map((v) => v.name);
  lecture.voixLues = true;
}

/** Le bouton « Lire » est montré : le réglage est en place et le poste a au moins une voix française. */
export function lecturePossible(): boolean {
  return (voix.etat?.lectureActive ?? true) && lecture.voix.length > 0;
}

/** Arrête la lecture en cours, s'il y en a une. */
export function arreter(): void {
  jeton++;
  synthese()?.cancel();
  lecture.id = '';
}

/** Lit un texte, phrase par phrase : la voix démarre sur la première pendant qu'on prépare les autres. */
async function parler(id: string, source: string): Promise<void> {
  arreter();
  lecture.erreur = '';
  lecture.erreurId = '';
  lecture.demarrageMs = null;
  const s = synthese();
  if (!s) {
    echec(id, "Cette fenêtre n'a pas de synthèse vocale.");
    return;
  }
  const morceaux = fragmenter(texteALire(source));
  if (morceaux.length === 0) {
    echec(id, 'Il n’y a rien à lire dans cette réponse.');
    return;
  }
  const mien = ++jeton;
  const debut = performance.now();
  const choisie = choisirVoix(await voixDuSysteme(), voix.etat?.voixLecture ?? '');
  if (mien !== jeton) return;
  if (!choisie) {
    echec(
      id,
      'Aucune voix française n’est installée sur ce PC. Ajoute-en une dans les paramètres de Windows (« Heure et langue », « Voix »).',
    );
    return;
  }
  const vitesse = bornerVitesse(voix.etat?.vitesseLecture ?? 1);
  lecture.id = id;
  morceaux.forEach((morceau, n) => {
    const parole = new SpeechSynthesisUtterance(morceau);
    parole.voice = choisie;
    parole.lang = choisie.lang;
    parole.rate = vitesse;
    if (n === 0) {
      parole.onstart = () => {
        if (mien === jeton) lecture.demarrageMs = Math.round(performance.now() - debut);
      };
    }
    if (n === morceaux.length - 1) {
      parole.onend = () => {
        if (mien === jeton) lecture.id = '';
      };
    }
    parole.onerror = (e) => {
      if (mien !== jeton || e.error === 'interrupted' || e.error === 'canceled') return;
      arreter();
      echec(id, `La lecture s’est arrêtée (${e.error}).`);
    };
    s.speak(parole);
  });
}

/** Lit la réponse `id`, ou l'arrête si c'est elle qu'on lit. */
export async function lireReponse(id: string, source: string): Promise<void> {
  if (lecture.id === id) {
    arreter();
    return;
  }
  await parler(id, source);
}

/** Lit l'exemple de la page « Voix », ou l'arrête. */
export async function lireExemple(): Promise<void> {
  await lireReponse(EXEMPLE, TEXTE_EXEMPLE);
}

/** Enregistre le bouton, la vitesse et la voix. Le réglage change aussi la lecture suivante, pas celle en cours. */
export async function regler(active: boolean, vitesse: number, nomVoix: string): Promise<void> {
  try {
    voix.etat = await reglerLecture(active, bornerVitesse(vitesse), nomVoix);
    if (!active) arreter();
  } catch (e) {
    echec(EXEMPLE, messageErreur(e));
    await lireEtatVoix();
  }
}
