import { beforeEach, describe, expect, it, vi } from 'vitest';
import { chargerModele, etatModele, listerModeles } from '../api';
import { charger, lireListe, modele, retenirListe } from './modele.svelte';

vi.mock('../api');
vi.mock('aria-interface', () => ({ messageErreur: (e: unknown) => String(e) }));

const ILLISIBLE = 'modeles.json est illisible, rien n’a été modifié';
const REFUS = 'mémoire insuffisante';

describe('les erreurs du modèle', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    modele.erreur = '';
    modele.erreurListe = '';
  });

  it('oublie une liste illisible dès qu’elle se relit', async () => {
    vi.mocked(listerModeles).mockRejectedValue(ILLISIBLE);
    await lireListe();
    expect(modele.erreurListe).toBe(ILLISIBLE);

    // « Réessayer », dans les Réglages, relit la liste lui-même puis la retient ici.
    retenirListe([]);
    expect(modele.erreurListe).toBe('');
  });

  it('garde l’échec d’un chargement quand la liste se relit', async () => {
    vi.mocked(chargerModele).mockRejectedValue(REFUS);
    vi.mocked(etatModele).mockResolvedValue(null);
    await charger('C:\\Modeles\\un.gguf');

    retenirListe([]);
    expect(modele.erreur).toBe(REFUS);
  });
});
