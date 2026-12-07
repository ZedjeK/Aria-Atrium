import { describe, expect, it } from 'vitest';
import { tient } from './decouvrir';

const Go = 1024 ** 3;

describe('ce qui tient sur la carte', () => {
  it('compte une marge pour le contexte', () => {
    expect(tient(10 * Go, 16 * Go)).toBe('tient sur ta carte');
    expect(tient(15 * Go, 16 * Go)).toBe('débordera en mémoire vive');
  });
  it('se tait sans carte connue', () => {
    expect(tient(1 * Go, null)).toBe('');
  });
});
