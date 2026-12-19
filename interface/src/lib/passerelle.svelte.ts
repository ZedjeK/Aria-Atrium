// L'état du serveur local, partagé par la page « Serveur local » des Réglages.
//
// Le jeton ne se charge que sur demande (« Afficher ») et se range dès qu'on le cache : il ne reste pas en mémoire
// de la page plus que nécessaire.
import { messageErreur } from 'aria-interface';
import {
  etatPasserelle,
  lireJetonPasserelle,
  reglerPasserelle,
  renouvelerJetonPasserelle,
  type EtatPasserelle,
} from '../api';

export const passerelle = $state({
  etat: null as EtatPasserelle | null,
  /** Le jeton, une fois demandé ; vide sinon. */
  jeton: '',
  occupe: false,
  message: '',
  erreur: false,
});

function dire(message: string, erreur = false) {
  passerelle.message = message;
  passerelle.erreur = erreur;
}

export async function lirePasserelle(): Promise<void> {
  try {
    passerelle.etat = await etatPasserelle();
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

/** Coche ou décoche le serveur local, et règle son port. */
export async function regler(active: boolean, port: number): Promise<void> {
  if (passerelle.occupe) return;
  passerelle.occupe = true;
  dire('');
  try {
    passerelle.etat = await reglerPasserelle(active, port);
    if (passerelle.etat.erreur) dire(passerelle.etat.erreur, true);
  } catch (e) {
    dire(messageErreur(e), true);
    await lirePasserelle();
  } finally {
    passerelle.occupe = false;
  }
}

export async function montrerJeton(): Promise<void> {
  try {
    passerelle.jeton = await lireJetonPasserelle();
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export function cacherJeton(): void {
  passerelle.jeton = '';
}

export async function renouveler(): Promise<void> {
  try {
    passerelle.jeton = await renouvelerJetonPasserelle();
    dire("Jeton renouvelé : les programmes qui avaient l'ancien sont refusés.");
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

/** Copie un texte dans le presse-papiers ; dit si ça a marché. */
export async function copier(texte: string, quoi: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(texte);
    dire(`${quoi} copié.`);
  } catch {
    dire("Le presse-papiers n'est pas accessible : sélectionne le texte et copie-le à la main.", true);
  }
}
