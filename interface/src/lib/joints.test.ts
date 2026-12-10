import { describe, expect, it } from 'vitest';
import { JointsGardes, ajouterJoints, sansEnvoyes } from './joints';

describe('les pièces à joindre', () => {
  it('ne dépassent pas cinq, et le surplus est compté', () => {
    const { joints, ignores } = ajouterJoints(['a'], ['a', 'b', 'c', 'd', 'e', 'f', 'g']);
    expect(joints).toEqual(['a', 'b', 'c', 'd', 'e']);
    expect(ignores).toBe(2);
  });

  it('ne perdent que ce qui est parti', () => {
    expect(sansEnvoyes(['a', 'b', 'c'], ['a', 'c'])).toEqual(['b']);
    expect(sansEnvoyes(['a', 'b'], [])).toEqual(['a', 'b']);
  });

  it('restent dans leur conversation', () => {
    const gardes = new JointsGardes();
    expect(gardes.changer(1, 2, ['a'])).toEqual([]);
    expect(gardes.changer(2, 1, ['b'])).toEqual(['a']);
    expect(gardes.changer(1, 2, ['a'])).toEqual(['b']);
  });

  it('suivent la demande quand sa conversation se crée', () => {
    const gardes = new JointsGardes();
    expect(gardes.changer(null, 3, ['a'])).toEqual(['a']);
  });

  it('partent aussi d’une conversation qu’on a quittée', () => {
    const gardes = new JointsGardes();
    gardes.changer(1, 2, ['a', 'b']);
    gardes.retirer(1, ['a']);
    expect(gardes.changer(2, 1, [])).toEqual(['b']);
  });
});
