// Le classement montré dans la liste : épinglées, une partie par section, les conversations sans section, puis les
// archives. La recherche ignore la casse et les accents.
import type { Conversation } from '../api';

export interface Groupe {
  /** Clé stable, pour retenir les parties repliées : un nom de section ne peut pas prendre celle d'une autre partie. */
  cle: string;
  titre: string;
  conversations: Conversation[];
}

export function sansAccents(texte: string): string {
  return texte.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
}

/** Les noms de section en usage, par ordre alphabétique. Une section sans conversation n'existe plus. */
export function sections(conversations: readonly Conversation[]): string[] {
  const noms = new Set<string>();
  for (const c of conversations) if (c.section !== null) noms.add(c.section);
  return [...noms].sort((a, b) => a.localeCompare(b, 'fr'));
}

/** Les parties de la liste, sans les vides ; dans chacune, la plus récente d'abord. */
export function grouper(conversations: readonly Conversation[], recherche: string): Groupe[] {
  const cherche = sansAccents(recherche.trim());
  const vues = conversations
    .filter((c) => sansAccents(c.titre).includes(cherche))
    .sort((a, b) => b.creee - a.creee || b.id - a.id);
  const courantes = vues.filter((c) => !c.archivee);
  const rangees = courantes.filter((c) => !c.epinglee);
  const groupes: Groupe[] = [
    { cle: 'epinglees', titre: 'Épinglées', conversations: courantes.filter((c) => c.epinglee) },
    ...sections(conversations).map((nom) => ({
      cle: `section:${nom}`,
      titre: nom,
      conversations: rangees.filter((c) => c.section === nom),
    })),
    { cle: 'sans', titre: 'Sans section', conversations: rangees.filter((c) => c.section === null) },
    { cle: 'archivees', titre: 'Archivées', conversations: vues.filter((c) => c.archivee) },
  ];
  return groupes.filter((g) => g.conversations.length > 0);
}

/** La conversation à montrer : celle qui est choisie si elle existe encore, sinon la plus récente hors archives. */
export function aMontrer(conversations: readonly Conversation[], choisie: number | null): Conversation | null {
  const trouvee = conversations.find((c) => c.id === choisie);
  if (trouvee) return trouvee;
  return grouper(conversations, '').find((g) => g.cle !== 'archivees')?.conversations[0] ?? null;
}
