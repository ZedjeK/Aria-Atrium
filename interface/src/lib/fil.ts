// Ce que le fil montre pendant qu'une réponse arrive : ce qui va être remplacé s'efface déjà.
import type { Appel, Envoi, Message } from '../api';

export function derniereDemande(messages: readonly Message[]): { index: number; contenu: string } | null {
  for (let index = messages.length - 1; index >= 0; index--) {
    const message = messages[index];
    if (message?.role === 'user') return { index, contenu: message.contenu };
  }
  return null;
}

/** Un de ces messages, ou un des agents qu'ils ont appelés, a-t-il écrit un fichier ? */
function aEcrit(appels: readonly Appel[] | undefined): boolean {
  return (appels ?? []).some((a) => a.modification !== undefined || aEcrit(a.sous));
}

/** Depuis la demande numéro `index`, l'agent a-t-il écrit des fichiers qu'un retour en arrière peut défaire ? */
export function ecritDesFichiers(messages: readonly Message[], index: number): boolean {
  return messages.slice(index).some((m) => aEcrit(m.appels));
}

/** Ce que l'écran dit après un retour en arrière qui devait défaire les écritures ; vide si rien à dire. */
export function avisRembobinage(defaites: number, gardes: readonly string[]): string {
  const parties: string[] = [];
  if (defaites > 0) parties.push(`${defaites} écriture${defaites > 1 ? 's' : ''} défaite${defaites > 1 ? 's' : ''}.`);
  if (gardes.length > 0) {
    const liste = gardes.join(', ');
    parties.push(`Laissé${gardes.length > 1 ? 's' : ''} tel${gardes.length > 1 ? 's' : ''} quel${gardes.length > 1 ? 's' : ''}, modifié${gardes.length > 1 ? 's' : ''} depuis : ${liste}.`);
  }
  return parties.join(' ');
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
