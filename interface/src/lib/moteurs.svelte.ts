// L'état des moteurs, partagé par la barre du haut, l'onglet « Moteurs » et le panneau droit.
import { messageErreur } from 'aria-interface';
import {
  basculerMoteur,
  etatMoteurs,
  installerMoteur,
  nettoyerMoteur,
  reglerMajMoteurs,
  verifierMoteurs,
  type EtatMoteurs,
} from '../api';
import { aMettreAJour } from './resume';

export const moteurs = $state({
  etat: null as EtatMoteurs | null,
  verification: false,
  /** Le moteur en cours d'installation. */
  installation: null as string | null,
  /** Le dernier bilan ou la dernière erreur, montré sur l'onglet « Moteurs ». */
  message: '',
  erreur: false,
});

function dire(message: string, erreur = false) {
  moteurs.message = message;
  moteurs.erreur = erreur;
}

export async function verifier(): Promise<void> {
  if (moteurs.verification) return;
  moteurs.verification = true;
  try {
    moteurs.etat = await verifierMoteurs();
    dire(moteurs.etat.erreurs.join(' · '), moteurs.etat.erreurs.length > 0);
  } catch (e) {
    dire(messageErreur(e), true);
  } finally {
    moteurs.verification = false;
  }
}

export async function installer(id: string): Promise<void> {
  if (moteurs.installation !== null) return;
  moteurs.installation = id;
  try {
    const bilan = await installerMoteur(id);
    dire(bilan);
  } catch (e) {
    dire(messageErreur(e), true);
  } finally {
    moteurs.installation = null;
    try {
      moteurs.etat = await etatMoteurs();
    } catch (e) {
      dire(messageErreur(e), true);
    }
  }
}

let lance = false;

/** À chaque lancement : lire le PC, demander la dernière version, mettre à jour ce qui est déjà installé. */
export async function auLancement(): Promise<void> {
  if (lance) return;
  lance = true;
  try {
    moteurs.etat = await etatMoteurs();
  } catch (e) {
    dire(messageErreur(e), true);
    return;
  }
  await verifier();
  for (const id of moteurs.etat ? aMettreAJour(moteurs.etat) : []) await installer(id);
}

export async function basculer(id: string, revenir: boolean): Promise<void> {
  try {
    moteurs.etat = await basculerMoteur(id, revenir);
    dire(revenir ? 'La version précédente est en service.' : 'La dernière version est remise.');
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export async function nettoyer(id: string): Promise<void> {
  try {
    moteurs.etat = await nettoyerMoteur(id);
    dire(moteurs.etat.erreurs.join(' · ') || 'Les anciennes versions sont retirées.', moteurs.etat.erreurs.length > 0);
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export async function reglerMaj(valeur: boolean): Promise<void> {
  try {
    moteurs.etat = await reglerMajMoteurs(valeur);
  } catch (e) {
    dire(messageErreur(e), true);
  }
}
