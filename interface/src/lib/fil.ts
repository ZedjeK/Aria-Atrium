// Ce que le fil montre pendant qu'une réponse arrive : ce qui va être remplacé s'efface déjà.
import type { Envoi, Message } from '../api';

export function derniereDemande(messages: readonly Message[]): { index: number; contenu: string } | null {
  for (let index = messages.length - 1; index >= 0; index--) {
    const message = messages[index];
    if (message?.role === 'user') return { index, contenu: message.contenu };
  }
  return null;
}

/** La question à laquelle répond le message numéro `index`, par son rang. */
export function demandeAvant(messages: readonly Message[], index: number): number | undefined {
  for (let i = index - 1; i >= 0; i--) if (messages[i]?.role === 'user') return i;
  return undefined;
}

/** Ce message de l'assistant clôt-il sa réponse ? Seul celui-là propose d'en demander une autre. */
export function finDeTour(messages: readonly Message[], index: number): boolean {
  const suivant = messages[index + 1];
  return messages[index]?.role === 'assistant' && (suivant === undefined || suivant.role === 'user');
}

/**
 * Le début du fil à montrer, et s'il faut ajouter la demande en cours à sa suite. `relu` : le fil vient d'être relu du
 * disque pendant la réponse, il dit tout lui-même.
 */
export function pendant(
  messages: readonly Message[],
  envoi: Envoi,
  demande: string,
  relu = false,
  index?: number,
): { montres: Message[]; ajouterDemande: boolean } {
  let montres = [...messages];
  if (relu) return { montres, ajouterDemande: false };
  // La demande visée : celle qu'on désigne, sinon la dernière.
  const cible = index ?? derniereDemande(messages)?.index;
  if (cible !== undefined && envoi === 'regenerer') montres = messages.slice(0, cible + 1);
  // Relu du disque après la correction, le fil porte déjà la nouvelle demande : il ne se rogne plus.
  else if (cible !== undefined && envoi === 'corriger' && messages[cible]?.contenu !== demande) {
    montres = messages.slice(0, cible);
  }
  return { montres, ajouterDemande: montres.at(-1)?.contenu !== demande };
}
