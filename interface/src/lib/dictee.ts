// Ce que la dictée calcule sans toucher au micro ni au moteur : assembler le son, dire le temps, poser le texte dans la
// saisie. Des fonctions pures, testées (dictee.test.ts).

/** Le taux d'échantillonnage que le modèle attend. */
export const TAUX = 16000;

/** Une dictée dure au plus deux minutes : au-delà, elle s'arrête et se transcrit. */
export const DUREE_MAX_S = 120;

/** Moins que ça, ce n'est pas de la parole : le micro s'est ouvert et refermé. */
export const DUREE_MIN_S = 0.3;

/** Le son capté, d'un seul tenant : les morceaux mis bout à bout. */
export function assembler(morceaux: readonly Float32Array[]): Float32Array {
  const total = morceaux.reduce((somme, m) => somme + m.length, 0);
  const son = new Float32Array(total);
  let place = 0;
  for (const morceau of morceaux) {
    son.set(morceau, place);
    place += morceau.length;
  }
  return son;
}

/** Combien de secondes de son. */
export function secondes(son: Float32Array): number {
  return son.length / TAUX;
}

/**
 * Le son tel que l'appli l'attend : des `f32` petit-boutistes, octet par octet. Windows tourne en petit-boutiste sur
 * x64 ; l'ordre est quand même écrit, pour qu'un autre processeur ne change pas le sens.
 */
export function enOctets(son: Float32Array): Uint8Array<ArrayBuffer> {
  const octets = new Uint8Array(son.length * 4);
  const vue = new DataView(octets.buffer);
  son.forEach((x, i) => vue.setFloat32(i * 4, x, true));
  return octets;
}

/** « 0:07 », « 1:05 » : le temps d'écoute montré pendant la dictée. */
export function duree(totalSecondes: number): string {
  const s = Math.max(0, Math.floor(totalSecondes));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** Ajoute le texte dicté à ce qui est déjà écrit : une espace entre les deux seulement s'il en faut une. */
export function inserer(saisie: string, texte: string): string {
  const dicte = texte.trim();
  if (dicte === '') return saisie;
  if (saisie === '' || /\s$/.test(saisie)) return saisie + dicte;
  return `${saisie} ${dicte}`;
}

/** La réponse à la demande d'autorisation du micro n'est pas venue à temps. */
export class DelaiDepasse extends Error {}

/** Combien de temps on attend que la personne réponde à la demande d'autorisation du micro. */
export const DELAI_AUTORISATION_MS = 30_000;

/**
 * Attend `promesse` au plus `ms` millisecondes ; passé ce délai, on cesse d'attendre. Ce qu'elle rend plus tard n'est
 * plus à nous : l'appelant doit alors refermer ce qui s'ouvrirait (un micro arrivé en retard).
 */
export function avecDelai<T>(promesse: Promise<T>, ms: number): Promise<T> {
  return new Promise<T>((resolu, rejete) => {
    const minuterie = setTimeout(() => rejete(new DelaiDepasse('délai dépassé')), ms);
    promesse.then(
      (valeur) => {
        clearTimeout(minuterie);
        resolu(valeur);
      },
      (erreur: unknown) => {
        clearTimeout(minuterie);
        rejete(erreur);
      },
    );
  });
}

/** Ce que Windows ou le navigateur a dit quand le micro n'a pas pu s'ouvrir, en une phrase qui dit quoi faire. */
export function messageMicro(erreur: unknown): string {
  if (erreur instanceof DelaiDepasse) {
    return "Le micro n'a pas répondu à temps : réponds à la demande d'autorisation, puis réessaie.";
  }
  const nom = erreur instanceof DOMException ? erreur.name : '';
  if (nom === 'NotAllowedError' || nom === 'SecurityError') {
    return "Le micro est refusé. Quand Atrium le demande, clique sur « Autoriser » ; sinon, autorise-le dans les paramètres de Windows : « Confidentialité et sécurité », « Microphone », « Laisser les applications de bureau accéder à votre microphone ».";
  }
  if (nom === 'NotFoundError' || nom === 'OverconstrainedError') {
    return "Aucun micro n'est branché ou activé sur ce PC.";
  }
  if (nom === 'NotReadableError' || nom === 'AbortError') {
    return "Le micro est pris par un autre programme : ferme-le, puis réessaie.";
  }
  return erreur instanceof Error ? erreur.message : String(erreur);
}
