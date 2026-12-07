import { describe, expect, it } from 'vitest';
import type { Appel, Message } from '../api';
import { dernierPlan, nomDossier, resumeAppel } from './agent';

const appel = (nom: string, args: object, extra: Partial<Appel> = {}): Appel => ({
  id: 'x',
  nom,
  arguments: JSON.stringify(args),
  resultat: 'ok',
  refuse: false,
  ...extra,
});

describe('resumeAppel', () => {
  it('dit le geste, son objet, un refus ou un échec', () => {
    expect(resumeAppel(appel('lire_fichier', { chemin: 'a.txt' }))).toBe('A lu a.txt');
    expect(resumeAppel(appel('ecrire_fichier', { chemin: 'a' }, { refuse: true }))).toBe('Voulait écrire a (refusé)');
    expect(resumeAppel(appel('lister_dossier', {}, { resultat: 'Erreur : x' }))).toBe('A listé le dossier (échec)');
    expect(resumeAppel({ ...appel('lire_fichier', {}), arguments: '{coupé' })).toBe('A lu le dossier');
    expect(resumeAppel(appel('executer_commande', { commande: 'Get-Date\nGet-Host' }))).toBe('A lancé Get-Date');
  });
});

describe('dernierPlan', () => {
  it('prend le dernier plan noté, sans les étapes vides', () => {
    const messages: Message[] = [
      { role: 'assistant', contenu: '', date: 0, appels: [appel('noter_plan', { etapes: [{ texte: 'vieux' }] })] },
      {
        role: 'assistant',
        contenu: '',
        date: 1,
        appels: [appel('noter_plan', { etapes: [{ texte: 'a', fait: true }, { texte: '' }, { texte: 'b' }] })],
      },
    ];
    expect(dernierPlan(messages)).toEqual([
      { texte: 'a', fait: true },
      { texte: 'b', fait: false },
    ]);
    expect(dernierPlan([])).toEqual([]);
  });
});

describe('les gestes dans le Linux', () => {
  it('disent quand le réseau est demandé', () => {
    expect(resumeAppel(appel('linux_commande', { commande: 'pytest -q' }))).toBe('A lancé dans Linux : pytest -q');
    expect(resumeAppel(appel('linux_commande', { commande: 'pip install x', reseau: true }))).toBe(
      'A lancé dans Linux avec le réseau : pip install x',
    );
    expect(resumeAppel(appel('linux_deposer', { chemin: 'a.py' }))).toBe('A copié a.py dans Linux');
  });
});

describe('les gestes sur le web', () => {
  it('montrent la requête et la page', () => {
    expect(resumeAppel(appel('chercher_web', { requete: 'debian trixie' }))).toBe(
      'A cherché sur le web « debian trixie »',
    );
    expect(resumeAppel(appel('lire_page', { adresse: 'https://debian.org' }))).toBe('A lu la page https://debian.org');
  });
});

describe('nomDossier', () => {
  it('garde le dernier nom', () => {
    expect(nomDossier('C:\\Projets\\homelab\\')).toBe('homelab');
  });
});
