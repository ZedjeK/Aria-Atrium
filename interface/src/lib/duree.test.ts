import { describe, expect, it } from 'vitest';
import { ajouterSortie, depuis } from './duree';

describe('durées et sorties', () => {
  it('dit une durée en peu de mots', () => {
    expect([depuis(0, 40_000), depuis(0, 200_000), depuis(0, 7_500_000)]).toEqual(['40 s', '3 min', '2 h 05']);
  });

  it('garde la fin d’une longue sortie', () => {
    expect(ajouterSortie('abc', 'def', 4)).toBe('cdef');
  });
});
