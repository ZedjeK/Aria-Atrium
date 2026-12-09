import { describe, expect, it } from 'vitest';
import type { EtatMoteur, EtatMoteurs, Situation } from '../api';
import { aFaire, aMettreAJour, resume } from './resume';

const moteur = (id: string, situation: Situation, taille: number | null = 10): EtatMoteur => ({
  id,
  nom: id,
  enService: null,
  precedente: null,
  publiee: null,
  taille,
  situation,
  anciennes: [],
});
const etat = (majAuLancement: boolean, ...moteurs: EtatMoteur[]): EtatMoteurs => ({
  majAuLancement,
  moteurs,
  erreurs: [],
});

describe('aMettreAJour', () => {
  it('n’installe jamais seul un moteur absent, écarté ou de version majeure', () => {
    const e = etat(true, moteur('a', 'absent'), moteur('b', 'ecartee'), moteur('c', 'versionMajeure'));
    expect(aMettreAJour(e)).toEqual([]);
  });

  it('met à jour les moteurs installés, si le réglage est coché', () => {
    expect(aMettreAJour(etat(true, moteur('a', 'miseAJour'), moteur('b', 'aJour')))).toEqual(['a']);
    expect(aMettreAJour(etat(false, moteur('a', 'miseAJour')))).toEqual([]);
  });
});

describe('resume', () => {
  it('met en avant ce qui demande le plus d’attention', () => {
    expect(resume(etat(true, moteur('a', 'absent'), moteur('b', 'versionMajeure')), false).detail).toBe(
      'version majeure',
    );
    expect(resume(etat(true, moteur('a', 'aJour'), moteur('b', 'absent')), false).detail).toBe('à installer');
    expect(resume(etat(true, moteur('a', 'aJour')), false)).toEqual({ detail: 'à jour', ton: 'actif' });
    expect(resume(null, true).detail).toBe('installation');
  });
});

describe('aFaire', () => {
  it('désigne le premier moteur qu’un clic peut servir', () => {
    expect(aFaire([moteur('a', 'absent', null), moteur('b', 'miseAJour'), moteur('c', 'absent')])).toBe('b');
    expect(aFaire([moteur('a', 'aJour')])).toBeNull();
  });
});
