// La jauge du contexte : ce que la conversation occupe de la mémoire de travail du modèle.

/**
 * Au-delà de cette part du contexte, l'agent résume la conversation à la fin de la réponse. Même valeur que
 * `SEUIL_RESUME` (3 sur 4) dans `appli/src/agent/mod.rs`.
 */
export const SEUIL_RESUME_POURCENT = 75;

/** À partir d'ici la jauge prévient : le résumé approche. */
const SEUIL_ATTENTION_POURCENT = 60;

/** Où en est le contexte : `inconnu` tant qu'aucune réponse ne l'a mesuré. */
export type NiveauContexte = 'inconnu' | 'normal' | 'attention' | 'resume';

/** Ce que la jauge montre. */
export interface JaugeContexte {
  /** La part remplie, de 0 à 100, pour la barre. */
  part: number;
  niveau: NiveauContexte;
  /** Le chiffre en toutes lettres, lu aussi par les lecteurs d'écran. */
  texte: string;
  /** Une phrase qui dit ce que ça change pour l'utilisateur. */
  aide: string;
}

const nombre = (n: number): string => n.toLocaleString('fr-FR');

/**
 * Calcule la jauge. `occupe` est le nombre de jetons après la dernière réponse (`null` : pas encore mesuré) ; `total` la
 * taille du contexte du modèle chargé.
 */
export function jaugeContexte(occupe: number | null, total: number): JaugeContexte {
  if (occupe === null || total <= 0) {
    return {
      part: 0,
      niveau: 'inconnu',
      texte: total > 0 ? `pas encore mesuré, sur ${nombre(total)} jetons` : 'pas encore mesuré',
      aide: 'Le chiffre se met à jour après chaque réponse du modèle.',
    };
  }
  const reel = (occupe / total) * 100;
  const part = Math.min(100, Math.max(0, reel));
  const pourcent = reel > 0 && reel < 1 ? '< 1' : String(Math.min(100, Math.round(reel)));
  const texte = `${nombre(occupe)} / ${nombre(total)} jetons, ${pourcent} %`;
  if (reel >= SEUIL_RESUME_POURCENT) {
    return {
      part,
      niveau: 'resume',
      texte,
      aide: `Seuil de ${SEUIL_RESUME_POURCENT} % franchi : la conversation est résumée toute seule pour continuer. Le chiffre baisse à la réponse suivante.`,
    };
  }
  if (reel >= SEUIL_ATTENTION_POURCENT) {
    return {
      part,
      niveau: 'attention',
      texte,
      aide: `Ça se remplit : au-delà de ${SEUIL_RESUME_POURCENT} %, la conversation est résumée toute seule pour continuer.`,
    };
  }
  return {
    part,
    niveau: 'normal',
    texte,
    aide: 'Le contexte est ce que le modèle relit à chaque réponse : la conversation, les fichiers lus, les outils.',
  };
}

/**
 * « Résumer maintenant » se propose quand la conversation a une demande, qu'aucune réponse ni aucun résumé n'est en
 * cours, et que le dernier message n'est pas déjà un résumé.
 */
export function peutResumer(
  messages: readonly { role: string }[],
  reponseEnCours: boolean,
  resumeEnCours: boolean,
): boolean {
  if (reponseEnCours || resumeEnCours) return false;
  if (!messages.some((m) => m.role === 'user')) return false;
  return messages.at(-1)?.role !== 'resume';
}

/**
 * Le dernier relevé de chaque conversation : la jauge ne retombe pas à « pas encore mesuré » quand on change de
 * conversation, et un relevé qui arrive pendant qu'on en regarde une autre va à la sienne. Gardé en mémoire seulement :
 * à la réouverture de l'appli, le chiffre revient avec la première réponse.
 */
export class OccupationsGardees {
  readonly #lues = new Map<number, number>();

  retenir(conversation: number, occupe: number): void {
    this.#lues.set(conversation, occupe);
  }

  lire(conversation: number | null): number | null {
    return conversation === null ? null : (this.#lues.get(conversation) ?? null);
  }

  oublier(conversation: number): void {
    this.#lues.delete(conversation);
  }
}