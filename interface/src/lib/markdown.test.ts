import { describe, expect, it } from 'vitest';
import { decouper, passages } from './markdown';

describe('passages', () => {
  it('reconnaît le code, le gras et l’italique', () => {
    expect(passages('a `b` **c** *d*.').map((p) => [p.genre, p.texte])).toEqual([
      ['texte', 'a '],
      ['code', 'b'],
      ['texte', ' '],
      ['gras', 'c'],
      ['texte', ' '],
      ['italique', 'd'],
      ['texte', '.'],
    ]);
  });

  it('laisse tels quels une multiplication et du HTML', () => {
    expect(passages('2 * 3 * 4 <img src=x>')).toEqual([{ genre: 'texte', texte: '2 * 3 * 4 <img src=x>' }]);
  });
});

describe('decouper', () => {
  it('sépare titre, listes, code et paragraphes', () => {
    const blocs = decouper('# Titre\n\nun\ndeux\n- a\n- b\n1. c\n```ps1\nGet-Date\n# pas un titre\n```\n> cité');
    expect(blocs.map((b) => b.genre)).toEqual(['titre', 'paragraphe', 'liste', 'liste', 'code', 'citation']);
    expect(blocs[4]).toEqual({ genre: 'code', langue: 'ps1', texte: 'Get-Date\n# pas un titre' });
  });

  it('garde le numéro d\'une liste qui reprend après un bloc de code', () => {
    const blocs = decouper('1. un\n```ps1\nGet-Date\n```\n2. deux\n3. trois');
    expect(blocs.map((b) => b.genre)).toEqual(['liste', 'code', 'liste']);
    expect(blocs[0]).toMatchObject({ ordonnee: true, debut: 1 });
    expect(blocs[2]).toMatchObject({ ordonnee: true, debut: 2 });
    expect(decouper('- a')[0]).toMatchObject({ ordonnee: false, debut: 1 });
  });

  it('lit un tableau, barres dans le code comprises', () => {
    const [tableau, suite] = decouper('| Élément | Rôle |\n|---|:---:|\n| `a | b` | **c** |\nfin');
    expect(tableau).toMatchObject({ genre: 'tableau' });
    if (tableau?.genre !== 'tableau') return;
    expect(tableau.entete.map((c) => c[0]?.texte)).toEqual(['Élément', 'Rôle']);
    expect(tableau.lignes[0]?.map((c) => c[0])).toEqual([
      { genre: 'code', texte: 'a | b' },
      { genre: 'gras', texte: 'c' },
    ]);
    expect(suite?.genre).toBe('paragraphe');
  });

  it('découpe aussi le code placé dans une citation', () => {
    expect(decouper('> avant\n> ```ps1\n> Get-Date\n> ```\naprès')[0]).toEqual({
      genre: 'citation',
      blocs: [
        { genre: 'paragraphe', passages: [{ genre: 'texte', texte: 'avant' }] },
        { genre: 'code', langue: 'ps1', texte: 'Get-Date' },
      ],
    });
  });

  it('garde un bloc de code encore ouvert pendant la réponse', () => {
    expect(decouper('```\nabc')).toEqual([{ genre: 'code', langue: '', texte: 'abc' }]);
  });
});
