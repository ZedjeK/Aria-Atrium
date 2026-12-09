// Ce que l'écran des conversations retient d'une page à l'autre, tant que l'appli est ouverte ; la largeur du
// panneau droit l'est aussi d'un lancement à l'autre.
import { VOLET, relire } from './largeurs';

const stockage = typeof localStorage === 'undefined' ? undefined : localStorage;

export const vue = $state({
  /** La largeur voulue du panneau droit, en pixels. */
  volet: relire('largeur-volet', VOLET, stockage),
  /** La conversation choisie. */
  choisie: null as number | null,
  recherche: '',
  /** Les parties repliées de la liste du menu, par leur clé. */
  replies: { archivees: true } as Record<string, boolean>,
  /** Le panneau droit, ouvert ou non, selon la largeur : il est replié d'office quand la place manque. */
  voletLarge: true,
  voletEtroit: false,
  /** L'onglet du panneau droit, et l'artefact qu'il montre. */
  onglet: 'environnement',
  artefact: null as number | null,
});
