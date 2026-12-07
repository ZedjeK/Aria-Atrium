// Ce que l'écran des conversations retient d'une page à l'autre, tant que l'appli est ouverte ; la largeur des
// panneaux l'est aussi d'un lancement à l'autre.
import { LISTE, VOLET, relire } from './largeurs';

const stockage = typeof localStorage === 'undefined' ? undefined : localStorage;

export const vue = $state({
  /** La largeur voulue de la liste et du panneau droit, en pixels. */
  liste: relire('largeur-liste', LISTE, stockage),
  volet: relire('largeur-volet', VOLET, stockage),
  /** La conversation choisie. */
  choisie: null as number | null,
  recherche: '',
  /** Les parties repliées de la liste, par leur clé. */
  replies: { archivees: true } as Record<string, boolean>,
  /** Le panneau droit, ouvert ou non, selon la largeur : il est replié d'office quand la place manque. */
  voletLarge: true,
  voletEtroit: false,
  /** L'onglet du panneau droit, et l'artefact qu'il montre. */
  onglet: 'environnement',
  artefact: null as number | null,
});
