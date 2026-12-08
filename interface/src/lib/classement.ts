// Le classement montré dans la liste : épinglées, une partie par section, les conversations sans section, puis les
// archives. La recherche ignore la casse et les accents.
import type { Changement, Conversation } from '../api';

export interface Groupe {
  /** Clé stable, pour retenir les parties repliées : un nom de section ne peut pas prendre celle d'une autre partie. */
  cle: string;
  titre: string;
  conversations: Conversation[];
}

export function sansAccents(texte: string): string {
  return texte.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
}

/** Les sections créées et celles en usage, par ordre alphabétique. */
export function sections(conversations: readonly Conversation[], creees: readonly string[] = []): string[] {
  const noms = new Set<string>(creees);
  for (const c of conversations) if (c.section !== null) noms.add(c.section);
  return [...noms].sort((a, b) => a.localeCompare(b, 'fr'));
}

/**
 * Les parties de la liste ; dans chacune, la plus récente d'abord. Une section reste montrée même vide ; pendant un
 * glisser, toutes les destinations le sont.
 */
export function grouper(
  conversations: readonly Conversation[],
  recherche: string,
  creees: readonly string[] = [],
  glisse = false,
): Groupe[] {
  const cherche = sansAccents(recherche.trim());
  const vues = conversations
    .filter((c) => sansAccents(c.titre).includes(cherche))
    .sort((a, b) => b.creee - a.creee || b.id - a.id);
  const courantes = vues.filter((c) => !c.archivee);
  const rangees = courantes.filter((c) => !c.epinglee);
  const groupes: Groupe[] = [
    { cle: 'epinglees', titre: 'Épinglées', conversations: courantes.filter((c) => c.epinglee) },
    ...sections(conversations, creees).map((nom) => ({
      cle: `section:${nom}`,
      titre: nom,
      conversations: rangees.filter((c) => c.section === nom),
    })),
    { cle: 'sans', titre: 'Sans section', conversations: rangees.filter((c) => c.section === null) },
    { cle: 'archivees', titre: 'Archivées', conversations: vues.filter((c) => c.archivee) },
  ];
  const montre = (g: Groupe) => g.conversations.length > 0 || (cherche === '' && g.cle.startsWith('section:'));
  // Pendant un glisser, les destinations vides s'ajoutent à la fin : rien ne bouge sous la souris.
  return [...groupes.filter(montre), ...(glisse ? groupes.filter((g) => !montre(g)) : [])];
}

/** La conversation à montrer : celle qui est choisie si elle existe encore, sinon la plus récente hors archives. */
export function aMontrer(conversations: readonly Conversation[], choisie: number | null): Conversation | null {
  const trouvee = conversations.find((c) => c.id === choisie);
  if (trouvee) return trouvee;
  return grouper(conversations, '').find((g) => g.cle !== 'archivees')?.conversations[0] ?? null;
}

/** Les gestes qui amènent une conversation dans la partie `cle` où on l'a lâchée. */
export function deposer(conversation: Conversation, cle: string): Changement[] {
  const gestes: Changement[] = [];
  if (cle === 'archivees') {
    return conversation.archivee ? [] : [{ action: 'archiver', valeur: true }];
  }
  if (conversation.archivee) gestes.push({ action: 'archiver', valeur: false });
  if (cle === 'epinglees') {
    if (!conversation.epinglee) gestes.push({ action: 'epingler', valeur: true });
    return gestes;
  }
  if (conversation.epinglee) gestes.push({ action: 'epingler', valeur: false });
  const section = cle === 'sans' ? null : cle.startsWith('section:') ? cle.slice('section:'.length) : undefined;
  if (section !== undefined && section !== conversation.section) gestes.push({ action: 'ranger', section });
  return gestes;
}
