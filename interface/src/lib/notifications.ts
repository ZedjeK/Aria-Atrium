// Les notifications de Windows : être prévenu, fenêtre réduite ou derrière une autre, qu'une réponse est finie ou
// qu'un accord attend. Le module du socle ne montre rien si la case des Paramètres est décochée ou si la fenêtre est
// devant ; ce fichier ne choisit que les mots.

/** Ce qui vaut une notification : un événement que l'utilisateur doit voir, jamais une invitation à revenir. */
export type Evenement = 'fini' | 'accord' | 'question' | 'erreur';

/**
 * Les mots de chaque événement. Fixes, volontairement : une notification s'affiche sur l'écran verrouillé et dans le
 * centre de notifications, elle ne reprend donc rien de la conversation (ni titre, ni phrase, ni nom de fichier).
 */
const MOTS: Readonly<Record<Evenement, { titre: string; texte: string }>> = {
  fini: { titre: 'Réponse prête', texte: 'Le modèle a fini de répondre.' },
  accord: { titre: 'Accord attendu', texte: "L'agent attend ton accord pour continuer." },
  question: { titre: "Question de l'agent", texte: "L'agent attend ta réponse pour continuer." },
  erreur: { titre: 'Réponse interrompue', texte: "La réponse s'est arrêtée sur une erreur." },
};

export function texteNotification(evenement: Evenement): { titre: string; texte: string } {
  return MOTS[evenement];
}

/** L'événement d'un accord demandé : une question à boutons n'est pas une écriture à autoriser. */
export function evenementDeLAccord(genre: string): Evenement {
  return genre === 'question' ? 'question' : 'accord';
}

/**
 * Prévient l'utilisateur. Si la notification est vraiment montrée (la fenêtre n'est pas devant), la conversation
 * concernée devient la conversation choisie : un clic sur la notification ramène la fenêtre sur elle. Une notification
 * ratée ne change rien à la réponse.
 */
export async function prevenir(
  evenement: Evenement,
  conversation: number,
  montrer: (titre: string, texte: string) => Promise<boolean>,
  ramener: (conversation: number) => void,
): Promise<void> {
  const { titre, texte } = texteNotification(evenement);
  try {
    if (await montrer(titre, texte)) ramener(conversation);
  } catch {
    // Pas de module, pas de réglage lisible ou Windows qui refuse : la ligne d'état suffit.
  }
}
