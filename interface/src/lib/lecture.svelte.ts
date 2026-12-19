// L'état de la lecture à voix haute, partagé par le fil des réponses et la page « Voix » des Réglages.
//
// Deux voix. Celle de Windows, installée sur le poste, que la page fait parler par la synthèse vocale du navigateur : le
// texte ne sort pas du PC, aucun fichier n'est écrit, aucun port n'est ouvert, et une voix en ligne est refusée. Et la
// voix premium (Ming, sur la carte graphique) une fois installée : l'appli rend le son de chaque phrase, que la page
// joue pendant que la suivante se calcule. Si la voix premium échoue au premier morceau, celle de Windows reprend.
import { messageErreur } from 'aria-interface';
import { direPremium, preparerVoixPremium, reglerLecture } from '../api';
import { bornerVitesse, choisirVoix, fragmenter, texteALire, voixLocalesFrancaises } from './lecture';
import { lirePremium, premium, premiumInstallee } from './premium.svelte';
import { PlanDeLecture, RHO_DEFAUT, decoderSon, rhoMesure, taillePermise } from './voixPremium';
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
  /** La voix premium se charge sur la carte graphique (de 3 à 10 s la première fois). */
  chargement: false,
  /** Le temps entre l'ordre de lire et le premier son de la dernière lecture, en millisecondes. */
  demarrageMs: null as number | null,
  /** Ce qui a empêché la lecture, montré sous le bouton de la réponse concernée. */
  erreur: '',
  /** La réponse (ou l'exemple) dont la lecture a échoué. */
  erreurId: '',
  /** Ce qui s'est passé sans empêcher la lecture : la voix premium a échoué, celle de Windows a pris le relais. */
  avertissement: '',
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

/** Lit les réglages de la voix, les voix françaises du poste et l'état de la voix premium. À appeler quand on affiche un bouton de lecture. */
export async function preparerLecture(): Promise<void> {
  if (!voix.etat) await lireEtatVoix();
  await lirePremium();
  const locales = voixLocalesFrancaises(await voixDuSysteme());
  lecture.voix = locales.map((v) => v.name);
  lecture.voixLues = true;
}

/** La voix premium lit-elle ? Elle est choisie, et installée. */
function avecPremium(): boolean {
  return voix.etat?.moteurLecture === 'ming' && premiumInstallee();
}

/** Le bouton « Lire » est montré : le réglage est en place et une voix peut lire (celle de Windows, ou la premium). */
export function lecturePossible(): boolean {
  return (voix.etat?.lectureActive ?? true) && (lecture.voix.length > 0 || avecPremium());
}

// --- La voix premium : du son joué par WebAudio, phrase après phrase.
let contexte: AudioContext | null = null;
let sources: AudioBufferSourceNode[] = [];

function arreterPremium(): void {
  for (const s of sources) {
    try {
      s.stop();
    } catch {
      // Déjà finie.
    }
  }
  sources = [];
  void contexte?.close();
  contexte = null;
  lecture.chargement = false;
}

/** Arrête la lecture en cours, s'il y en a une. */
export function arreter(): void {
  jeton++;
  synthese()?.cancel();
  arreterPremium();
  lecture.id = '';
}

