import { describe, expect, it } from 'vitest';
import { cap } from './caps';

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
