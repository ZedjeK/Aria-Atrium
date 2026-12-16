import { describe, expect, it } from 'vitest';
import { conversationsQuiRepondent, mention, nouvelleReponse, recevoir } from './reponses';

describe('les réponses en cours', () => {
  it('rangent le texte et la réflexion dans leur réponse, sans toucher aux autres', () => {
    const a = nouvelleReponse(1, 'nouveau', 'a', undefined);
    const b = nouvelleReponse(2, 'nouveau', 'b', undefined);
    expect(recevoir(a, { genre: 'texte', texte: 'un ' })).toBe(true);
    recevoir(a, { genre: 'texte', texte: 'deux' });
    recevoir(b, { genre: 'reflexion', texte: 'hm' });
    expect([a.texte, a.reflexion, b.texte, b.reflexion]).toEqual(['un deux', '', '', 'hm']);
  });

  it('dit qu’elle attend sa place, puis plus dès que la réponse arrive', () => {
    const a = nouvelleReponse(1, 'nouveau', 'a', undefined);
    recevoir(a, { genre: 'attente' });
    expect(a.attente).toBe(true);
    expect(mention(a, false)).toContain('place sur le moteur');
    recevoir(a, { genre: 'texte', texte: 'x' });
    expect(a.attente).toBe(false);
    expect(mention(a, false)).toBe('Le modèle travaille…');
    expect(mention(a, true)).toContain('ta réponse');
  });

  it('range les agents finis quand l’assistant reprend la parole', () => {
    const a = nouvelleReponse(1, 'nouveau', 'a', undefined);
    recevoir(a, { genre: 'agent', agent: 'explorateur', outil: '', sujet: '' });
    recevoir(a, { genre: 'agent', agent: 'explorateur', outil: 'fini', sujet: '' });
    expect(a.agents.length).toBe(1);
    recevoir(a, { genre: 'texte', texte: 'voilà' });
    expect(a.agents.every((g) => !g.fini)).toBe(true);
  });

  it('laisse à la page ce qui la concerne', () => {
    const a = nouvelleReponse(1, 'nouveau', 'a', undefined);
    for (const morceau of [{ genre: 'accord' }, { genre: 'etape' }, { genre: 'contexte', occupe: 3 }] as const) {
      expect(recevoir(a, morceau)).toBe(false);
    }
  });

  it('nomme les conversations qui répondent', () => {
    expect(conversationsQuiRepondent({ 4: nouvelleReponse(4, 'nouveau', '', undefined) })).toEqual([4]);
    expect(conversationsQuiRepondent({})).toEqual([]);
  });
});
