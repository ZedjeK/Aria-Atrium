import { describe, expect, it } from 'vitest';
import { LISTE, VOLET, ajuster, borner, relire, retenir } from './largeurs';

describe('borner', () => {
  it('ramène dans les bornes et remplace une valeur absurde', () => {
    expect(borner(10, LISTE)).toBe(LISTE.min);
    expect(borner(9999, VOLET)).toBe(VOLET.max);
    expect(borner(Number.NaN, LISTE)).toBe(LISTE.defaut);
  });
});

describe('ajuster', () => {
  it('garde les largeurs voulues quand la place suffit', () => {
    expect(ajuster(400, 700, 2400)).toEqual({ liste: 400, volet: 700 });
  });

  it('rogne le panneau droit avant la liste, pour garder la conversation', () => {
    // 1000 − 360 de conversation − 28 de poignées = 612 à partager.
    expect(ajuster(300, 700, 1000)).toEqual({ liste: 300, volet: 312 });
    expect(ajuster(560, 700, 1000)).toEqual({ liste: 312, volet: 300 });
  });

  it('ne compte pas un panneau replié', () => {
    expect(ajuster(560, null, 800)).toEqual({ liste: 426, volet: null });
  });
});

describe('relire et retenir', () => {
  it('relit ce qui a été retenu, borné, ou la largeur d’origine', () => {
    const memoire = new Map<string, string>();
    const stockage = { getItem: (c: string) => memoire.get(c) ?? null, setItem: (c: string, v: string) => void memoire.set(c, v) };
    expect(relire('liste', LISTE, stockage)).toBe(LISTE.defaut);
    retenir('liste', 300, stockage);
    expect(relire('liste', LISTE, stockage)).toBe(300);
    retenir('liste', 5, stockage);
    expect(relire('liste', LISTE, stockage)).toBe(LISTE.min);
    expect(relire('liste', LISTE, undefined)).toBe(LISTE.defaut);
  });
});
