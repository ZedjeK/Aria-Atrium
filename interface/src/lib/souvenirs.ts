// Ce que l'écran dit des souvenirs (appli\src\souvenirs.rs).
import type { CategorieSouvenir, Souvenir, TraceSouvenir } from '../api';

export const CATEGORIES: readonly { id: CategorieSouvenir; titre: string }[] = [
  { id: 'toi', titre: 'Toi' },
  { id: 'preferences', titre: 'Préférences' },
  { id: 'projets', titre: 'Projets' },
  { id: 'decisions', titre: 'Décisions' },
  { id: 'relation', titre: 'Relation' },
];

/** « Sujet : fait », ou le fait seul quand il n'a pas de sujet. */
export const libelle = (souvenir: Pick<Souvenir, 'sujet' | 'texte'>): string =>
  souvenir.sujet ? `${souvenir.sujet} : ${souvenir.texte}` : souvenir.texte;

/** La ligne du fil pour un changement de souvenir ; `null` si la trace ne dit rien. */
export function phraseSouvenir(trace: TraceSouvenir): string | null {
  const { avant, apres } = trace;
  const phrase = apres
    ? `${avant ? 'Souvenir mis à jour' : 'Retenu'} : ${libelle(apres)}`
    : avant
      ? `Oublié : ${libelle(avant)}`
      : null;
  return phrase !== null && trace.annule ? `${phrase} (annulé)` : phrase;
}
