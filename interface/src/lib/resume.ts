// Ce que l'appli dit des moteurs en quelques mots, et ce qu'elle installe seule au lancement.
import type { EtatMoteur, EtatMoteurs, Situation } from '../api';

export const LIBELLES: Record<Situation, string> = {
  absent: 'à installer',
  aJour: 'à jour',
  miseAJour: 'mise à jour disponible',
  ecartee: 'dernière version écartée',
  versionMajeure: 'version majeure non validée',
  inconnue: 'pas de nouvelles',
};

export type TonResume = 'repos' | 'actif' | 'attention' | 'information';

/** La pastille « Moteurs » : ce qui demande le plus d'attention l'emporte. */
export function resume(etat: EtatMoteurs | null, installation: boolean): { detail: string; ton: TonResume } {
  if (installation) return { detail: 'installation', ton: 'actif' };
  if (!etat) return { detail: 'lecture', ton: 'repos' };
  const a = (situation: Situation) => etat.moteurs.some((m) => m.situation === situation);
  if (a('versionMajeure')) return { detail: 'version majeure', ton: 'attention' };
  if (a('absent')) return { detail: 'à installer', ton: 'attention' };
  if (a('miseAJour')) return { detail: 'mise à jour', ton: 'information' };
  return { detail: a('inconnue') ? 'installés' : 'à jour', ton: 'actif' };
}

/**
 * Au lancement, seuls les moteurs déjà installés se mettent à jour d'eux-mêmes, et seulement si le réglage est coché :
 * la première installation attend un clic.
 */
export function aMettreAJour(etat: EtatMoteurs): string[] {
  if (!etat.majAuLancement) return [];
  return etat.moteurs.filter((m) => m.situation === 'miseAJour').map((m) => m.id);
}

/** Le moteur sur lequel agit le bouton orange de la page : le premier à installer ou à mettre à jour. */
export function aFaire(moteurs: readonly EtatMoteur[]): string | null {
  return moteurs.find((m) => (m.situation === 'absent' && m.taille !== null) || m.situation === 'miseAJour')?.id ?? null;
}
