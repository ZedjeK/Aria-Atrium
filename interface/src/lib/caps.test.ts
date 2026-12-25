import type { ElementFond } from 'aria-interface';
import { describe, expect, it } from 'vitest';
import { cap, motifCaps } from './caps';

const hasard = { ligne: 0.5, retard: 0, angle: 1, sens: 1 as const, valeurs: [0.5, 0, 0.5] as const };
const zone = { largeur: 1000, hauteur: 600, ratio: 2 };

describe('cap', () => {
  it('apparaît puis s’efface', () => {
    expect(cap(hasard, 0, zone).opacite).toBeCloseTo(0);
    expect(cap(hasard, 0.5, zone).opacite).toBeCloseTo(0.55);
    expect(cap(hasard, 1, zone).opacite).toBeCloseTo(0);
  });

  it('pivote depuis son angle de départ, puis tient son cap', () => {
    expect(cap(hasard, 0, zone).angle).toBe(1);
    expect(cap(hasard, 0.75, zone).angle).toBeCloseTo(3.3);
    expect(cap(hasard, 1, zone).angle).toBeCloseTo(3.3);
  });

  it('reste à sa place, à l’échelle de l’écran', () => {
    expect(cap(hasard, 0.3, zone)).toMatchObject({ x: 500, y: 300, rayon: 52 });
  });
});

/** La couleur que prend le motif, pour un cap dont la troisième valeur au hasard est `tour`. */
function couleurDu(tour: number): string {
  const rien = (): void => undefined;
  const contexte = {
    strokeStyle: '',
    translate: rien,
    rotate: rien,
    beginPath: rien,
    closePath: rien,
    arc: rien,
    moveTo: rien,
    lineTo: rien,
    stroke: rien,
    fill: rien,
  };
  const element = { ...zone, contexte, avance: 0.5, couleur: '#7df9ff', hasard: { ...hasard, valeurs: [0.5, 0, tour] } };
  motifCaps(element as unknown as ElementFond);
  return contexte.strokeStyle;
}

describe('motifCaps', () => {
  it('trace un cap sur trois environ dans l’orange de la palette, les autres dans la couleur reçue', () => {
    expect(couleurDu(0.9)).toBe('#ff8a1f');
    expect(couleurDu(0.2)).toBe('#7df9ff');
  });
});
