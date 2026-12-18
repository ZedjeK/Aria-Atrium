// L'état de la voix premium (Ming 3.0), partagé par la page « Voix » des Réglages et la lecture des réponses.
//
// Rien ne se télécharge avant le clic sur « Installer » : l'installation passe par les tâches de l'appli, avec sa
// progression et son annulation. La voix se charge sur la carte graphique à la première lecture, et se décharge après
// le délai réglé sans lecture.
import { messageErreur } from 'aria-interface';
import {
  etatVoixPremium,
  installerVoixPremium,
  libererVoixPremium,
  retirerVoixPremium,
  type EtatVoixPremium,
} from '../api';

export const premium = $state({
  etat: null as EtatVoixPremium | null,
  /** Le téléchargement est en cours. */
  installation: false,
  /** Le dernier bilan ou la dernière erreur, montré sur la page « Voix ». */
  message: '',
  erreur: false,
});

function dire(message: string, erreur = false) {
  premium.message = message;
  premium.erreur = erreur;
}

/** La voix premium est installée : on peut lire avec elle. */
export function premiumInstallee(): boolean {
  return premium.etat?.installation.installee === true;
}

export async function lirePremium(): Promise<void> {
  try {
    premium.etat = await etatVoixPremium();
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export async function installerPremium(): Promise<void> {
  if (premium.installation) return;
  premium.installation = true;
  dire('');
  try {
    dire(await installerVoixPremium());
  } catch (e) {
    dire(messageErreur(e), true);
  } finally {
    premium.installation = false;
    await lirePremium();
  }
}

export async function retirerPremium(): Promise<void> {
  try {
    premium.etat = await retirerVoixPremium();
    dire('La voix premium est retirée : la lecture reprend avec la voix de Windows.');
  } catch (e) {
    dire(messageErreur(e), true);
    await lirePremium();
  }
}

export async function dechargerPremium(): Promise<void> {
  try {
    await libererVoixPremium();
  } catch (e) {
    dire(messageErreur(e), true);
  }
  await lirePremium();
}
