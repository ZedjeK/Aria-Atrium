import { describe, expect, it } from 'vitest';
import { bornerVitesse, choisirVoix, fragmenter, texteALire, voixLocalesFrancaises, type VoixSysteme } from './lecture';

describe('texteALire', () => {
  it('lit un paragraphe tel quel et ferme la phrase', () => {
    expect(texteALire('Bonjour, voici la réponse')).toBe('Bonjour, voici la réponse.');
  });

  it('retire les marques de gras, d’italique et de code en ligne', () => {
    expect(texteALire('Lance **PowerShell** puis `Get-Date` et *attends*.')).toBe('Lance PowerShell puis Get-Date et attends.');
  });

  it('annonce un bloc de code au lieu de le lire', () => {
    const source = 'Voici le script :\n\n```powershell\nGet-Date\nWrite-Host "x"\n```\n\nEt voilà.';
    expect(texteALire(source)).toBe('Voici le script :\nBloc de code.\nEt voilà.');
  });

  it('annonce un bloc de code resté ouvert pendant la réponse', () => {
    expect(texteALire('Voici :\n```js\nlet a = 1;')).toBe('Voici :\nBloc de code.');
  });

  it('lit un titre et une liste, une phrase par entrée', () => {
    const source = '## Étapes\n\n- Ouvre le dossier\n- Lance le script\n3. Vérifie le journal';
    expect(texteALire(source)).toBe('Étapes.\nOuvre le dossier.\nLance le script.\nVérifie le journal.');
  });

  it('annonce un tableau sans le lire', () => {
    const source = '| a | b |\n| --- | --- |\n| 1 | 2 |';
    expect(texteALire(source)).toBe('Tableau.');
  });

  it('lit une citation', () => {
    expect(texteALire('> Rappel : sauvegarde avant.')).toBe('Rappel : sauvegarde avant.');
  });

  it('garde le texte d’un lien et remplace une adresse nue par « lien »', () => {
    expect(texteALire('Voir [la doc](https://exemple.fr/doc) ou https://exemple.fr/autre pour la suite.')).toBe(
      'Voir la doc ou lien pour la suite.',
    );
  });

  it('ignore une image', () => {
    expect(texteALire('Avant ![capture](https://exemple.fr/c.png) après')).toBe('Avant après.');
  });

  it('retire les émojis', () => {
    expect(texteALire('C’est fait ✅ bravo 🎉')).toBe('C’est fait bravo.');
  });

  it('rend un texte vide pour une source vide ou faite de blancs', () => {
    expect(texteALire('')).toBe('');
    expect(texteALire('  \n\n  ')).toBe('');
  });

  it('ne coupe pas une phrase qui finit déjà par une ponctuation', () => {
    expect(texteALire('Vraiment ?')).toBe('Vraiment ?');
  });
});

describe('fragmenter', () => {
  it('coupe aux fins de phrase', () => {
    expect(fragmenter('Première phrase. Seconde phrase ! Et une question ?')).toEqual([
      'Première phrase.',
      'Seconde phrase !',
      'Et une question ?',
    ]);
  });

  it('ne coupe pas un nombre décimal ni une heure', () => {
    expect(fragmenter('Il pèse 3.5 Mo à 9h30.')).toEqual(['Il pèse 3.5 Mo à 9h30.']);
  });

  it('garde un texte sans ponctuation finale', () => {
    expect(fragmenter('Un texte sans point')).toEqual(['Un texte sans point']);
  });

  it('sépare les lignes', () => {
    expect(fragmenter('Titre.\nBloc de code.\nSuite.')).toEqual(['Titre.', 'Bloc de code.', 'Suite.']);
  });

  it('coupe une phrase trop longue à la virgule la plus proche de la limite', () => {
    const phrase = `${'mot '.repeat(20).trim()}, ${'autre '.repeat(20).trim()}.`;
    const morceaux = fragmenter(phrase, 100);
    expect(morceaux.length).toBeGreaterThan(1);
    expect(morceaux.every((m) => m.length <= 100)).toBe(true);
    expect(morceaux[0]?.endsWith(',')).toBe(true);
    expect(morceaux.join(' ').replace(/\s+/g, ' ')).toBe(phrase);
  });

  it('coupe un mot sans espace plus long que la limite', () => {
    const morceaux = fragmenter('x'.repeat(250), 100);
    expect(morceaux.map((m) => m.length)).toEqual([100, 100, 50]);
  });

  it('rend une liste vide pour un texte vide', () => {
    expect(fragmenter('')).toEqual([]);
    expect(fragmenter('  \n ')).toEqual([]);
  });
});

function voix(name: string, lang: string, localService: boolean): VoixSysteme {
  return { name, lang, localService };
}

describe('voix', () => {
  const liste = [
    voix('Microsoft Hortense - French (France)', 'fr-FR', true),
    voix('Microsoft Denise Online (Natural) - French (France)', 'fr-FR', false),
    voix('Microsoft Zira - English (United States)', 'en-US', true),
    voix('Microsoft Paul - French (France)', 'fr-FR', true),
    voix('Microsoft Claude - French (Canada)', 'fr-CA', true),
  ];

  it('ne garde que les voix françaises du poste, jamais une voix en ligne', () => {
    const noms = voixLocalesFrancaises(liste).map((v) => v.name);
    expect(noms).toEqual([
      'Microsoft Hortense - French (France)',
      'Microsoft Paul - French (France)',
      'Microsoft Claude - French (Canada)',
    ]);
  });

  it('reconnaît un code de langue écrit fr_FR', () => {
    expect(voixLocalesFrancaises([voix('V', 'fr_FR', true)])).toHaveLength(1);
  });

  it('choisit la voix demandée par son nom', () => {
    expect(choisirVoix(liste, 'Microsoft Paul - French (France)')?.name).toBe('Microsoft Paul - French (France)');
  });

  it('ne choisit jamais une voix en ligne, même demandée par son nom', () => {
    expect(choisirVoix(liste, 'Microsoft Denise Online (Natural) - French (France)')?.name).toBe(
      'Microsoft Hortense - French (France)',
    );
  });

  it('prend la première voix de France quand rien n’est demandé', () => {
    expect(choisirVoix(liste, '')?.name).toBe('Microsoft Hortense - French (France)');
    expect(choisirVoix([voix('Canadienne', 'fr-CA', true), voix('Française', 'fr-FR', true)], '')?.name).toBe('Française');
  });

  it('rend rien quand aucune voix française locale n’existe', () => {
    expect(choisirVoix([voix('Zira', 'en-US', true), voix('Denise', 'fr-FR', false)], '')).toBeUndefined();
    expect(choisirVoix([], '')).toBeUndefined();
  });
});

describe('bornerVitesse', () => {
  it('garde une vitesse permise', () => {
    expect(bornerVitesse(1)).toBe(1);
    expect(bornerVitesse(1.25)).toBe(1.25);
  });

  it('ramène une vitesse hors des bornes', () => {
    expect(bornerVitesse(0.1)).toBe(0.5);
    expect(bornerVitesse(9)).toBe(2);
  });

  it('rend la vitesse normale pour une valeur qui n’est pas un nombre', () => {
    expect(bornerVitesse(Number.NaN)).toBe(1);
    expect(bornerVitesse(Number.POSITIVE_INFINITY)).toBe(1);
  });
});
