// Ce que l'écran dit d'une version avant de la télécharger.

/** Ce que prennent le contexte et les tampons en plus des poids. */
const MARGE = 1.5 * 1024 ** 3;

/** `carte` : la mémoire de la carte graphique en octets, null si elle n'est pas connue. */
export function tient(taille: number, carte: number | null): '' | 'tient sur ta carte' | 'débordera en mémoire vive' {
  if (carte === null) return '';
  return taille + MARGE <= carte ? 'tient sur ta carte' : 'débordera en mémoire vive';
}
