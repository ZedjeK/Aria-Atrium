import { describe, expect, it } from 'vitest';
import {
  CARACTERES_PAR_SECONDE,
  DEMANDE_FIXE_S,
  MORCEAU_MAX,
  MORCEAU_MIN,
  PREMIER_MORCEAU_MAX,
  PlanDeLecture,
  RHO_DEFAUT,
  decoderSon,
  duree,
  rhoMesure,
  taillePermise,
} from './voixPremium';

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

/** Tous les morceaux d'un texte, avec une taille demandée à chaque appel. */
function tous(texte: string, taille: (n: number) => number): string[] {
  const plan = new PlanDeLecture(texte);
  const morceaux: string[] = [];
  for (let n = 0; ; n++) {
    const m = plan.suivant(taille(n));
    if (m === undefined) break;
    morceaux.push(m);
  }
  return morceaux;
}

describe('PlanDeLecture', () => {
  const longue = (n: number) => `${'mot '.repeat(n).trim()}.`;

  it('coupe le premier morceau court, quelle que soit la taille demandée ensuite', () => {
    const premiere = `${'mot '.repeat(30).trim()}, ${'autre '.repeat(10).trim()}.`;
    const texte = `${premiere} Une seconde phrase, plus calme.`;
    const morceaux = tous(texte, () => 100);
    expect(morceaux[0]?.length).toBeLessThanOrEqual(PREMIER_MORCEAU_MAX);
    expect(morceaux.join(' ').replace(/\s+/g, ' ')).toBe(texte);
  });

  it('ne dépasse jamais la taille demandée, ni la taille du premier morceau pour le premier', () => {
    const texte = Array.from({ length: 12 }, () => longue(60)).join(' ');
    const tailles = [40, 45, 60, 80, 140, 35];
    const morceaux = tous(texte, (n) => tailles[n % tailles.length] ?? 40);
    expect(morceaux.join(' ')).toBe(texte);
    morceaux.forEach((m, n) => {
      const permis = n === 0 ? PREMIER_MORCEAU_MAX : tailles[n % tailles.length] ?? 40;
      expect(m.length, `morceau ${n} : ${m}`).toBeLessThanOrEqual(permis);
    });
  });

  it('un morceau demandé plus grand garde plus de texte', () => {
    const texte = Array.from({ length: 6 }, () => longue(60)).join(' ');
    const petits = tous(texte, () => 40);
    const grands = tous(texte, () => 140);
    expect(grands.length).toBeLessThan(petits.length);
  });

  it('garde la première phrase seule et regroupe les phrases courtes qui suivent', () => {
    expect(tous('Bonjour. Voici la suite.', () => 100)).toEqual(['Bonjour.', 'Voici la suite.']);
    expect(tous('A. B. C. D.', () => 100)).toEqual(['A.', 'B. C. D.']);
  });

  it('ne regroupe pas au-delà de la taille demandée', () => {
    const phrase = 'Voici une phrase de trente-cinq signes.';
    expect(tous(`${phrase} ${phrase} ${phrase}`, () => 45)).toEqual([phrase, phrase, phrase]);
  });

  it('rend rien pour un texte vide, et dit quand il est fini', () => {
    expect(new PlanDeLecture('').suivant()).toBeUndefined();
    const plan = new PlanDeLecture('Une phrase.');
    expect(plan.fini).toBe(false);
    expect(plan.suivant()).toBe('Une phrase.');
    expect(plan.fini).toBe(true);
  });
});

describe('taillePermise', () => {
  it('donne un morceau plus long quand le tampon est plein ou la carte rapide', () => {
    expect(taillePermise(10, 0.8)).toBeGreaterThan(taillePermise(5, 0.8));
    expect(taillePermise(5, 0.6)).toBeGreaterThan(taillePermise(5, 1));
  });

  it('reste dans ses bornes', () => {
    expect(taillePermise(0, 0.8)).toBe(MORCEAU_MIN);
    expect(taillePermise(-3, 0.8)).toBe(MORCEAU_MIN);
    expect(taillePermise(1000, 0.8)).toBe(MORCEAU_MAX);
    expect(taillePermise(Number.NaN, Number.NaN)).toBe(MORCEAU_MIN);
  });

  it('suit le calcul : le morceau choisi se calcule avant la fin du son en cours', () => {
    for (const rho of [0.6, 0.8, 1, 1.4]) {
      for (const tampon of [4, 6, 9, 14]) {
        const taille = taillePermise(tampon, rho);
        if (taille === MORCEAU_MIN || taille === MORCEAU_MAX) continue;
        const calculS = DEMANDE_FIXE_S + (taille / CARACTERES_PAR_SECONDE) * rho;
        expect(calculS, `tampon ${tampon}, rho ${rho}`).toBeLessThanOrEqual(tampon + 0.05);
      }
    }
  });
});

describe('rhoMesure', () => {
  it('retire le temps fixe de la demande', () => {
    expect(rhoMesure(3.4, 3.6)).toBeCloseTo((3.4 - DEMANDE_FIXE_S) / 3.6, 6);
  });

  it('ramène une mesure aberrante dans ses bornes', () => {
    expect(rhoMesure(0.1, 5)).toBe(0.4);
    expect(rhoMesure(500, 1)).toBe(2);
    expect(rhoMesure(Number.NaN, 1)).toBe(RHO_DEFAUT);
    expect(rhoMesure(3, 0)).toBe(RHO_DEFAUT);
  });
});