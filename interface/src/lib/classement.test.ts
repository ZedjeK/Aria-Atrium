import { describe, expect, it } from 'vitest';
import type { Conversation } from '../api';
import { aMontrer, deposer, grouper, sections } from './classement';

const conversation = (id: number, extra: Partial<Conversation> = {}): Conversation => ({
  id,
  titre: `Conversation ${id}`,
  section: null,
  epinglee: false,
  archivee: false,
  creee: id,
  dossier: null,
  sansDemander: false,
  livrer: false,
  verification: null,
  planDAbord: false, privee: false,
  ...extra,
});

describe('grouper', () => {
  it('range les épinglées, les sections, le reste puis les archives', () => {
    const liste = [
      conversation(1, { section: 'Homelab' }),
      conversation(2, { section: 'Aria' }),
      conversation(3, { epinglee: true, section: 'Homelab' }),
      conversation(4),
      conversation(5, { archivee: true, epinglee: true }),
    ];
    expect(grouper(liste, '').map((g) => [g.titre, g.conversations.map((c) => c.id)])).toEqual([
      ['Épinglées', [3]],
      ['Aria', [2]],
      ['Homelab', [1]],
      ['Sans section', [4]],
      ['Archivées', [5]],
    ]);
  });

  it('montre la plus récente d’abord', () => {
    expect(grouper([conversation(1), conversation(2)], '')[0]?.conversations.map((c) => c.id)).toEqual([2, 1]);
  });

  it('cherche sans tenir compte de la casse ni des accents', () => {
    const liste = [conversation(1, { titre: 'Réseau du salon' }), conversation(2, { titre: 'Peinture' })];
    expect(grouper(liste, ' RESEAU ').flatMap((g) => g.conversations.map((c) => c.id))).toEqual([1]);
  });

  it('garde à part une section nommée comme une autre partie', () => {
    const liste = [conversation(1, { section: 'Archivées' }), conversation(2, { archivee: true })];
    expect(grouper(liste, '').map((g) => g.cle)).toEqual(['section:Archivées', 'archivees']);
  });
});

describe('sections', () => {
  it('les donne une fois chacune, dans l’ordre', () => {
    const liste = [
      conversation(1, { section: 'Zèbre' }),
      conversation(2, { section: 'Été' }),
      conversation(3, { section: 'Zèbre' }),
    ];
    expect(sections(liste)).toEqual(['Été', 'Zèbre']);
  });
});

describe('aMontrer', () => {
  it('garde la conversation choisie, même archivée', () => {
    expect(aMontrer([conversation(1, { archivee: true }), conversation(2)], 1)?.id).toBe(1);
  });

  it('prend sinon la première hors archives, ou rien', () => {
    expect(aMontrer([conversation(1), conversation(2, { archivee: true })], 9)?.id).toBe(1);
    expect(aMontrer([conversation(2, { archivee: true })], null)).toBeNull();
  });
});

describe('le glisser', () => {
  const c: Conversation = {
    id: 1,
    titre: 't',
    section: null,
    epinglee: true,
    archivee: true,
    creee: 1,
    dossier: null,
    sansDemander: false,
    livrer: false,
    verification: null,
    planDAbord: false, privee: false,
  };
  it('sort des archives et des épinglées avant de ranger', () => {
    expect(deposer(c, 'section:Maison')).toEqual([
      { action: 'archiver', valeur: false },
      { action: 'epingler', valeur: false },
      { action: 'ranger', section: 'Maison' },
    ]);
    expect(deposer({ ...c, epinglee: false, archivee: false }, 'sans')).toEqual([]);
    expect(deposer(c, 'archivees')).toEqual([]);
  });
});

describe('les sections vides', () => {
  it('restent montrées, sauf pendant une recherche', () => {
    expect(grouper([], '', ['Maison']).map((g) => g.titre)).toEqual(['Maison']);
    expect(grouper([], 'x', ['Maison'])).toEqual([]);
    expect(grouper([], '', [], true).map((g) => g.cle)).toEqual(['epinglees', 'sans', 'archivees']);
    expect(grouper([], '', ['Maison'], true).map((g) => g.cle)).toEqual(['section:Maison', 'epinglees', 'sans', 'archivees']);
  });
});
