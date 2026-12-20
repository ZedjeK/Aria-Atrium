// Le Markdown des réponses, découpé en morceaux que Svelte affiche comme du texte : rien n'est jamais injecté en HTML.
// Seul ce qu'un modèle écrit couramment est reconnu ; le reste s'affiche tel quel.

export interface Passage {
  genre: 'texte' | 'code' | 'gras' | 'italique';
  texte: string;
}

export type Bloc =
  | { genre: 'code'; langue: string; texte: string }
  | { genre: 'titre'; passages: Passage[] }
  | { genre: 'liste'; ordonnee: boolean; debut: number; elements: Passage[][] }
  | { genre: 'citation'; blocs: Bloc[] }
  | { genre: 'tableau'; entete: Passage[][]; lignes: Passage[][][] }
  | { genre: 'paragraphe'; passages: Passage[] };

const EN_LIGNE = /(`[^`\n]+`)|(\*\*(?=\S)[^*\n]*[^*\s]\*\*)|(\*(?=[^\s*])[^*\n]*[^*\s]\*)/g;

export function passages(texte: string): Passage[] {
  const trouves: Passage[] = [];
  let debut = 0;
  for (const m of texte.matchAll(EN_LIGNE)) {
    if (m.index > debut) trouves.push({ genre: 'texte', texte: texte.slice(debut, m.index) });
    const [tout, code, gras] = m;
    if (code) trouves.push({ genre: 'code', texte: tout.slice(1, -1) });
    else if (gras) trouves.push({ genre: 'gras', texte: tout.slice(2, -2) });
    else trouves.push({ genre: 'italique', texte: tout.slice(1, -1) });
    debut = m.index + tout.length;
  }
  if (debut < texte.length) trouves.push({ genre: 'texte', texte: texte.slice(debut) });
  return trouves;
}

const PUCE = /^\s*([-*+]|\d{1,3}[.)])\s+(.*)$/;
const TITRE = /^#{1,6}\s+(.*)$/;
const CLOTURE = /^\s*```\s*([\w+#-]*)/;

/** La ligne de tirets sous l'en-tête d'un tableau. */
const SEPARATEUR = /^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$/;

/** Les cellules d'une ligne de tableau ; une barre écrite dans du code n'en sépare pas. */
function cellules(ligne: string): Passage[][] {
  const trouvees: string[] = [''];
  let code = false;
  for (const c of ligne.trim().replace(/^\|/, '').replace(/\|$/, '')) {
    if (c === '`') code = !code;
    if (c === '|' && !code) trouvees.push('');
    else trouvees[trouvees.length - 1] += c;
  }
  return trouvees.map((cellule) => passages(cellule.trim()));
}

export function decouper(source: string): Bloc[] {
  const lignes = source.replace(/\r\n/g, '\n').split('\n');
  const blocs: Bloc[] = [];
  let paragraphe: string[] = [];
  const finir = () => {
    if (paragraphe.length) blocs.push({ genre: 'paragraphe', passages: passages(paragraphe.join('\n')) });
    paragraphe = [];
  };
  for (let i = 0; i < lignes.length; i++) {
    const ligne = lignes[i] ?? '';
    const cloture = CLOTURE.exec(ligne);
    if (cloture) {
      finir();
      const code: string[] = [];
      // Pendant la réponse, le bloc n'est pas encore refermé : il va jusqu'au bout.
      for (i++; i < lignes.length && !/^\s*```\s*$/.test(lignes[i] ?? ''); i++) code.push(lignes[i] ?? '');
      blocs.push({ genre: 'code', langue: cloture[1] ?? '', texte: code.join('\n') });
      continue;
    }
    const titre = TITRE.exec(ligne);
    const puce = PUCE.exec(ligne);
    if (ligne.includes('|') && SEPARATEUR.test(lignes[i + 1] ?? '') && (lignes[i + 1] ?? '').includes('|')) {
      finir();
      const corps: Passage[][][] = [];
      for (i += 2; i < lignes.length && (lignes[i] ?? '').trim().startsWith('|'); i++) corps.push(cellules(lignes[i] ?? ''));
      i--;
      blocs.push({ genre: 'tableau', entete: cellules(ligne), lignes: corps });
    } else if (titre) {
      finir();
      blocs.push({ genre: 'titre', passages: passages(titre[1] ?? '') });
    } else if (puce) {
      finir();
      const ordonnee = /\d/.test(puce[1] ?? '');
      const dernier = blocs.at(-1);
      const element = passages(puce[2] ?? '');
      if (dernier?.genre === 'liste' && dernier.ordonnee === ordonnee) dernier.elements.push(element);
      // Une liste qui reprend après un bloc de code garde le numéro écrit par le modèle, sinon elle repart à 1.
      else blocs.push({ genre: 'liste', ordonnee, debut: ordonnee ? Number.parseInt(puce[1] ?? '1', 10) : 1, elements: [element] });
    } else if (ligne.startsWith('>')) {
      finir();
      // Les lignes citées se suivent : leur contenu se découpe comme le reste, code compris.
      const cite: string[] = [];
      for (; i < lignes.length && (lignes[i] ?? '').startsWith('>'); i++) cite.push((lignes[i] ?? '').replace(/^>\s?/, ''));
      i--;
      blocs.push({ genre: 'citation', blocs: decouper(cite.join('\n')) });
    } else if (ligne.trim() === '') {
      finir();
    } else {
      paragraphe.push(ligne);
    }
  }
  finir();
  return blocs;
}
