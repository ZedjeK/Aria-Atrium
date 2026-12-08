// Les cartes d'agent, partagées par leur page, la saisie et le panneau droit.
import { listerCartes, type Autonomie, type Carte, type Famille } from '../api';

export const cartes = $state({ liste: [] as Carte[] });

export async function chargerCartes(): Promise<void> {
  cartes.liste = await listerCartes();
}

/** La carte d'une conversation ; sans choix, ou si elle n'existe plus, celle d'office. */
export const carteDe = (nom: string | null | undefined): Carte | null =>
  cartes.liste.find((c) => c.nom === nom) ?? cartes.liste[0] ?? null;

export const AUTONOMIES: Record<Autonomie, string> = {
  lecture: 'Lecture seule',
  demander: 'Demande avant d’agir',
  ecriture: 'Écritures libres',
};

export const FAMILLES: Record<Famille, string> = {
  fichiers: 'Fichiers du dossier de travail',
  powershell: 'Commandes PowerShell',
  linux: 'Linux isolé',
  web: 'Recherche web',
  artefacts: 'Artefacts',
  competences: 'Compétences',
  memoire: 'MEMOIRE.md du projet',
  github: 'GitHub (dépôt du dossier)',
};
