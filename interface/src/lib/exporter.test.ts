import { describe, expect, it } from 'vitest';
import { nomDeFichier, peutExporter } from './exporter';

describe('le nom du fichier exporté', () => {
  it('reprend le titre et ajoute .md', () => {
    expect(nomDeFichier('Mon plan de travail')).toBe('Mon plan de travail.md');
  });

  it('retire ce que Windows refuse dans un nom', () => {
    expect(nomDeFichier('a/b\\c:d*e?f"g<h>i|j')).toBe('a b c d e f g h i j.md');
  });

  it('ne laisse ni point ni espace à la fin, ni espaces en double', () => {
    expect(nomDeFichier('  fin...  ')).toBe('fin.md');
    expect(nomDeFichier('un    deux')).toBe('un deux.md');
  });

  it('propose un nom par défaut quand le titre est vide ou ne garde rien', () => {
    expect(nomDeFichier('')).toBe('conversation.md');
    expect(nomDeFichier('???')).toBe('conversation.md');
  });

  it('écarte les noms réservés de Windows', () => {
    expect(nomDeFichier('con')).toBe('_con.md');
    expect(nomDeFichier('LPT1')).toBe('_LPT1.md');
    expect(nomDeFichier('console')).toBe('console.md');
  });

  it('coupe un titre trop long', () => {
    const nom = nomDeFichier('x'.repeat(300));
    expect(nom.length).toBe(80 + '.md'.length);
  });
});

describe('« Exporter »', () => {
  it('se propose avec une demande, hors export en cours', () => {
    expect(peutExporter([{ role: 'user' }], false)).toBe(true);
    expect(peutExporter([{ role: 'user' }, { role: 'assistant' }], false)).toBe(true);
  });

  it('ne se propose pas sans demande ni pendant un export', () => {
    expect(peutExporter([], false)).toBe(false);
    expect(peutExporter([{ role: 'assistant' }], false)).toBe(false);
    expect(peutExporter([{ role: 'user' }], true)).toBe(false);
  });
});
