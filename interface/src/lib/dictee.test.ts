import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  DUREE_MAX_S,
  DelaiDepasse,
  TAUX,
  assembler,
  avecDelai,
  duree,
  enOctets,
  inserer,
  messageMicro,
  secondes,
} from './dictee';

describe('assembler', () => {
  it('met les morceaux bout à bout, dans l’ordre', () => {
    const son = assembler([Float32Array.of(0.1, 0.2), Float32Array.of(), Float32Array.of(0.3)]);
    expect(Array.from(son)).toEqual([Float32Array.of(0.1)[0], Float32Array.of(0.2)[0], Float32Array.of(0.3)[0]]);
  });

  it('rend un son vide quand rien n’a été capté', () => {
    expect(assembler([]).length).toBe(0);
  });
});

describe('secondes et duree', () => {
  it('compte les secondes d’après le taux du modèle', () => {
    expect(secondes(new Float32Array(TAUX * 3))).toBe(3);
  });

  it('écrit minutes et secondes', () => {
    expect(duree(0)).toBe('0:00');
    expect(duree(7.9)).toBe('0:07');
    expect(duree(65)).toBe('1:05');
    expect(duree(DUREE_MAX_S)).toBe('2:00');
    expect(duree(-3)).toBe('0:00');
  });
});

describe('enOctets', () => {
  it('écrit chaque échantillon sur quatre octets, petit-boutiste', () => {
    const octets = enOctets(Float32Array.of(1, -0.5));
    expect(octets.length).toBe(8);
    // 1,0 en f32 : 0x3F800000 ; -0,5 : 0xBF000000 ; petit-boutiste, l'octet de poids faible d'abord.
    expect(Array.from(octets)).toEqual([0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0xbf]);
  });

  it('rend le son d’origine quand l’appli le relit', () => {
    const son = Float32Array.of(0.25, -0.75, 0);
    const octets = enOctets(son);
    const vue = new DataView(octets.buffer);
    expect([0, 1, 2].map((i) => vue.getFloat32(i * 4, true))).toEqual(Array.from(son));
  });
});

describe('inserer', () => {
  it('pose le texte tel quel dans une saisie vide', () => {
    expect(inserer('', 'Bonjour.')).toBe('Bonjour.');
  });

  it('met une espace entre ce qui est écrit et ce qui est dicté', () => {
    expect(inserer('Écris un script', 'qui sauvegarde mes documents.')).toBe(
      'Écris un script qui sauvegarde mes documents.',
    );
  });

  it('n’ajoute pas une deuxième espace ni un saut de ligne de trop', () => {
    expect(inserer('Bonjour ', 'toi.')).toBe('Bonjour toi.');
    expect(inserer('Bonjour\n', 'toi.')).toBe('Bonjour\ntoi.');
  });

  it('ne change rien quand rien n’a été entendu', () => {
    expect(inserer('Bonjour', '')).toBe('Bonjour');
    expect(inserer('Bonjour', '   ')).toBe('Bonjour');
  });

  it('retire les espaces autour du texte dicté', () => {
    expect(inserer('A', '  b  ')).toBe('A b');
  });
});

describe('messageMicro', () => {
  it('dit quoi faire quand Windows refuse le micro', () => {
    expect(messageMicro(new DOMException('x', 'NotAllowedError'))).toContain('paramètres de Windows');
  });

  it('dit qu’il n’y a pas de micro', () => {
    expect(messageMicro(new DOMException('x', 'NotFoundError'))).toContain('Aucun micro');
  });

  it('dit que le micro est pris', () => {
    expect(messageMicro(new DOMException('x', 'NotReadableError'))).toContain('pris par un autre programme');
  });

  it('rend le message d’une autre erreur, sans le cacher', () => {
    expect(messageMicro(new Error('le moteur est arrêté'))).toBe('le moteur est arrêté');
    expect(messageMicro('texte')).toBe('texte');
  });
});

describe('avecDelai', () => {
  afterEach(() => vi.useRealTimers());

  it('rend la valeur quand elle vient à temps', async () => {
    vi.useFakeTimers();
    await expect(avecDelai(Promise.resolve(3), 1000)).resolves.toBe(3);
  });

  it('abandonne passé le délai, sans attendre ce qui viendrait plus tard', async () => {
    vi.useFakeTimers();
    const lent = new Promise<number>(() => undefined);
    const attendu = expect(avecDelai(lent, 1000)).rejects.toBeInstanceOf(DelaiDepasse);
    await vi.advanceTimersByTimeAsync(1001);
    await attendu;
  });

  it('rend l’erreur de la promesse, pas celle du délai', async () => {
    vi.useFakeTimers();
    await expect(avecDelai(Promise.reject(new Error('refusé')), 1000)).rejects.toThrow('refusé');
  });

  it('ne laisse pas de minuterie derrière une réponse à temps', async () => {
    vi.useFakeTimers();
    await avecDelai(Promise.resolve(1), 1000);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('dit quoi faire quand la personne n’a pas répondu à la demande d’autorisation', () => {
    expect(messageMicro(new DelaiDepasse('x'))).toContain('demande d’autorisation'.replace('’', "'"));
  });

  it('parle de la demande d’Atrium quand le micro est refusé', () => {
    expect(messageMicro(new DOMException('x', 'NotAllowedError'))).toContain('« Autoriser »');
  });
});
