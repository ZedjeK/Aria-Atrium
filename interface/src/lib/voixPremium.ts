// La voix premium (Ming 3.0) côté page : lire le son qui revient de l'appli et découper le texte pour elle.
//
// Le son arrive en un seul bloc par phrase : 4 octets de fréquence (petit-boutiste), puis des échantillons 16 bits
// petit-boutistes, un canal. Rien ici ne touche au réseau ni au disque.
import { fragmenter, LONGUEUR_MAX } from './lecture';

/** Les fréquences que l'appli accepte du travailleur (Ming rend du 44,1 kHz). */
export const TAUX_MIN = 8_000;
export const TAUX_MAX = 48_000;

/**
 * Le premier morceau est court : la lecture doit démarrer tôt, et le calcul d'un morceau dure de 0,8 à 1 seconde par
 * seconde de parole, plus environ 0,5 s par demande (mesuré le 2026-12-19 sur une RTX 4080 SUPER : 48 caractères, soit
 * 3,6 s de parole, se calculent en 2,8 à 3,0 s). À 40 caractères, le premier son arrive vers 2,6 s.
 */
export const PREMIER_MORCEAU_MAX = 40;

/** Les plus courts et les plus longs morceaux suivants. Au-delà de 140 caractères, un silence se risque dès que la carte est occupée ailleurs. */
export const MORCEAU_MIN = 30;
export const MORCEAU_MAX = 140;

/** Ce que la voix de Ming fait : environ 15 caractères par seconde de parole, et un temps fixe par demande. */
export const CARACTERES_PAR_SECONDE = 15;
export const DEMANDE_FIXE_S = 0.5;

/** Le calcul d'une seconde de parole dure RHO secondes : 0,8 d'ordinaire ; bornes pour une mesure aberrante. */
export const RHO_DEFAUT = 0.9;
const RHO_MIN = 0.4;
const RHO_MAX = 2;

/** Ramène une mesure de calcul (secondes de calcul par seconde de parole) dans ses bornes. */
export function rhoMesure(calculS: number, parleS: number): number {
  if (!Number.isFinite(calculS) || !Number.isFinite(parleS) || parleS <= 0) return RHO_DEFAUT;
  return Math.min(RHO_MAX, Math.max(RHO_MIN, (calculS - DEMANDE_FIXE_S) / parleS));
}

/**
 * La taille du morceau suivant, en caractères. `tamponS` est le son déjà prêt qui reste à jouer quand on lance son
 * calcul ; `rho` la vitesse mesurée de la carte. Le calcul doit finir avant la fin de ce son : sinon la lecture se
 * tait au milieu d'un texte. Une carte rapide ou un tampon plein donne un long morceau (moins de coupures), une carte
 * occupée ou un tampon court un morceau plus petit.
 */
export function taillePermise(tamponS: number, rho: number): number {
  const r = Number.isFinite(rho) ? Math.min(RHO_MAX, Math.max(RHO_MIN, rho)) : RHO_DEFAUT;
  const t = Number.isFinite(tamponS) ? Math.max(0, tamponS) : 0;
  const parleS = (t - DEMANDE_FIXE_S) / r;
  return Math.round(Math.min(MORCEAU_MAX, Math.max(MORCEAU_MIN, parleS * CARACTERES_PAR_SECONDE)));
}

/** Un son prêt à être joué : des échantillons de -1 à 1 à `taux` Hz. */
export interface SonDecode {
  taux: number;
  echantillons: Float32Array;
}

/**
 * Le texte à dire, morceau après morceau, pour la voix premium. Le premier morceau est court (`PREMIER_MORCEAU_MAX`),
 * pour démarrer vite ; la taille de chacun des suivants est donnée à l'appel (voir [`taillePermise`]). Une phrase trop
 * longue se coupe à la dernière virgule (ou au dernier espace) de la taille permise, le reste attendant son tour ; des
 * phrases courtes se regroupent, sauf la première, qui reste seule pour que le son démarre sans attendre. Le texte
 * n'est jamais modifié : les morceaux, mis bout à bout, redonnent les phrases.
 */
export class PlanDeLecture {
  private readonly phrases: string[];
  private commence = false;

  constructor(texte: string) {
    this.phrases = fragmenter(texte, LONGUEUR_MAX);
  }

  /** Reste-t-il du texte à dire ? */
  get fini(): boolean {
    return this.phrases.length === 0;
  }

  /** Le morceau suivant, d'au plus `taille` caractères (le premier appel prend `PREMIER_MORCEAU_MAX`), ou rien. */
  suivant(taille: number = MORCEAU_MIN): string | undefined {
    let morceau = this.phrases.shift();
    if (morceau === undefined) return undefined;
    const cible = this.commence ? Math.max(1, Math.floor(taille)) : PREMIER_MORCEAU_MAX;
    if (morceau.length > cible) {
      const tete = fragmenter(morceau, cible)[0] ?? morceau;
      const reste = morceau.startsWith(tete) ? morceau.slice(tete.length).trim() : '';
      if (reste !== '') {
        this.phrases.unshift(reste);
        morceau = tete;
      }
    } else if (this.commence) {
      let suite = this.phrases[0];
      while (suite !== undefined && morceau.length + 1 + suite.length <= cible) {
        morceau = `${morceau} ${suite}`;
        this.phrases.shift();
        suite = this.phrases[0];
      }
    }
    this.commence = true;
    return morceau;
  }
}

/** Lit le corps d'une réponse de `dire_premium`. */
export function decoderSon(corps: ArrayBuffer): SonDecode {
  if (corps.byteLength < 6) throw new Error('Le son reçu est vide.');
  const vue = new DataView(corps);
  const taux = vue.getUint32(0, true);
  if (taux < TAUX_MIN || taux > TAUX_MAX) throw new Error('La fréquence du son reçu est invraisemblable.');
  const octets = corps.byteLength - 4;
  if (octets % 2 !== 0) throw new Error('Le son reçu est coupé en deux.');
  const echantillons = new Float32Array(octets / 2);
  for (let i = 0; i < echantillons.length; i++) echantillons[i] = vue.getInt16(4 + 2 * i, true) / 32768;
  return { taux, echantillons };
}

/** La durée d'un son, en secondes. */
export function duree(son: SonDecode): number {
  return son.echantillons.length / son.taux;
}
