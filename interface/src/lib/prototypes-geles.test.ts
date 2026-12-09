import { describe, expect, it } from 'vitest';
import xterm from '@xterm/xterm/lib/xterm.mjs?raw';
import { degeler } from './prototypes-geles';

describe('prototypes gelés', () => {
  it('xterm.js réécrit se charge avec Object.prototype gelé, comme dans l’appli', async () => {
    const code = degeler(xterm);
    // Chaque fichier de test a son propre processus : le gel ne déborde pas sur les autres.
    Object.freeze(Object.prototype);
    const module = (await import(/* @vite-ignore */ `data:text/javascript,${encodeURIComponent(code)}`)) as {
      Terminal: unknown;
    };
    expect(typeof module.Terminal).toBe('function');
  });

  it('refuse un code qui n’a plus la forme attendue', () => {
    expect(() => degeler('const a = 1;')).toThrow('xterm.js a changé');
  });
});
