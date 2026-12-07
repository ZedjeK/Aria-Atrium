// Ce que le fil montre pendant qu'une réponse arrive : ce qui va être remplacé s'efface déjà.
import type { Envoi, Message } from '../api';

export function sansDerniereReponse(messages: readonly Message[]): Message[] {
  let fin = messages.length;
  while (fin > 0 && messages[fin - 1]?.role === 'assistant') fin--;
  return messages.slice(0, fin);
}

export function derniereDemande(messages: readonly Message[]): { index: number; contenu: string } | null {
  for (let index = messages.length - 1; index >= 0; index--) {
    const message = messages[index];
    if (message?.role === 'user') return { index, contenu: message.contenu };
  }
  return null;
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
): { montres: Message[]; ajouterDemande: boolean } {
  let montres = [...messages];
  if (relu) return { montres, ajouterDemande: false };
  const derniere = derniereDemande(messages);
  if (envoi === 'regenerer') montres = sansDerniereReponse(messages);
  // Relu du disque après la correction, le fil porte déjà la nouvelle demande : il ne se rogne plus.
  else if (envoi === 'corriger' && derniere && derniere.contenu !== demande) montres = messages.slice(0, derniere.index);
  return { montres, ajouterDemande: montres.at(-1)?.contenu !== demande };
}
