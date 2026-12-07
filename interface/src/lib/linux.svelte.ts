// L'état du Linux isolé, partagé par sa page et le panneau droit.
import { messageErreur } from 'aria-interface';
import {
  etatLinux,
  installerLinux,
  installerRecherche,
  majLinux,
  reglerMajLinux,
  reglerRecherche,
  retirerLinux,
  type EtatLinux,
} from '../api';

export const linux = $state({
  etat: null as EtatLinux | null,
  /** L'opération en cours sur la distribution. */
  occupe: null as 'installation' | 'mise à jour' | 'retrait' | 'recherche' | null,
  /** Le dernier bilan ou la dernière erreur. */
  message: '',
  erreur: false,
});

function dire(message: string, erreur = false) {
  linux.message = message;
  linux.erreur = erreur;
}

async function operer(quoi: NonNullable<typeof linux.occupe>, geste: () => Promise<string>): Promise<void> {
  if (linux.occupe !== null) return;
  linux.occupe = quoi;
  dire('');
  try {
    dire(await geste());
  } catch (e) {
    dire(messageErreur(e), true);
  } finally {
    linux.occupe = null;
  }
}

export const installer = (): Promise<void> =>
  operer('installation', async () => {
    linux.etat = await installerLinux();
    return 'Le Linux isolé est prêt.';
  });

export const installerWeb = (): Promise<void> =>
  operer('recherche', async () => {
    linux.etat = await installerRecherche();
    return 'La recherche web est prête.';
  });

export const mettreAJour = (): Promise<void> => operer('mise à jour', majLinux);

export const retirer = (): Promise<void> =>
  operer('retrait', async () => {
    linux.etat = await retirerLinux();
    return 'Le Linux isolé est retiré.';
  });

export async function reglerMaj(valeur: boolean): Promise<void> {
  try {
    linux.etat = await reglerMajLinux(valeur);
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

export async function proposer(valeur: boolean): Promise<void> {
  try {
    linux.etat = await reglerRecherche(valeur);
  } catch (e) {
    dire(messageErreur(e), true);
  }
}

let lance = false;

/** À chaque lancement : lire le PC, puis mettre à jour la distribution si elle est là et que c'est demandé. */
export async function auLancement(): Promise<void> {
  if (lance) return;
  lance = true;
  try {
    linux.etat = await etatLinux();
  } catch (e) {
    dire(messageErreur(e), true);
    return;
  }
  if (linux.etat.installee && linux.etat.majAuLancement) await mettreAJour();
  // Une version de Pilote qui valide un autre SearXNG le remplace.
  if (linux.etat.recherche === 'ancienne') await installerWeb();
}
