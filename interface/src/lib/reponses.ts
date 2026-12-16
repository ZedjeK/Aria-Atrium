// Les réponses en cours, une par conversation : ce que chacune a déjà reçu. Plusieurs conversations répondent en même
// temps ; la page ne montre que celle de la conversation affichée.
import type { Envoi, Morceau } from '../api';
import { suivreAgent, type AgentEnCours } from './agent';
import { ajouterSortie } from './duree';

export interface Reponse {
  /** La conversation. */
  id: number;
  envoi: Envoi;
  demande: string;
  /** La demande qu'elle reprend, s'il y en a une. */
  index: number | undefined;
  texte: string;
  reflexion: string;
  relu: boolean;
  /** Les agents au travail. */
  agents: AgentEnCours[];
  /** Ce que la commande en cours écrit. */
  sortie: string;
  /** Toutes les places du moteur sont prises : elle attend son tour. */
  attente: boolean;
}

export function nouvelleReponse(id: number, envoi: Envoi, demande: string, index: number | undefined): Reponse {
  return { id, envoi, demande, index, texte: '', reflexion: '', relu: false, agents: [], sortie: '', attente: false };
}

/**
 * Range dans la réponse un morceau qui ne concerne qu'elle. Rend faux pour ceux que la page doit traiter elle-même
 * (contexte, accord, artefact, étape).
 */
export function recevoir(reponse: Reponse, morceau: Morceau): boolean {
  reponse.attente = morceau.genre === 'attente';
  // L'assistant reprend la parole : les agents qui ont fini sont rangés dans le fil.
  if ((morceau.genre === 'texte' || morceau.genre === 'reflexion') && reponse.agents.every((a) => a.fini)) {
    reponse.agents = [];
  }
  switch (morceau.genre) {
    case 'attente':
      return true;
    case 'texte':
      reponse.texte += morceau.texte;
      return true;
    case 'reflexion':
      reponse.reflexion += morceau.texte;
      return true;
    case 'agent':
      suivreAgent(reponse.agents, morceau.agent, morceau.outil, morceau.sujet);
      return true;
    case 'sortie':
      reponse.sortie = ajouterSortie(reponse.sortie, morceau.texte);
      return true;
    default:
      return false;
  }
}

/** Les conversations où une réponse arrive, pour les repérer dans la liste. */
export function conversationsQuiRepondent(reponses: Readonly<Record<number, Reponse>>): number[] {
  return Object.keys(reponses).map(Number);
}

/** Ce que le fil dit sous une réponse qui n'a encore rien montré. */
export function mention(reponse: Reponse, accordIci: boolean): string {
  if (accordIci) return 'En attente de ta réponse ci-dessous.';
  if (reponse.attente) return 'En attente d’une place sur le moteur : d’autres conversations répondent.';
  return 'Le modèle travaille…';
}
