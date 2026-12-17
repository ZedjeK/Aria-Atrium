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
    lancer_en_fond: `${lancer} en arrière-plan : ${commande}`,
    lire_fond: `A regardé la tâche n° ${String(a['numero'] ?? '?')}`,
    arreter_fond: `A arrêté la tâche n° ${String(a['numero'] ?? '?')}`,
    linux_commande: `${lancer} dans Linux${a['reseau'] === true ? ' avec le réseau' : ''} : ${commande}`,
    navigateur_ouvrir: `${appel.refuse ? 'Voulait ouvrir' : 'A ouvert'} ${texte(a['adresse']).slice(0, 80)} dans le navigateur`,
    navigateur_lire: 'A relu la page du navigateur',
    navigateur_cliquer: `${appel.refuse ? 'Voulait cliquer' : 'A cliqué'} sur l’élément ${String(a['element'] ?? '?')}`,
    navigateur_saisir: `${appel.refuse ? 'Voulait écrire' : 'A écrit'} « ${texte(a['texte']).slice(0, 60)} » dans la page`,
    navigateur_choisir: `${appel.refuse ? 'Voulait choisir' : 'A choisi'} « ${texte(a['option'])} » dans la page`,
    navigateur_attendre: `T’a passé la main : ${texte(a['raison'])}`,
    chercher_web: `${appel.refuse ? 'Voulait chercher' : 'A cherché'} sur le web « ${texte(a['requete'])} »`,
    lire_page: `${appel.refuse ? 'Voulait lire' : 'A lu'} la page ${texte(a['adresse']).slice(0, 80)}`,
    charger_competence: `A chargé la compétence /${texte(a['nom']).replace(/^\//, '')}`,
    creer_competence: `A proposé la compétence /${texte(a['nom']).replace(/^\//, '')}`,
    charger_connecteur: `A chargé le connecteur ${texte(a['nom'])}`,
    retenir: `${appel.refuse ? 'Voulait retenir' : 'A retenu'} « ${texte(a['texte']).slice(0, 80)} »`,
    oublier: `${appel.refuse ? 'Voulait oublier' : 'A oublié'} un souvenir`,
    chercher_souvenirs: 'A cherché dans ses souvenirs',
    creer_artefact: `A fabriqué l'artefact « ${texte(a['titre'])} »`,
    poser_question: `T’a demandé : ${texte(a['question'])}`,
    lancer_agent: `A confié une mission à l’agent ${texte(a['agent'])}`,
    git_etat: 'A regardé l’état du dépôt',
    git_branche: `A créé la branche ${texte(a['nom'])}`,
    git_commit: `A commité « ${texte(a['message']).split('\n')[0]?.slice(0, 80)} »`,
    github_pr: `A ouvert la demande de fusion « ${texte(a['titre'])} »`,
    github_ci: 'A attendu les vérifications',
    github_fusionner: 'A fusionné la demande',
    linux_deposer: `A copié ${chemin} dans Linux`,
    linux_rapporter: `${appel.refuse ? 'Voulait rapporter' : 'A rapporté'} ${chemin} de Linux`,
  };
  const [, serveur, outil] = /^mcp__(.+?)__(.+)$/.exec(appel.nom) ?? [];
  const exterieur = serveur ? `${appel.refuse ? 'Voulait appeler' : 'A appelé'} ${outil} (${serveur})` : undefined;
  const geste = gestes[appel.nom] ?? exterieur ?? `Outil inconnu : ${appel.nom}`;
  if (appel.refuse) return `${geste} (refusé)`;
  return appel.resultat.startsWith('Erreur') ? `${geste} (échec)` : geste;
}

/** Un agent que l'assistant a appelé. */
export interface AgentAppele {
  id: string;
  agent: string;
  mission: string;
  rapport: string;
  echec: boolean;
  gestes: number;
}

export function missionDe(appel: Appel): AgentAppele {
  const a = lire(appel.arguments);
  return {
    id: appel.id,
    agent: texte(a['agent']),
    mission: texte(a['mission']),
    rapport: appel.resultat.replace(/^Rapport de l'agent [a-z]+ :\n/, ''),
    echec: appel.resultat.startsWith('Erreur'),
    gestes: appel.sous?.length ?? 0,
  };
}

/** Seulement ceux de cette conversation, dans l'ordre des appels. */
export const agentsAppeles = (messages: readonly Message[]): AgentAppele[] =>
  messages.flatMap((m) => (m.appels ?? []).filter((a) => a.nom === 'lancer_agent').map(missionDe));

/** Un agent au travail. */
export interface AgentEnCours {
  agent: string;
  outil: string;
  sujet: string;
  gestes: number;
  fini: boolean;
}

/** Range un signe de vie d'un agent. */
export function suivreAgent(enCours: AgentEnCours[], agent: string, outil: string, sujet: string): void {
  if (outil === '') {
    enCours.push({ agent, outil, sujet, gestes: 0, fini: false });
    return;
  }
  const lui = enCours.find((a) => a.agent === agent && !a.fini);
  if (!lui) return;
  if (outil === 'fini') lui.fini = true;
  else Object.assign(lui, { outil, sujet, gestes: lui.gestes + 1 });
}

const VERBES: Record<string, string> = {
  lister_dossier: 'liste',
  lire_fichier: 'lit',
  chercher: 'cherche',
  noter_plan: 'note son plan',
  ecrire_fichier: 'écrit',
  modifier_fichier: 'modifie',
  linux_commande: 'lance dans Linux',
  linux_deposer: 'copie dans Linux',
  linux_rapporter: 'rapporte de Linux',
  chercher_web: 'cherche sur le web',
  lire_page: 'lit la page',
  charger_competence: 'charge la compétence',
  creer_competence: 'rédige une compétence',
  charger_connecteur: 'charge le connecteur',
  git_etat: 'regarde le dépôt',
  git_branche: 'crée la branche',
  git_commit: 'commite',
  github_pr: 'ouvre la demande de fusion',
  github_ci: 'attend les vérifications',
  github_fusionner: 'fusionne',
};

export function gesteEnCours(agent: AgentEnCours): string {
  if (agent.fini) return 'a rendu son rapport';
  if (agent.outil === '') return 'commence';
  return `${VERBES[agent.outil] ?? agent.outil} ${agent.sujet}`.trim();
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

/** Les mots envoyés quand l'utilisateur valide un plan : le mode s'éteint, le modèle agit. */
export const PLAN_VALIDE = 'Plan validé : exécute-le, étape par étape, et note ton avancement.';

/** « Valider » et « Refuser » se proposent quand un plan est noté en « Plan d'abord » et que rien n'est en cours. */
export function planAValider(planDAbord: boolean, etapes: number, enCours: boolean): boolean {
  return planDAbord && etapes > 0 && !enCours;
}

/** Le nom d'un dossier, pour une étiquette courte. */
export function nomDossier(chemin: string): string {
  return chemin.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || chemin;
}
