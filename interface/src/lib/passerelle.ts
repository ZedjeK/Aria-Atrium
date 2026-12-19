// Le serveur local, côté page : les exemples de configuration à donner aux programmes, et le port permis.
// Rien ici ne touche au réseau : la passerelle vit dans l'appli (Rust).

/** Le port d'office du serveur local ; 8700 à 8711 sont à Aria Pilote. */
export const PORT_D_OFFICE = 8720;
/** Au-dessous, les ports réservés de Windows. */
export const PORT_MIN = 1024;
export const PORT_MAX = 65535;
/** Le port du moteur de discussion d'Atrium : la passerelle ne peut pas le prendre. */
export const PORT_DU_MOTEUR = 8701;

/** Un port permis pour la passerelle, ou `null` si ce n'en est pas un. */
export function portPermis(valeur: string): number | null {
  if (!/^\d{1,5}$/.test(valeur.trim())) return null;
  const n = Number.parseInt(valeur, 10);
  if (n < PORT_MIN || n > PORT_MAX || n === PORT_DU_MOTEUR) return null;
  return n;
}

export interface Exemple {
  titre: string;
  /** Ce que l'utilisateur colle dans PowerShell ou dans le programme. */
  texte: string;
  explication: string;
}

/**
 * Les exemples de configuration. `jeton` vaut `<ton jeton>` tant que l'utilisateur ne l'a pas demandé : un exemple
 * copié sans le jeton ne livre rien.
 */
export function exemples(adresse: string, jeton: string): Exemple[] {
  return [
    {
      titre: 'Claude Code',
      texte: `$env:ANTHROPIC_BASE_URL = "${adresse}"\n$env:ANTHROPIC_AUTH_TOKEN = "${jeton}"\nclaude`,
      explication:
        'Le nom du modèle est ignoré : toute demande est servie par le modèle chargé dans Atrium, qui doit gérer les outils.',
    },
    {
      titre: 'Kit Anthropic (Python)',
      texte: `$env:ANTHROPIC_BASE_URL = "${adresse}"\n$env:ANTHROPIC_API_KEY = "${jeton}"`,
      explication: 'Le kit ajoute lui-même /v1/messages : ne mets pas /v1 à la fin de l\'adresse.',
    },
    {
      titre: 'Kit OpenAI (Python) et la plupart des éditeurs',
      texte: `$env:OPENAI_BASE_URL = "${adresse}/v1"\n$env:OPENAI_API_KEY = "${jeton}"`,
      explication: 'Ici l\'adresse se termine par /v1.',
    },
    {
      titre: 'Un essai à la main (curl)',
      texte: `curl.exe ${adresse}/v1/models -H "Authorization: Bearer ${jeton}"`,
      explication: 'Rend le nom du modèle chargé ; sans modèle chargé, la réponse est 503.',
    },
  ];
}
