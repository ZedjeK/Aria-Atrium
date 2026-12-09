// Le menu « / » de la saisie.
import type { Competence } from '../api';

/** Les compétences à proposer tant que la saisie n'est encore qu'un « / » suivi d'un début de nom. */
export function propositions(saisie: string, liste: readonly Competence[]): Competence[] {
  const debut = /^\/([a-z0-9-]*)$/.exec(saisie)?.[1];
  if (debut === undefined) return [];
  return liste.filter((c) => c.active && c.nom.startsWith(debut) && c.nom !== debut);
}
