// Tauri gèle `Object.prototype` (`freezePrototype`, gardé) : écrire `objet.toString = …` sur un objet ordinaire lève
// alors une erreur. xterm.js le fait une fois à son chargement, ce qui empêchait toute l'interface de se monter.
// Vite réécrit cette instruction à la construction (vite.config.ts).

const AFFECTATION = /(?<![\w$.])([\w$]+)\.toString=([\w$]+)(?=[;,}])/g;

/** Remplace l'unique `x.toString=y` de xterm.js par une définition, permise avec un prototype gelé. */
export function degeler(code: string): string {
  const trouvees = [...code.matchAll(AFFECTATION)];
  if (trouvees.length !== 1) {
    // Une autre version de xterm.js : mieux vaut arrêter la construction que livrer une fenêtre vide.
    throw new Error(`xterm.js a changé : ${trouvees.length} affectation(s) de toString au lieu d'une`);
  }
  return code.replace(
    AFFECTATION,
    'Object.defineProperty($1,"toString",{value:$2,writable:!0,enumerable:!0,configurable:!0})',
  );
}
