// Le modèle chargé, partagé par la barre du haut, l'onglet « Modèles », la conversation et le panneau droit.
import { messageErreur } from 'aria-interface';
import { chargerModele, dechargerModele, etatModele, listerModeles, type Modele, type ModeleCharge } from '../api';

export const modele = $state({
  charge: null as ModeleCharge | null,
  /** Le chemin du modèle en train d'être chargé. */
  enCours: null as string | null,
  /** Les modèles connus, pour le choix sous la saisie. */
  liste: [] as Modele[],
  /** Le modèle proposé d'office, s'il y en a un. */
  defaut: null as Modele | null,
  /** Pourquoi le chargement ou le déchargement a échoué. */
  erreur: '',
  /** Pourquoi la liste n'a pas pu se lire ; à part, car une liste relue l'efface sans toucher à l'échec d'un chargement. */
  erreurListe: '',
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
  modele.erreurListe = '';
}

export async function lireListe(): Promise<void> {
  try {
    retenirListe((await listerModeles()).modeles);
  } catch (e) {
    modele.erreurListe = messageErreur(e);
  }
}

export async function charger(chemin: string): Promise<void> {
  if (modele.enCours !== null) return;
  modele.enCours = chemin;
  modele.charge = null;
  modele.erreur = '';
  try {
    modele.charge = await chargerModele(chemin);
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
