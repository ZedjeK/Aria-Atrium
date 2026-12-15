// L'export d'une conversation : le nom que la fenêtre « Enregistrer sous » propose.

/** Les noms que Windows réserve, avec ou sans extension. */
const RESERVES = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

/** La longueur d'un nom proposé : assez pour un titre, loin de la limite des chemins de Windows. */
const LONGUEUR_MAX = 80;

/** Le nom de fichier Markdown d'une conversation, tiré de son titre : rien que Windows refuse, jamais vide. */
export function nomDeFichier(titre: string): string {
  const net = titre
    // eslint-disable-next-line no-control-regex
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, LONGUEUR_MAX)
    .replace(/[. ]+$/, '');
  if (net === '') return 'conversation.md';
  return `${RESERVES.test(net) ? `_${net}` : net}.md`;
}

/** « Exporter » se propose quand la conversation a une demande et qu'aucun export n'est en cours. */
export function peutExporter(messages: readonly { role: string }[], enCours: boolean): boolean {
  return !enCours && messages.some((m) => m.role === 'user');
}
