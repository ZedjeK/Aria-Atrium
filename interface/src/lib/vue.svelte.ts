// Ce que l'écran des conversations retient d'une page à l'autre, tant que l'appli est ouverte.
export const vue = $state({
  /** La conversation choisie. */
  choisie: null as number | null,
  recherche: '',
  /** Les parties repliées de la liste, par leur clé. */
  replies: { archivees: true } as Record<string, boolean>,
  /** Le panneau droit, ouvert ou non, selon la largeur : il est replié d'office quand la place manque. */
  voletLarge: true,
  voletEtroit: false,
});
