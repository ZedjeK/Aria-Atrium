import { describe, expect, it } from 'vitest';
import { VOLET, ajuster, borner, relire, retenir } from './largeurs';

describe('borner', () => {
  it('ramène dans les bornes et remplace une valeur absurde', () => {
    expect(borner(10, VOLET)).toBe(VOLET.min);
    expect(borner(9999, VOLET)).toBe(VOLET.max);
    expect(borner(Number.NaN, VOLET)).toBe(VOLET.defaut);
  });
});

describe('ajuster', () => {
  it('garde la largeur voulue quand la place suffit', () => {
    expect(ajuster(700, 2400)).toBe(700);
  });

  it('rogne le panneau droit pour garder la conversation', () => {
    // 1000 − 360 de conversation − 14 de poignée = 626 pour le panneau.
    expect(ajuster(700, 1000)).toBe(626);
  });

  it('ne descend jamais sous le minimum du panneau, même sans place', () => {
    expect(ajuster(700, 600)).toBe(VOLET.min);
  });

  it('ne mesure rien quand le total est nul', () => {
    expect(ajuster(500, 0)).toBe(500);
  });

  it('ne compte pas un panneau replié', () => {
    expect(ajuster(null, 800)).toBeNull();
  });
});

describe('relire et retenir', () => {
  it('relit ce qui a été retenu, borné, ou la largeur d’origine', () => {
    const memoire = new Map<string, string>();
    const stockage = { getItem: (c: string) => memoire.get(c) ?? null, setItem: (c: string, v: string) => void memoire.set(c, v) };
    expect(relire('volet', VOLET, stockage)).toBe(VOLET.defaut);
    retenir('volet', 500, stockage);
    expect(relire('volet', VOLET, stockage)).toBe(500);
    retenir('volet', 5, stockage);
    expect(relire('volet', VOLET, stockage)).toBe(VOLET.min);
    expect(relire('volet', VOLET, undefined)).toBe(VOLET.defaut);
  });
});
