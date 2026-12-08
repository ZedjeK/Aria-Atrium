// Le modèle chargé, partagé par la barre du haut, l'onglet « Modèles », la conversation et le panneau droit.
import { messageErreur } from 'aria-interface';
import { chargerModele, dechargerModele, etatModele, listerModeles, type Modele, type ModeleCharge } from '../api';

export const modele = $state({
  charge: null as ModeleCharge | null,
  /** Le chemin du modèle en train d'être chargé. */
  enCours: null as string | null,
  /** Le contexte demandé au chargement ; 0 : celui retenu pour le modèle. */
  contexte: 0,
  /** Les modèles connus, pour le choix sous la saisie. */
  liste: [] as Modele[],
  /** Le modèle proposé d'office, s'il y en a un. */
  defaut: null as Modele | null,
  erreur: '',
});

export async function relire(): Promise<void> {
  try {
    modele.charge = await etatModele();
  } catch (e) {
    modele.erreur = messageErreur(e);
  }
}

export function retenirListe(modeles: Modele[]): void {
  modele.liste = modeles;
  modele.defaut = modeles.find((m) => m.defaut) ?? null;
}

export async function lireListe(): Promise<void> {
  try {
    retenirListe((await listerModeles()).modeles);
  } catch (e) {
    modele.erreur = messageErreur(e);
  }
}

export async function charger(chemin: string): Promise<void> {
  if (modele.enCours !== null) return;
  modele.enCours = chemin;
  modele.charge = null;
  modele.erreur = '';
  try {
    modele.charge = await chargerModele(chemin, modele.contexte);
  } catch (e) {
    modele.erreur = messageErreur(e);
    await relire();
  } finally {
    modele.enCours = null;
  }
}

export async function decharger(): Promise<void> {
  try {
    await dechargerModele();
    modele.charge = null;
    modele.erreur = '';
  } catch (e) {
    modele.erreur = messageErreur(e);
  }
}
