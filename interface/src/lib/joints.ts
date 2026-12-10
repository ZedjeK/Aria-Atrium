// Les fichiers qui attendent la prochaine demande : cinq au plus, et chaque conversation garde les siens.

export const JOINTS_MAX = 5;

/** Ajoute des chemins sans doublon ; dit combien n'ont pas tenu. */
export function ajouterJoints(
  actuels: readonly string[],
  nouveaux: readonly string[],
): { joints: string[]; ignores: number } {
  const tous = [...new Set([...actuels, ...nouveaux])];
  return { joints: tous.slice(0, JOINTS_MAX), ignores: Math.max(0, tous.length - JOINTS_MAX) };
}

/** Retire ce qui vient de partir ; ce qui a été ajouté entre-temps reste. */
export function sansEnvoyes(joints: readonly string[], envoyes: readonly string[]): string[] {
  return joints.filter((joint) => !envoyes.includes(joint));
}

/** Les pièces en attente des conversations qui ne sont pas affichées. */
export class JointsGardes {
  private readonly attentes = new Map<number, string[]>();

  /** De la conversation `de` à `vers` : range les pièces affichées et rend celles de `vers`. */
  changer(de: number | null, vers: number | null, affichees: readonly string[]): string[] {
    const siennes = vers === null ? [] : (this.attentes.get(vers) ?? []);
    // Sans conversation, la demande en préparation n'est pas encore rangée : ses pièces la suivent.
    if (de === null) return ajouterJoints(affichees, siennes).joints;
    this.attentes.set(de, [...affichees]);
    return siennes;
  }

  /** Retire d'une conversation non affichée ce qui vient de partir. */
  retirer(id: number, envoyes: readonly string[]): void {
    this.attentes.set(id, sansEnvoyes(this.attentes.get(id) ?? [], envoyes));
  }
}
