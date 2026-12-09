import { describe, expect, it } from 'vitest';
import type { Competence } from '../api';
import { propositions } from './competences';

const c = (nom: string, active = true): Competence => ({ nom, description: '', corps: '', livree: false, active });
const liste = [c('redaction'), c('revue-code'), c('secrete', false)];
const noms = (saisie: string) => propositions(saisie, liste).map((x) => x.nom);

describe('le menu « / »', () => {
  it('propose les actives qui commencent ainsi', () => {
    expect(noms('/')).toEqual(['redaction', 'revue-code']);
    expect(noms('/rev')).toEqual(['revue-code']);
  });
  it('se tait hors d’un début de nom', () => {
    expect(noms('/redaction')).toEqual([]);
    expect(noms('/redaction un mail')).toEqual([]);
    expect(noms('bonjour /')).toEqual([]);
    expect(noms('')).toEqual([]);
  });
});
