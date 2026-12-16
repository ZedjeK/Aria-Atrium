import { describe, expect, it } from 'vitest';
import { basculerOutil } from './outilsAgent';

describe('les outils d’un agent', () => {
  it('ajoute ce qu’un outil demande, dans l’ordre de la liste', () => {
    expect(basculerOutil([], 'ecriture', true)).toEqual(['fichiers', 'ecriture']);
    expect(basculerOutil(['web'], 'powershell', true)).toEqual(['fichiers', 'ecriture', 'powershell', 'web']);
  });

  it('retire ceux qui dépendent d’un outil décoché', () => {
    const tout = ['fichiers', 'ecriture', 'powershell', 'linux', 'web', 'memoire'];
    expect(basculerOutil(tout, 'fichiers', false)).toEqual(['web']);
    expect(basculerOutil(tout, 'ecriture', false)).toEqual(['fichiers', 'linux', 'web', 'memoire']);
  });

  it('ne change pas les autres', () => {
    expect(basculerOutil(['fichiers', 'web'], 'web', false)).toEqual(['fichiers']);
    expect(basculerOutil(['fichiers'], 'web', true)).toEqual(['fichiers', 'web']);
  });
});
