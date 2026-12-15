import { describe, expect, it } from 'vitest';
import { jaugeContexte, OccupationsGardees, peutResumer, SEUIL_RESUME_POURCENT } from './contexte';

describe('la jauge du contexte', () => {
  it('ne dit rien de faux avant la première réponse', () => {
    const j = jaugeContexte(null, 65536);
    expect(j.niveau).toBe('inconnu');
    expect(j.part).toBe(0);
    expect(j.texte).toContain('pas encore mesuré');
  });

  it('ne divise pas par zéro quand la taille du contexte est inconnue', () => {
    expect(jaugeContexte(1200, 0).niveau).toBe('inconnu');
  });

  it('donne le chiffre et la part arrondie', () => {
    const j = jaugeContexte(1280, 65536);
    expect(j.niveau).toBe('normal');
    expect(j.texte.replace(/\s/g, ' ')).toBe('1 280 / 65 536 jetons, 2 %');
    expect(j.part).toBeCloseTo(1.95, 1);
  });

  it('dit « moins de 1 % » plutôt que 0 quand il y a quelque chose', () => {
    expect(jaugeContexte(100, 65536).texte).toContain('< 1 %');
    expect(jaugeContexte(0, 65536).texte).toContain('0 %');
  });

  it('prévient à 60 % et dit le résumé à 75 %, comme l\'agent', () => {
    expect(jaugeContexte(59, 100).niveau).toBe('normal');
    expect(jaugeContexte(60, 100).niveau).toBe('attention');
    expect(jaugeContexte(SEUIL_RESUME_POURCENT - 1, 100).niveau).toBe('attention');
    expect(jaugeContexte(SEUIL_RESUME_POURCENT, 100).niveau).toBe('resume');
  });

  it('borne la barre à 100 % quand le moteur dépasse le contexte annoncé', () => {
    const j = jaugeContexte(70000, 65536);
    expect(j.part).toBe(100);
    expect(j.texte).toContain('100 %');
  });
});

describe('les relevés gardés par conversation', () => {
  it('rend à chaque conversation son dernier relevé', () => {
    const gardees = new OccupationsGardees();
    gardees.retenir(1, 1280);
    gardees.retenir(2, 50000);
    gardees.retenir(1, 2000);
    expect(gardees.lire(1)).toBe(2000);
    expect(gardees.lire(2)).toBe(50000);
  });

  it('ne sait rien d\'une conversation jamais relevée ni de « aucune »', () => {
    const gardees = new OccupationsGardees();
    expect(gardees.lire(3)).toBeNull();
    expect(gardees.lire(null)).toBeNull();
  });

  it('oublie une conversation supprimée', () => {
    const gardees = new OccupationsGardees();
    gardees.retenir(1, 10);
    gardees.oublier(1);
    expect(gardees.lire(1)).toBeNull();
  });
});

describe('« Résumer maintenant »', () => {
  const demande = { role: 'user' };
  const reponse = { role: 'assistant' };
  const resume = { role: 'resume' };

  it('se propose dès qu\'il y a une demande et rien en cours', () => {
    expect(peutResumer([demande], false, false)).toBe(true);
    expect(peutResumer([demande, reponse], false, false)).toBe(true);
  });

  it('ne se propose pas sans demande', () => {
    expect(peutResumer([], false, false)).toBe(false);
    expect(peutResumer([reponse], false, false)).toBe(false);
  });

  it('ne se propose pas pendant une réponse ni pendant un résumé', () => {
    expect(peutResumer([demande, reponse], true, false)).toBe(false);
    expect(peutResumer([demande, reponse], false, true)).toBe(false);
  });

  it('ne se propose pas juste après un résumé, mais de nouveau après la suite', () => {
    expect(peutResumer([demande, reponse, resume], false, false)).toBe(false);
    expect(peutResumer([demande, reponse, resume, demande, reponse], false, false)).toBe(true);
  });
});
