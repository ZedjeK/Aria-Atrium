// Un nom trop long pour une pastille : la fin est remplacée par des points de suspension. Le nom entier reste dans le
// panneau droit et dans la liste des modèles.
export function abreger(nom: string, maximum = 22): string {
  return nom.length > maximum ? `${nom.slice(0, maximum - 1)}…` : nom;
}
