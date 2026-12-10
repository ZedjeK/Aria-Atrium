import { describe, expect, it } from 'vitest';
import { refusDesNombres } from './reglagesAgent';

describe('les nombres des réglages de l’agent', () => {
  it('sont acceptés dans leurs bornes', () => {
    expect(refusDesNombres({ delaiMinutes: 1, resultats: 20 })).toBeNull();
  });

  it('sont refusés vides, négatifs, à virgule ou hors bornes, avec ce qui est attendu', () => {
    for (const delaiMinutes of [null, -1, 2.5, 0, 31]) {
      expect(refusDesNombres({ delaiMinutes, resultats: 8 })).toBe('Durée maximale : un nombre entier de 1 à 30.');
    }
    expect(refusDesNombres({ delaiMinutes: 5, resultats: null })).toBe(
      'Nombre de résultats : un nombre entier de 3 à 20.',
    );
  });
});
