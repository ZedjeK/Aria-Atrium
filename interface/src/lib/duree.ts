// Une durée en mots courts, et la fin d'un long texte.

/** « 40 s », « 3 min », « 2 h 05 ». */
export function depuis(debut: number, maintenant: number): string {
  const secondes = Math.max(0, Math.round((maintenant - debut) / 1000));
  if (secondes < 60) return `${secondes} s`;
  const minutes = Math.floor(secondes / 60);
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, '0')}`;
}

/** Ajoute à ce qu'une commande a écrit, en ne gardant que la fin. */
export const ajouterSortie = (deja: string, neuf: string, garde = 4000): string => (deja + neuf).slice(-garde);
