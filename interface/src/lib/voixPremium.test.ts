import { describe, expect, it } from 'vitest';
import { PREMIER_MORCEAU_MAX, decoderSon, duree, morceauxPourMing } from './voixPremium';

function corps(taux: number, echantillons: number[]): ArrayBuffer {
  const tampon = new ArrayBuffer(4 + 2 * echantillons.length);
  const vue = new DataView(tampon);
  vue.setUint32(0, taux, true);
  echantillons.forEach((e, i) => vue.setInt16(4 + 2 * i, e, true));
  return tampon;
}

describe('decoderSon', () => {
  it('lit la fréquence et ramène les échantillons de -1 à 1', () => {
    const son = decoderSon(corps(44100, [0, 16384, -16384, 32767, -32768]));
    expect(son.taux).toBe(44100);
    expect(Array.from(son.echantillons)).toEqual([0, 0.5, -0.5, 32767 / 32768, -1]);
  });

  it('calcule la durée', () => {
    expect(duree(decoderSon(corps(44100, new Array<number>(44100).fill(0))))).toBeCloseTo(1, 6);
    expect(duree(decoderSon(corps(22050, new Array<number>(11025).fill(0))))).toBeCloseTo(0.5, 6);
  });

  it('refuse un son vide ou trop court', () => {
    expect(() => decoderSon(new ArrayBuffer(0))).toThrow('vide');
    expect(() => decoderSon(corps(44100, []))).toThrow('vide');
    expect(() => decoderSon(new ArrayBuffer(5))).toThrow('vide');
  });

  it('refuse une fréquence invraisemblable', () => {
    for (const taux of [0, 100, 7999, 48001, 4_000_000_000]) {
      expect(() => decoderSon(corps(taux, [1, 2])), String(taux)).toThrow('fréquence');
    }
    expect(() => decoderSon(corps(8000, [1, 2]))).not.toThrow();
    expect(() => decoderSon(corps(48000, [1, 2]))).not.toThrow();
  });

  it('refuse des échantillons coupés en deux', () => {
    const impair = new ArrayBuffer(4 + 3);
    new DataView(impair).setUint32(0, 44100, true);
    expect(() => decoderSon(impair)).toThrow('coupé');
  });
});

describe('morceauxPourMing', () => {
  it('coupe le premier morceau court et laisse les autres entiers', () => {
    const premiere = `${'mot '.repeat(30).trim()}, ${'autre '.repeat(10).trim()}.`;
    const texte = `${premiere} Une seconde phrase, plus calme.`;
    const morceaux = morceauxPourMing(texte);
    expect(morceaux.length).toBeGreaterThan(2);
    expect(morceaux[0]?.length).toBeLessThanOrEqual(PREMIER_MORCEAU_MAX);
    expect(morceaux.at(-1)).toBe('Une seconde phrase, plus calme.');
    expect(morceaux.join(' ').replace(/\s+/g, ' ')).toBe(texte);
  });

  it('garde une phrase courte d’un bloc', () => {
    expect(morceauxPourMing('Bonjour. Voici la suite.')).toEqual(['Bonjour.', 'Voici la suite.']);
  });

  it('rend une liste vide pour un texte vide', () => {
    expect(morceauxPourMing('')).toEqual([]);
  });
});