/** Lit avec la voix premium. Rend `faux` si elle n'a rien pu dire du tout : l'appelant passe alors à Windows. */
async function parlerPremium(id: string, texte: string, mien: number, debut: number): Promise<boolean> {
  const plan = new PlanDeLecture(texte);
  lecture.id = id;
  lecture.chargement = true;
  try {
    await preparerVoixPremium();
  } catch (e) {
    if (mien !== jeton) return true;
    lecture.chargement = false;
    lecture.id = '';
    lecture.avertissement = `La voix premium n'a pas pu se charger (${messageErreur(e)}) : la voix de Windows lit à sa place.`;
    return false;
  }
  if (mien !== jeton) return true;
  lecture.chargement = false;
  const sortie = new AudioContext();
  contexte = sortie;
  const nomVoix = voix.etat?.voixMing ?? 'UK_Charlotte';
  let fin = sortie.currentTime;
  let derniere: AudioBufferSourceNode | null = null;
  // Le morceau suivant se calcule pendant que celui-ci se joue ; sa taille se règle sur l'avance du son et sur la
  // vitesse mesurée de la carte : trop long, il ferait taire la lecture au milieu du texte.
  let courant = plan.suivant();
  if (courant === undefined) return true;
  let attendue = direPremium(courant, nomVoix);
  let demandeLe = performance.now();
  let rho = RHO_DEFAUT;
  for (let n = 0; courant !== undefined; n++) {
    let corps: ArrayBuffer;
    try {
      corps = await attendue;
    } catch (e) {
      if (mien !== jeton) return true;
      if (n === 0) {
        // Sans arrêt complet : la lecture est encore la nôtre, et celle de Windows va la reprendre.
        arreterPremium();
        lecture.id = '';
        lecture.avertissement = `La voix premium n'a pas pu lire (${messageErreur(e)}) : la voix de Windows lit à sa place.`;
        return false;
      }
      arreter();
      echec(id, `La voix premium s'est arrêtée (${messageErreur(e)}).`);
      return true;
    }
    if (mien !== jeton) return true;
    const calculS = (performance.now() - demandeLe) / 1000;
    try {
      const son = decoderSon(corps);
      const tampon = sortie.createBuffer(1, son.echantillons.length, son.taux);
      tampon.getChannelData(0).set(son.echantillons);
      const source = sortie.createBufferSource();
      source.buffer = tampon;
      source.connect(sortie.destination);
      const quand = Math.max(sortie.currentTime + 0.03, fin);
      source.start(quand);
      fin = quand + tampon.duration;
      sources.push(source);
      derniere = source;
      rho = rhoMesure(calculS, tampon.duration);
    } catch (e) {
      arreter();
      echec(id, messageErreur(e));
      return true;
    }
    if (n === 0) lecture.demarrageMs = Math.round(performance.now() - debut);
    const suivant = plan.suivant(taillePermise(fin - sortie.currentTime, rho));
    if (suivant !== undefined) {
      attendue = direPremium(suivant, nomVoix);
      demandeLe = performance.now();
    }
    courant = suivant;
  }
  if (derniere) {
    derniere.onended = () => {
      if (mien === jeton) arreter();
    };
  }
  return true;
}

/** Lit avec la voix de Windows, phrase par phrase : elle démarre sur la première pendant qu'on prépare les autres. */
async function parlerWindows(id: string, texte: string, mien: number, debut: number): Promise<void> {
  const s = synthese();
  if (!s) {
    echec(id, "Cette fenêtre n'a pas de synthèse vocale.");
    return;
  }
  const choisie = choisirVoix(await voixDuSysteme(), voix.etat?.voixLecture ?? '');
  if (mien !== jeton) return;
  if (!choisie) {
    echec(
      id,
      'Aucune voix française n’est installée sur ce PC. Ajoute-en une dans les paramètres de Windows (« Heure et langue », « Voix »).',
    );
    return;
  }
  const morceaux = fragmenter(texte);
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

/** Lit un texte : le Markdown devient du texte à dire, puis la voix choisie le dit. */
async function parler(id: string, source: string): Promise<void> {
  arreter();
  lecture.erreur = '';
  lecture.erreurId = '';
  lecture.avertissement = '';
  lecture.demarrageMs = null;
  const texte = texteALire(source);
  if (fragmenter(texte).length === 0) {
    echec(id, 'Il n’y a rien à lire dans cette réponse.');
    return;
  }
  const mien = ++jeton;
  const debut = performance.now();
  if (avecPremium() && (await parlerPremium(id, texte, mien, debut))) return;
  if (mien !== jeton) return;
  await parlerWindows(id, texte, mien, debut);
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

/** Enregistre le bouton, la vitesse, les voix et qui lit. Le réglage change la lecture suivante, pas celle en cours. */
export async function regler(
  active: boolean,
  vitesse: number,
  nomVoix: string,
  moteur: 'windows' | 'ming',
  voixMing: string,
): Promise<void> {
  try {
    voix.etat = await reglerLecture(active, bornerVitesse(vitesse), nomVoix, moteur, voixMing);
    if (!active) arreter();
  } catch (e) {
    echec(EXEMPLE, messageErreur(e));
    await lireEtatVoix();
  }
}

/** Ce que la voix premium dit d'elle-même pour la page « Voix » : la carte et les autres applis qui l'occupent. */
export function premiumAvertit(): string[] {
  const installation = premium.etat?.installation;
  if (!installation) return [];
  const lignes: string[] = [];
  if (installation.autresApplis.length > 0) {
    lignes.push(
      `Une autre appli Aria occupe la carte graphique en ce moment (${installation.autresApplis.join(', ')}) : la voix peut aller plus lentement.`,
    );
  }
  return lignes;
}
