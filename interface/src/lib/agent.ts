// Ce que l'écran dit des gestes de l'agent, et le plan qu'il a noté.
import type { Appel, Message } from '../api';

export interface Etape {
  texte: string;
  fait: boolean;
}

function lire(arguments_: string): Record<string, unknown> {
  try {
    const valeur: unknown = JSON.parse(arguments_);
    return typeof valeur === 'object' && valeur !== null ? (valeur as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

const texte = (valeur: unknown) => (typeof valeur === 'string' ? valeur : '');

/** Une ligne par geste : ce qu'il a fait, sur quoi. */
export function resumeAppel(appel: Appel): string {
  const a = lire(appel.arguments);
  const chemin = texte(a['chemin']) || 'le dossier';
  const commande = texte(a['commande']).split('\n')[0]?.slice(0, 80);
  const lancer = appel.refuse ? 'Voulait lancer' : 'A lancé';
  const gestes: Record<string, string> = {
    lister_dossier: `A listé ${chemin}`,
    lire_fichier: `A lu ${chemin}`,
    chercher: `A cherché « ${texte(a['texte'])} »`,
    ecrire_fichier: `${appel.refuse ? 'Voulait écrire' : 'A écrit'} ${chemin}`,
    modifier_fichier: `${appel.refuse ? 'Voulait modifier' : 'A modifié'} ${chemin}`,
    noter_plan: 'A mis à jour le plan',
    executer_commande: `${lancer} ${commande}`,
    linux_commande: `${lancer} dans Linux${a['reseau'] === true ? ' avec le réseau' : ''} : ${commande}`,
    chercher_web: `${appel.refuse ? 'Voulait chercher' : 'A cherché'} sur le web « ${texte(a['requete'])} »`,
    lire_page: `${appel.refuse ? 'Voulait lire' : 'A lu'} la page ${texte(a['adresse']).slice(0, 80)}`,
    charger_competence: `A chargé la compétence /${texte(a['nom']).replace(/^\//, '')}`,
    creer_artefact: `A fabriqué l'artefact « ${texte(a['titre'])} »`,
    poser_question: `T’a demandé : ${texte(a['question'])}`,
    git_etat: 'A regardé l’état du dépôt',
    git_branche: `A créé la branche ${texte(a['nom'])}`,
    git_commit: `A commité « ${texte(a['message']).split('\n')[0]?.slice(0, 80)} »`,
    github_pr: `A ouvert la demande de fusion « ${texte(a['titre'])} »`,
    github_ci: 'A attendu les vérifications',
    github_fusionner: 'A fusionné la demande',
    linux_deposer: `A copié ${chemin} dans Linux`,
    linux_rapporter: `${appel.refuse ? 'Voulait rapporter' : 'A rapporté'} ${chemin} de Linux`,
  };
  const geste = gestes[appel.nom] ?? `Outil inconnu : ${appel.nom}`;
  if (appel.refuse) return `${geste} (refusé)`;
  return appel.resultat.startsWith('Erreur') ? `${geste} (échec)` : geste;
}

/** Le dernier plan noté dans la conversation. */
export function dernierPlan(messages: readonly Message[]): Etape[] {
  for (let i = messages.length - 1; i >= 0; i--) {
    const appels = messages[i]?.appels ?? [];
    for (let j = appels.length - 1; j >= 0; j--) {
      const appel = appels[j];
      if (appel?.nom !== 'noter_plan') continue;
      const etapes = lire(appel.arguments)['etapes'];
      if (!Array.isArray(etapes)) continue;
      return etapes.flatMap((e: unknown) => {
        const etape = (typeof e === 'object' && e !== null ? e : {}) as Record<string, unknown>;
        const t = texte(etape['texte']);
        return t ? [{ texte: t, fait: etape['fait'] === true }] : [];
      });
    }
  }
  return [];
}

/** Le nom d'un dossier, pour une étiquette courte. */
export function nomDossier(chemin: string): string {
  return chemin.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || chemin;
}
