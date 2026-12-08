// La fenêtre refuse les balises <style> écrites à la volée (`style-src 'self'`), et le terminal en fabrique. Plutôt que
// d'assouplir cette règle, leur texte est recopié dans des feuilles construites, qu'elle ne bloque pas.

/** Suit les <style> d'un élément ; la fonction rendue arrête le suivi et retire les feuilles. */
export function reprendreStyles(racine: Element): () => void {
  const feuilles = new Map<HTMLStyleElement, CSSStyleSheet>();

  function copier(style: HTMLStyleElement): void {
    let feuille = feuilles.get(style);
    if (!feuille) {
      feuille = new CSSStyleSheet();
      feuilles.set(style, feuille);
      document.adoptedStyleSheets = [...document.adoptedStyleSheets, feuille];
    }
    feuille.replaceSync(style.textContent ?? '');
  }

  const chercher = (noeud: Node): void => {
    if (noeud instanceof HTMLStyleElement) copier(noeud);
    else if (noeud instanceof Element) noeud.querySelectorAll('style').forEach(copier);
  };

  // L'écran du terminal change sans arrêt : seuls les changements d'un <style> sont repris.
  const veille = new MutationObserver((changements) => {
    for (const { target, addedNodes } of changements) {
      if (target instanceof HTMLStyleElement) copier(target);
      else if (target.parentNode instanceof HTMLStyleElement) copier(target.parentNode);
      else addedNodes.forEach(chercher);
    }
  });
  veille.observe(racine, { childList: true, characterData: true, subtree: true });
  chercher(racine);

  return () => {
    veille.disconnect();
    const miennes = new Set(feuilles.values());
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((f) => !miennes.has(f));
    feuilles.clear();
  };
}
