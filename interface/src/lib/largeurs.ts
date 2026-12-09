// La largeur du panneau droit de la page « Conversations », réglée à la souris ou au clavier et retenue d'un
// lancement à l'autre (dans le cache de l'interface : le perdre ne fait que remettre la largeur d'origine). La liste
// des conversations est dans le menu latéral du socle, dont la largeur est fixe.

export interface Bornes {
  min: number;
  defaut: number;
  max: number;
}

export const VOLET: Bornes = { min: 300, defaut: 360, max: 800 };
/** La conversation garde toujours au moins cette largeur. */
export const CONVERSATION_MIN = 360;
/** La place de la poignée entre la conversation et le panneau droit. */
export const POIGNEE = 14;

export function borner(valeur: number, { min, defaut, max }: Bornes): number {
  return Number.isFinite(valeur) ? Math.min(max, Math.max(min, Math.round(valeur))) : defaut;
}

/**
 * La largeur du panneau droit à afficher : celle demandée, ramenée dans ses bornes puis à la place que la conversation
 * lui laisse. `volet` vaut `null` quand il est replié ou posé par-dessus ; un `total` nul n'est pas mesuré.
 */
export function ajuster(volet: number | null, total: number): number | null {
  if (volet === null) return null;
  const voulue = borner(volet, VOLET);
  if (total <= 0) return voulue;
  return Math.max(VOLET.min, Math.min(voulue, total - CONVERSATION_MIN - POIGNEE));
}

type Stockage = Pick<Storage, 'getItem' | 'setItem'>;

export function relire(cle: string, bornes: Bornes, stockage: Stockage | undefined): number {
  const texte = stockage?.getItem(cle);
  return texte ? borner(Number(texte), bornes) : bornes.defaut;
}

export function retenir(cle: string, valeur: number, stockage: Stockage | undefined): void {
  stockage?.setItem(cle, String(valeur));
}
