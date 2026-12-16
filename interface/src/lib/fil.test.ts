import { describe, expect, it } from 'vitest';
import type { Message } from '../api';
import { avisRembobinage, demandeAvant, derniereDemande, ecritDesFichiers, finDeTour, pendant } from './fil';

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

describe('une demande plus ancienne', () => {
  it('régénérer efface tout ce qui suit elle', () => {
    const r = pendant(fil, 'regenerer', 'a', false, 0);
    expect([textes(r.montres), r.ajouterDemande]).toEqual(['a', false]);
  });

  it('corriger efface elle et la suite', () => {
    const r = pendant(fil, 'corriger', 'A', false, 0);
    expect([textes(r.montres), r.ajouterDemande]).toEqual(['', true]);
  });
});

describe('les gestes d’une réponse', () => {
  const outils = [m('user', 'a'), m('assistant', 'b'), m('assistant', 'c'), m('user', 'd'), m('assistant', 'e')];

  it('« Régénérer » ne va qu’au dernier message de chaque tour', () => {
    expect(outils.map((_, i) => finDeTour(outils, i))).toEqual([false, false, true, false, true]);
  });

  it('retrouve la question d’une réponse', () => {
    expect([demandeAvant(outils, 2), demandeAvant(outils, 4), demandeAvant([m('resume', 'r')], 0)]).toEqual([
      0, 3, undefined,
    ]);
  });
});

describe('derniereDemande', () => {
  it('la trouve, ou rien', () => {
    expect(derniereDemande(fil)).toEqual({ index: 2, contenu: 'c' });
    expect(derniereDemande([])).toBeNull();
  });
});

describe('rembobiner les fichiers', () => {
  const demande = { role: 'user' as const, contenu: 'écris', date: 1 };
  const ecriture = { id: '1', nom: 'ecrire_fichier', arguments: '{}', resultat: 'écrit', refuse: false, modification: 3 };
  const lecture = { id: '2', nom: 'lire_fichier', arguments: '{}', resultat: 'lu', refuse: false };
  const reponse = (appels: unknown[]) => ({ role: 'assistant' as const, contenu: 'fait', date: 2, appels: appels as never });

  it('voit une écriture faite depuis la demande, même par un agent', () => {
    expect(ecritDesFichiers([demande, reponse([ecriture])], 0)).toBe(true);
    expect(ecritDesFichiers([demande, reponse([{ ...lecture, sous: [ecriture] }])], 0)).toBe(true);
  });

  it('ne voit rien quand rien n\'a été écrit, ou avant la demande choisie', () => {
    expect(ecritDesFichiers([demande, reponse([lecture])], 0)).toBe(false);
    expect(ecritDesFichiers([demande, reponse([ecriture]), demande, reponse([lecture])], 2)).toBe(false);
    expect(ecritDesFichiers([], 0)).toBe(false);
  });

  it('dit ce qui a été défait et ce qui est resté', () => {
    expect(avisRembobinage(0, [])).toBe('');
    expect(avisRembobinage(1, [])).toBe('1 écriture défaite.');
    expect(avisRembobinage(3, ['a.txt'])).toBe('3 écritures défaites. Laissé tel quel, modifié depuis : a.txt.');
    expect(avisRembobinage(0, ['a.txt', 'b.txt'])).toBe('Laissés tels quels, modifiés depuis : a.txt, b.txt.');
  });
});
