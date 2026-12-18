// La voix premium (Ming 3.0) côté page : lire le son qui revient de l'appli et découper le texte pour elle.
//
// Le son arrive en un seul bloc par phrase : 4 octets de fréquence (petit-boutiste), puis des échantillons 16 bits
// petit-boutistes, un canal. Rien ici ne touche au réseau ni au disque.
import { fragmenter, LONGUEUR_MAX } from './lecture';

/** Les fréquences que l'appli accepte du travailleur (Ming rend du 44,1 kHz). */
export const TAUX_MIN = 8_000;
export const TAUX_MAX = 48_000;

/** Le premier morceau est court : la voix calcule environ une seconde par seconde de parole, et la lecture doit démarrer tôt. */
export const PREMIER_MORCEAU_MAX = 90;

/** Un son prêt à être joué : des échantillons de -1 à 1 à `taux` Hz. */
export interface SonDecode {
  taux: number;
  echantillons: Float32Array;
}

/** Les morceaux du texte pour la voix premium : un premier morceau court, puis des phrases entières. */
export function morceauxPourMing(texte: string): string[] {
  return fragmenter(texte, LONGUEUR_MAX, PREMIER_MORCEAU_MAX);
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
