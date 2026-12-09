import { describe, expect, it } from 'vitest';
import type { Message } from '../api';
import { derniereDemande, pendant } from './fil';

const m = (role: Message['role'], contenu: string): Message => ({ role, contenu, date: 0 });
const fil = [m('user', 'a'), m('assistant', 'b'), m('user', 'c'), m('assistant', 'd')];
const textes = (l: Message[]) => l.map((x) => x.contenu).join('');

describe('pendant', () => {
  it('ajoute une demande nouvelle à la suite', () => {
    const r = pendant(fil, 'nouveau', 'e');
    expect([textes(r.montres), r.ajouterDemande]).toEqual(['abcd', true]);
  });

  it('efface la réponse qu’on régénère, sans doubler la demande', () => {
    const r = pendant(fil, 'regenerer', 'c');
    expect([textes(r.montres), r.ajouterDemande]).toEqual(['abc', false]);
  });

  it('efface l’échange qu’on corrige, avant et après relecture', () => {
    expect(textes(pendant(fil, 'corriger', 'C').montres)).toBe('ab');
    const relu = pendant([m('user', 'a'), m('assistant', 'b'), m('user', 'C')], 'corriger', 'C');
    expect([textes(relu.montres), relu.ajouterDemande]).toEqual(['abC', false]);
  });
});

describe('pendant, une fois le fil relu', () => {
  it('le montre tel quel', () => {
    const r = pendant(fil, 'regenerer', 'c', true);
    expect([textes(r.montres), r.ajouterDemande]).toEqual(['abcd', false]);
  });
});

describe('derniereDemande', () => {
  it('la trouve, ou rien', () => {
    expect(derniereDemande(fil)).toEqual({ index: 2, contenu: 'c' });
    expect(derniereDemande([])).toBeNull();
  });
});
