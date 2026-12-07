import { describe, expect, it } from 'vitest';
import { abreger } from './abreger';

describe('abreger', () => {
  it('garde un nom court et coupe un nom long à la longueur voulue', () => {
    expect(abreger('SmolLM2')).toBe('SmolLM2');
    expect(abreger('Qwen4-35B-A3B-Heretic-IQ3_XXS')).toBe('Qwen4-35B-A3B-Heretic…');
  });
});
