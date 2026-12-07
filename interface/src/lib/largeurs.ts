// La largeur des deux panneaux de la page « Conversations », réglée à la souris ou au clavier et retenue d'un
// lancement à l'autre (dans le cache de l'interface : le perdre ne fait que remettre les largeurs d'origine).

export interface Bornes {
  min: number;
  defaut: number;
  max: number;
}

export const LISTE: Bornes = { min: 180, defaut: 250, max: 560 };
export const VOLET: Bornes = { min: 300, defaut: 360, max: 800 };
/** La conversation garde toujours au moins cette largeur. */
export const CONVERSATION_MIN = 360;
/** La place d'une poignée entre deux colonnes. */
export const POIGNEE = 14;

export function borner(valeur: number, { min, defaut, max }: Bornes): number {
  return Number.isFinite(valeur) ? Math.min(max, Math.max(min, Math.round(valeur))) : defaut;
}

/**
 * Les largeurs à afficher : celles demandées, ramenées dans leurs bornes puis à la place disponible. Le panneau droit
 * cède avant la liste. `volet` vaut `null` quand il est replié ou posé par-dessus ; un `total` nul n'est pas mesuré.
 */
export function ajuster(liste: number, volet: number | null, total: number): { liste: number; volet: number | null } {
  let gauche = borner(liste, LISTE);
  let droite = volet === null ? null : borner(volet, VOLET);
  if (total <= 0) return { liste: gauche, volet: droite };
  const place = total - CONVERSATION_MIN - POIGNEE * (droite === null ? 1 : 2);
  if (droite !== null) droite = Math.max(VOLET.min, Math.min(droite, place - gauche));
  gauche = Math.max(LISTE.min, Math.min(gauche, place - (droite ?? 0)));
  return { liste: gauche, volet: droite };
}

type Stockage = Pick<Storage, 'getItem' | 'setItem'>;

export function relire(cle: string, bornes: Bornes, stockage: Stockage | undefined): number {
  const texte = stockage?.getItem(cle);
  return texte ? borner(Number(texte), bornes) : bornes.defaut;
}

export function retenir(cle: string, valeur: number, stockage: Stockage | undefined): void {
  stockage?.setItem(cle, String(valeur));
}
