import { describe, expect, it } from 'vitest';
import type { Reglage } from '../api';
import { demandeRechargement, grouper, remplis, siVide } from './fiche';

const reglage = (cle: string, groupe: string, essentiel = false): Reglage => ({
  cle,
  titre: cle === 'temperature' ? 'Température' : cle,
  groupe,
  essentiel,
  aide: '',
  attention: '',
  vide: 'Au choix du moteur',
  forme: 'drapeau',
  origine: null,
});

describe('la fiche d’un modèle', () => {
  const tous = [reglage('temperature', 'Réponses', true), reglage('top_k', 'Réponses'), reglage('--prio', 'Vitesse')];

  it('replie les réglages avancés et compte ceux qui sont réglés', () => {
    const [reponses, vitesse] = grouper(tous, { top_k: '3' });
    expect(reponses?.essentiels.map((r) => r.cle)).toEqual(['temperature']);
    expect([reponses?.avances.length, reponses?.avancesRegles]).toEqual([1, 1]);
    expect([vitesse?.titre, vitesse?.essentiels.length, vitesse?.avancesRegles]).toEqual(['Vitesse', 0, 0]);
  });

  it('cherche sans tenir compte des accents ni du repli', () => {
    expect(grouper(tous, {}, 'temperature').map((g) => g.essentiels[0]?.cle)).toEqual(['temperature']);
    expect(grouper(tous, {}, '--prio')[0]?.essentiels.length).toBe(1);
  });

  it('annonce ce qui sert quand le champ est vide', () => {
    expect(siVide(reglage('top_k', 'Réponses'))).toBe('Par défaut : au choix du moteur');
    expect(siVide({ ...reglage('temperature', 'Réponses'), origine: '0.7' })).toBe('Par défaut : 0,7');
  });

  it('ne demande un rechargement que pour une option du moteur', () => {
    expect(demandeRechargement({}, { temperature: '1' })).toBe(false);
    expect(demandeRechargement({ '--prio': '1' }, {})).toBe(true);
    expect(remplis({ a: ' ', b: '1' })).toEqual({ b: '1' });
  });
});
