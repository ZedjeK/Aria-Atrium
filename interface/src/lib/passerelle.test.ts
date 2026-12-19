import { describe, expect, it } from 'vitest';
import { PORT_D_OFFICE, PORT_DU_MOTEUR, exemples, portPermis } from './passerelle';

describe('portPermis', () => {
  it('accepte un port ordinaire', () => {
    expect(portPermis('8720')).toBe(8720);
    expect(portPermis(' 11434 ')).toBe(11434);
    expect(portPermis('1024')).toBe(1024);
    expect(portPermis('65535')).toBe(65535);
  });

  it('refuse un port réservé, trop grand, celui du moteur, ou qui n\'est pas un nombre', () => {
    for (const v of ['', 'abc', '80', '1023', '65536', '0', '-1', '12.5', '1e3', '99999999', String(PORT_DU_MOTEUR)]) {
      expect(portPermis(v), v).toBeNull();
    }
  });

  it('le port d\'office est permis', () => {
    expect(portPermis(String(PORT_D_OFFICE))).toBe(PORT_D_OFFICE);
  });
});

describe('exemples', () => {
  it('donne Claude Code, les deux kits et un essai à la main, avec l\'adresse et le jeton', () => {
    const e = exemples('http://127.0.0.1:8720', 'atrium-abc');
    expect(e.map((x) => x.titre)).toEqual([
      'Claude Code',
      'Kit Anthropic (Python)',
      'Kit OpenAI (Python) et la plupart des éditeurs',
      'Un essai à la main (curl)',
    ]);
    expect(e[0]?.texte).toContain('ANTHROPIC_BASE_URL = "http://127.0.0.1:8720"');
    expect(e[0]?.texte).toContain('ANTHROPIC_AUTH_TOKEN = "atrium-abc"');
    expect(e[2]?.texte).toContain('OPENAI_BASE_URL = "http://127.0.0.1:8720/v1"');
    expect(e[3]?.texte).toContain('Authorization: Bearer atrium-abc');
  });

  it('l\'adresse d\'Anthropic n\'a pas de /v1 et celle d\'OpenAI en a un', () => {
    const e = exemples('http://127.0.0.1:8720', 'j');
    expect(e[0]?.texte).not.toContain('/v1');
    expect(e[1]?.texte).not.toContain('/v1');
    expect(e[2]?.texte).toContain('/v1');
  });
});
