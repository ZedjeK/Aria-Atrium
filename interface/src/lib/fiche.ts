// Le rangement des réglages d'un modèle : par groupe, les essentiels d'abord, le reste replié.
import type { Reglage } from '../api';

export interface Groupe {
  titre: string;
  essentiels: Reglage[];
  avances: Reglage[];
  /** Combien sont réglés parmi les avancés : le repli s'ouvre alors de lui-même. */
  avancesRegles: number;
}

const sansAccents = (texte: string): string => texte.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** Une recherche montre tout ce qui répond, sans rien replier. */
export function grouper(reglages: Reglage[], valeurs: Record<string, string>, recherche = ''): Groupe[] {
  const cherche = sansAccents(recherche.trim());
  const groupes: Groupe[] = [];
  for (const reglage of reglages) {
    if (cherche && !sansAccents(`${reglage.titre} ${reglage.cle} ${reglage.aide}`).includes(cherche)) continue;
    let groupe = groupes.find((g) => g.titre === reglage.groupe);
    if (!groupe) {
      groupe = { titre: reglage.groupe, essentiels: [], avances: [], avancesRegles: 0 };
      groupes.push(groupe);
    }
    if (cherche || reglage.essentiel) groupe.essentiels.push(reglage);
    else {
      groupe.avances.push(reglage);
      if (valeurs[reglage.cle]) groupe.avancesRegles += 1;
    }
  }
  return groupes;
}

/** Ce que dit un champ laissé vide : il ne doit pas ressembler à une valeur choisie. */
export function siVide(reglage: Reglage): string {
  const valeur = reglage.origine?.replace('.', ',') ?? reglage.vide;
  return `Par défaut : ${valeur.charAt(0).toLowerCase()}${valeur.slice(1)}`;
}

/** Les réglages remplis, sans les champs vides. */
export const remplis = (valeurs: Record<string, string>): Record<string, string> =>
  Object.fromEntries(Object.entries(valeurs).filter(([, v]) => v.trim() !== ''));

/** Un changement qui ne prend effet qu'en rechargeant le modèle. */
export function demandeRechargement(avant: Record<string, string>, apres: Record<string, string>): boolean {
  const cles = new Set([...Object.keys(avant), ...Object.keys(apres)]);
  return [...cles].some((cle) => cle.startsWith('--') && (avant[cle] ?? '') !== (apres[cle] ?? ''));
}
