import { describe, expect, it, vi } from 'vitest';
import { evenementDeLAccord, prevenir, texteNotification, type Evenement } from './notifications';

const EVENEMENTS: Evenement[] = ['fini', 'accord', 'question', 'erreur'];

describe('les mots des notifications', () => {
  it('tiennent dans les limites du socle (80 caractères le titre, 300 le texte)', () => {
    for (const e of EVENEMENTS) {
      const { titre, texte } = texteNotification(e);
      expect(titre.length).toBeGreaterThan(0);
      expect(titre.length).toBeLessThanOrEqual(80);
      expect(texte.length).toBeGreaterThan(0);
      expect(texte.length).toBeLessThanOrEqual(300);
    }
  });

  it('sont différents d\'un événement à l\'autre', () => {
    const titres = new Set(EVENEMENTS.map((e) => texteNotification(e).titre));
    expect(titres.size).toBe(EVENEMENTS.length);
  });

  it('distinguent une question d\'un accord', () => {
    expect(evenementDeLAccord('question')).toBe('question');
    expect(evenementDeLAccord('ecriture')).toBe('accord');
    expect(evenementDeLAccord('powershell')).toBe('accord');
  });
});

describe('prévenir', () => {
  it('montre la notification, puis ramène la conversation quand elle est vraiment montrée', async () => {
    const montrer = vi.fn().mockResolvedValue(true);
    const ramener = vi.fn();
    await prevenir('fini', 7, montrer, ramener);
    expect(montrer).toHaveBeenCalledWith('Réponse prête', 'Le modèle a fini de répondre.');
    expect(ramener).toHaveBeenCalledWith(7);
  });

  it('ne change pas de conversation quand rien n\'est montré (fenêtre devant, réglage décoché)', async () => {
    const ramener = vi.fn();
    await prevenir('accord', 7, vi.fn().mockResolvedValue(false), ramener);
    expect(ramener).not.toHaveBeenCalled();
  });

  it('laisse passer une notification ratée sans rien casser', async () => {
    const ramener = vi.fn();
    await expect(prevenir('erreur', 7, vi.fn().mockRejectedValue(new Error('refusé')), ramener)).resolves.toBeUndefined();
    expect(ramener).not.toHaveBeenCalled();
  });
});
