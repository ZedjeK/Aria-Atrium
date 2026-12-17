import { describe, expect, it } from 'vitest';
import type { Souvenir } from '../api';
import { phraseSouvenir } from './souvenirs';

const souvenir = (texte: string, sujet = 'Voiture'): Souvenir => ({
  id: 1,
  sujet,
  texte,
  categorie: 'toi',
  cree: 0,
  modifie: 0,
});

describe('phraseSouvenir', () => {
  it('dit ce qui a été retenu, changé, oublié ou annulé', () => {
    const neuf = souvenir('il roule en Clio');
    expect(phraseSouvenir({ apres: neuf, annule: false })).toBe('Retenu : Voiture : il roule en Clio');
    expect(phraseSouvenir({ avant: neuf, apres: souvenir('il roule en Captur', ''), annule: false })).toBe(
      'Souvenir mis à jour : il roule en Captur',
    );
    expect(phraseSouvenir({ avant: neuf, annule: true })).toBe('Oublié : Voiture : il roule en Clio (annulé)');
    expect(phraseSouvenir({ annule: false })).toBeNull();
  });
});
