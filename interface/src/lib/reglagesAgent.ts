// Ce que les champs numériques de l'onglet « Agent » doivent contenir avant d'être envoyés au cœur, qui ne sait pas
// lire un champ vide, négatif ou à virgule.

interface Nombres {
  delaiMinutes: number | null;
  resultats: number | null;
}

const dans = (valeur: number | null, min: number, max: number): boolean =>
  valeur !== null && Number.isInteger(valeur) && valeur >= min && valeur <= max;

/** La raison de ne pas enregistrer, ou `null` si les deux nombres conviennent. */
export function refusDesNombres({ delaiMinutes, resultats }: Nombres): string | null {
  if (!dans(delaiMinutes, 1, 30)) return 'Durée maximale : un nombre entier de 1 à 30.';
  if (!dans(resultats, 3, 20)) return 'Nombre de résultats : un nombre entier de 3 à 20.';
  return null;
}
