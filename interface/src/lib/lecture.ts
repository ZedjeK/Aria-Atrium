// La lecture à voix haute : ce que la voix de Windows reçoit, comment on le découpe, et comment on choisit la voix.
//
// Le texte d'une réponse est du Markdown : on ne lit ni ses marques, ni le code, ni les adresses. Rien ici ne touche au
// réseau ni au disque ; le son est produit par la voix de Windows du poste, jamais par une voix en ligne.
import { decouper, type Bloc, type Passage } from './markdown';

/** Une phrase plus longue que cela se coupe : une voix qui la reçoit d'un bloc démarre plus tard et s'arrête mal. */
export const LONGUEUR_MAX = 220;

/** La vitesse de lecture : 1 est la vitesse normale de la voix. */
export const VITESSE_MIN = 0.5;
export const VITESSE_MAX = 2;

const IMAGE = /!\[[^\]\n]*\]\((?:[^()\s]|\([^()\s]*\))+(?:\s+"[^"]*")?\)/g;
const LIEN = /\[([^\]\n]*)\]\((?:[^()\s]|\([^()\s]*\))+(?:\s+"[^"]*")?\)/g;
const ADRESSE = /\bhttps?:\/\/[^\s)>\]]+/gi;
const PICTOS = /[\p{Extended_Pictographic}\u200D\uFE0F]/gu;

/** Un texte sans lien ni image ni émoji, sur une seule ligne. */
function nettoyer(texte: string): string {
  return texte
    .replace(IMAGE, '')
    .replace(LIEN, '$1')
    .replace(ADRESSE, 'lien')
    .replace(PICTOS, '')
    .replace(/\s+/g, ' ')
    .trim();
}

/** Une phrase se ferme : sans ponctuation finale, la voix enchaîne sans pause. */
function phrase(texte: string): string {
  const propre = nettoyer(texte);
  if (propre === '') return '';
  return /[.!?…:;]$/.test(propre) ? propre : `${propre}.`;
}

const dire = (passages: Passage[]): string => passages.map((p) => p.texte).join('');

function lire(blocs: Bloc[]): string[] {
  const lignes: string[] = [];
  for (const bloc of blocs) {
    switch (bloc.genre) {
      case 'code':
        lignes.push('Bloc de code.');
        break;
      case 'tableau':
        lignes.push('Tableau.');
        break;
      case 'titre':
      case 'paragraphe':
        lignes.push(phrase(dire(bloc.passages)));
        break;
      case 'liste':
        for (const element of bloc.elements) lignes.push(phrase(dire(element)));
        break;
      case 'citation':
        lignes.push(...lire(bloc.blocs));
        break;
    }
  }
  return lignes.filter((ligne) => ligne !== '');
}

/** Le texte d'une réponse tel qu'on le dit : une ligne par phrase ou par bloc, un bloc de code annoncé et non lu. */
export function texteALire(source: string): string {
  return lire(decouper(source)).join('\n');
}

/** Coupe une phrase trop longue à la dernière virgule (ou, à défaut, au dernier espace) avant la limite. */
function couper(phrase: string, max: number): string[] {
  const morceaux: string[] = [];
  let reste = phrase.trim();
  while (reste.length > max) {
    const fenetre = reste.slice(0, max);
    const virgule = Math.max(fenetre.lastIndexOf(', '), fenetre.lastIndexOf('; '), fenetre.lastIndexOf(': '));
    let fin: number;
    if (virgule >= max / 2) fin = virgule + 1;
    else {
      const espace = fenetre.lastIndexOf(' ');
      fin = espace > 0 ? espace : max;
    }
    morceaux.push(reste.slice(0, fin).trim());
    reste = reste.slice(fin).trim();
  }
  if (reste !== '') morceaux.push(reste);
  return morceaux;
}

/**
 * Les morceaux envoyés à la voix un à un : la lecture démarre sur le premier, et un arrêt se fait entre deux. `premier`
 * est la longueur maximale du tout premier morceau : une voix qui calcule (la voix premium) démarre plus tôt sur un
 * morceau court.
 */
export function fragmenter(texte: string, max: number = LONGUEUR_MAX, premier: number = max): string[] {
  const morceaux: string[] = [];
  for (const ligne of texte.split('\n')) {
    // Une fin de phrase est une ponctuation suivie d'un blanc : « 3.5 » et « 9h30 » restent entiers.
    for (const morceau of ligne.match(/.+?(?:[.!?…]+["»)\]]*(?=\s|$)|$)/gs) ?? []) {
      morceaux.push(...couper(morceau, max));
    }
  }
  const debut = morceaux[0];
  if (debut !== undefined && debut.length > premier) morceaux.splice(0, 1, ...couper(debut, premier));
  return morceaux;
}

/** Ce que la synthèse vocale du navigateur dit d'une voix : on n'en lit que ces trois champs. */
export interface VoixSysteme {
  name: string;
  lang: string;
  localService: boolean;
}

/** Les voix françaises installées sur le poste. Une voix en ligne enverrait le texte ailleurs : elle est exclue. */
export function voixLocalesFrancaises<T extends VoixSysteme>(voix: readonly T[]): T[] {
  return voix.filter((v) => v.localService && v.lang.toLowerCase().replace('_', '-').startsWith('fr'));
}

/** La voix demandée par son nom, sinon la première voix de France, sinon la première voix française du poste. */
export function choisirVoix<T extends VoixSysteme>(voix: readonly T[], nom: string): T | undefined {
  const locales = voixLocalesFrancaises(voix);
  return (
    locales.find((v) => nom !== '' && v.name === nom) ??
    locales.find((v) => v.lang.toLowerCase().replace('_', '-') === 'fr-fr') ??
    locales[0]
  );
}

/** Une vitesse permise : hors des bornes elle y est ramenée, et ce qui n'est pas un nombre rend la vitesse normale. */
export function bornerVitesse(vitesse: number): number {
  if (!Number.isFinite(vitesse)) return 1;
  return Math.min(VITESSE_MAX, Math.max(VITESSE_MIN, vitesse));
}
