// Les outils qu'on peut donner à un agent écrit par l'utilisateur, et ce que l'un demande des autres
// (appli\src\agents_perso.rs).

export const OUTILS_AGENT: readonly { id: string; titre: string; aide: string }[] = [
  { id: 'fichiers', titre: 'Lire le dossier de travail', aide: 'Lister, lire et chercher.' },
  { id: 'ecriture', titre: 'Écrire dans le dossier', aide: 'Avec les mêmes accords que l’assistant.' },
  { id: 'powershell', titre: 'Commandes PowerShell', aide: 'Chacune te demande ton accord.' },
  { id: 'linux', titre: 'Linux isolé', aide: 'S’il est installé.' },
  { id: 'web', titre: 'Recherche web', aide: 'Chaque requête te demande ton accord.' },
  { id: 'artefacts', titre: 'Fabriquer des pages', aide: 'Les artefacts, à côté de la conversation.' },
  { id: 'competences', titre: 'Charger des compétences', aide: 'Les tiennes et les livrées.' },
  { id: 'memoire', titre: 'Notes du projet', aide: 'Le fichier MEMOIRE.md du dossier.' },
];

/** Ce qu'un outil demande en plus de lui. */
const DEMANDE: Readonly<Record<string, readonly string[]>> = {
  ecriture: ['fichiers'],
  powershell: ['fichiers', 'ecriture'],
  linux: ['fichiers'],
  memoire: ['fichiers'],
};

/** Coche ou décoche un outil : cocher ajoute ce qu'il demande, décocher retire ceux qui en dépendent. */
export function basculerOutil(outils: readonly string[], outil: string, coche: boolean): string[] {
  const choisis = new Set(outils);
  if (coche) {
    for (const o of [outil, ...(DEMANDE[outil] ?? [])]) choisis.add(o);
  } else {
    choisis.delete(outil);
    for (const [dependant, requis] of Object.entries(DEMANDE)) {
      if (requis.includes(outil)) choisis.delete(dependant);
    }
  }
  // Dans l'ordre de la liste : le fichier écrit se relit pareil d'une fois à l'autre.
  return OUTILS_AGENT.map((o) => o.id).filter((id) => choisis.has(id));
}
