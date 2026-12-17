//! Ce qu'un agent a le droit de faire pour une demande : son profil, croisé avec ce que le PC et le dossier de travail
//! permettent. La liste des outils donnée au modèle et l'exécution de ses appels lisent la même règle.

use super::equipe::{AGENTS, Famille, Profil};

/// Ce que le PC et la conversation permettent, quel que soit l'agent.
#[derive(Debug, Clone, Copy, Default)]
pub struct Possible {
    pub dossier: bool,
    pub linux: bool,
    pub web: bool,
    pub artefacts: bool,
    pub competences: bool,
    /// Le dossier est un dépôt GitHub, et « Livrer sur GitHub » est coché.
    pub github: bool,
    /// « Écrire sans demander » est coché pour ce dossier.
    pub sans_demander: bool,
    /// Des extensions actives offrent des outils.
    pub extensions: bool,
    /// « Proposer le navigateur au modèle » est coché.
    pub navigateur: bool,
    /// Une nouvelle compétence peut être proposée à l'utilisateur.
    pub creation: bool,
    /// « Plan d'abord » : rien ne s'écrit ni ne s'exécute tant que le plan n'est pas validé.
    pub plan_d_abord: bool,
    /// Les souvenirs sont allumés, et la conversation n'est pas privée.
    pub souvenirs: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Droits {
    /// Lire et chercher dans le dossier de travail.
    pub dossier: bool,
    pub ecrire: bool,
    /// Proposer des commandes PowerShell (toujours acceptées une à une).
    pub commandes: bool,
    pub linux: bool,
    pub web: bool,
    pub artefacts: bool,
    pub competences: bool,
    pub memoire: bool,
    /// Les outils git et GitHub, sur le dépôt du dossier de travail.
    pub github: bool,
    /// Les écritures partent sans accord ; la copie et l'annulation restent.
    pub sans_accord: bool,
    /// L'assistant principal : questions à l'utilisateur et appel des agents.
    pub principal: bool,
    /// Les outils des serveurs branchés par l'utilisateur ; les agents n'y ont pas accès.
    pub extensions: bool,
    /// Le navigateur piloté ; les agents n'y ont pas accès.
    pub navigateur: bool,
    /// Proposer une nouvelle compétence ; les agents ne le peuvent pas.
    pub creation: bool,
    /// L'assistant principal prépare un plan à valider : il peut le noter même sans dossier.
    pub plan: bool,
    /// Lire et écrire ce que l'appli se rappelle de l'utilisateur ; les agents ne le peuvent pas.
    pub souvenirs: bool,
}

impl Droits {
    pub fn accorder(profil: &Profil, possible: Possible) -> Self {
        let a = |famille: Famille| profil.outils.contains(&famille);
        let dossier = possible.dossier && a(Famille::Fichiers);
        // En « Plan d'abord », seuls la lecture et la recherche : ni écriture, ni commande, ni rien qui agisse.
        let libre = !possible.plan_d_abord;
        let ecrire = dossier && profil.ecrit && libre;
        Self {
            dossier,
            ecrire,
            commandes: ecrire && a(Famille::Powershell),
            linux: dossier && possible.linux && a(Famille::Linux) && libre,
            web: possible.web && a(Famille::Web),
            artefacts: possible.artefacts && a(Famille::Artefacts) && libre,
            competences: possible.competences && a(Famille::Competences),
            memoire: dossier && a(Famille::Memoire),
            github: dossier && possible.github && a(Famille::Github),
            sans_accord: ecrire && possible.sans_demander,
            principal: profil.principal,
            extensions: profil.principal && possible.extensions && libre,
            navigateur: profil.principal && possible.navigateur && libre,
            creation: profil.principal && possible.creation && libre,
            plan: profil.principal && possible.plan_d_abord,
            souvenirs: profil.principal && possible.souvenirs,
        }
    }

    /// Un outil est-il permis ? Un nom inconnu ne l'est pas.
    pub fn permet(&self, outil: &str) -> bool {
        match outil {
            "lister_dossier" | "lire_fichier" | "chercher" => self.dossier,
            "noter_plan" => self.dossier || self.plan,
            "ecrire_fichier" | "modifier_fichier" => self.ecrire,
            "executer_commande" | "lancer_en_fond" | "lire_fond" | "arreter_fond" => self.commandes,
            "linux_commande" | "linux_deposer" => self.linux,
            "linux_rapporter" => self.linux && self.ecrire,
            "chercher_web" | "lire_page" => self.web,
            "creer_artefact" => self.artefacts,
            "chercher_souvenirs" => self.souvenirs,
            // En « Plan d'abord », rien ne s'écrit, pas même un souvenir.
            "retenir" | "oublier" => self.souvenirs && !self.plan,
            "charger_competence" => self.competences,
            "creer_competence" => self.creation,
            super::connecteurs::CHARGER => self.extensions,
            "git_etat" | "github_ci" => self.github,
            "git_branche" | "git_commit" | "github_pr" | "github_fusionner" => self.github && self.ecrire,
            // Demander n'abîme rien : permis dès que l'assistant principal a un outil.
            "poser_question" => self.principal && self.quelque_chose(),
            "lancer_agent" => self.principal && (self.dossier || self.web),
            "navigateur_ouvrir"
            | "navigateur_lire"
            | "navigateur_cliquer"
            | "navigateur_saisir"
            | "navigateur_choisir"
            | "navigateur_attendre" => self.navigateur,
            // Seuls ceux qui ont été proposés existent ; chacun a son accord à l'exécution.
            nom if nom.starts_with(crate::mcp::PREFIXE) => self.extensions,
            _ => false,
        }
    }

    pub fn quelque_chose(&self) -> bool {
        self.dossier
            || self.web
            || self.artefacts
            || self.competences
            || self.extensions
            || self.navigateur
            || self.creation
            || self.plan
            || self.souvenirs
    }
}

/// Les agents appelables ici : chacun a besoin de son outil principal.
pub fn disponibles(possible: Possible, personnels: &[Profil]) -> Vec<&Profil> {
    AGENTS
        .into_iter()
        .chain(personnels)
        .filter(|profil| {
            let droits = Droits::accorder(profil, possible);
            if profil.outils.contains(&Famille::Github) {
                // Le livreur ne sait que publier : rien à faire tant que le plan n'est pas validé.
                droits.github && !possible.plan_d_abord
            } else if profil.outils.contains(&Famille::Fichiers) {
                droits.dossier
            } else if profil.outils.contains(&Famille::Web) {
                droits.web
            } else {
                droits.quelque_chose()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::equipe::{LIVREUR, PRINCIPAL, RELECTEUR};

    fn tout() -> Possible {
        Possible {
            dossier: true,
            linux: true,
            web: true,
            artefacts: true,
            competences: true,
            github: true,
            sans_demander: true,
            extensions: true,
            navigateur: true,
            creation: true,
            plan_d_abord: false,
            souvenirs: true,
        }
    }

    #[test]
    fn un_agent_ne_depasse_jamais_les_droits_du_dossier() {
        let rien_de_coche = Possible {
            github: false,
            sans_demander: false,
            ..tout()
        };
        let livreur = Droits::accorder(&LIVREUR, rien_de_coche);
        assert!(!livreur.github && !livreur.sans_accord && !livreur.permet("github_pr"));
        let relecteur = Droits::accorder(&RELECTEUR, tout());
        assert!(!relecteur.ecrire && !relecteur.permet("ecrire_fichier") && relecteur.linux);
        assert!(!relecteur.permet("lancer_agent") && !relecteur.permet("poser_question"));
        // L'assistant principal ne publie jamais lui-même.
        let principal = Droits::accorder(&PRINCIPAL, tout());
        assert!(!principal.permet("github_pr") && principal.permet("lancer_agent"));
        assert!(principal.permet("mcp__a__b") && !relecteur.permet("mcp__a__b"));
        assert!(principal.permet("navigateur_cliquer") && !relecteur.permet("navigateur_cliquer"));
        assert!(principal.permet("creer_competence") && !relecteur.permet("creer_competence"));
        assert!(principal.permet("retenir") && !relecteur.permet("chercher_souvenirs"));
        let plan = Possible {
            plan_d_abord: true,
            ..tout()
        };
        let prevoit = Droits::accorder(&PRINCIPAL, plan);
        assert!(
            prevoit.permet("chercher_souvenirs") && !prevoit.permet("retenir") && !prevoit.permet("oublier")
        );
    }

    #[test]
    fn seuls_les_agents_utiles_ici_sont_proposes() {
        let noms = |p: Possible| {
            disponibles(p, &[])
                .iter()
                .map(|a| a.nom.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(noms(tout()), ["explorateur", "chercheur", "relecteur", "livreur"]);
        assert_eq!(
            noms(Possible {
                github: false,
                ..tout()
            }),
            ["explorateur", "chercheur", "relecteur"]
        );
        assert_eq!(
            noms(Possible {
                dossier: false,
                ..tout()
            }),
            ["chercheur"]
        );
    }

    #[test]
    fn en_plan_d_abord_rien_ne_s_ecrit_ni_ne_s_execute_mais_on_lit_et_on_cherche() {
        let plan = Possible {
            plan_d_abord: true,
            ..tout()
        };
        for profil in [&PRINCIPAL, &LIVREUR, &RELECTEUR] {
            let d = Droits::accorder(profil, plan);
            for interdit in [
                "ecrire_fichier",
                "modifier_fichier",
                "executer_commande",
                "lancer_en_fond",
                "linux_commande",
                "linux_rapporter",
                "creer_artefact",
                "creer_competence",
                "git_commit",
                "github_pr",
                "github_fusionner",
                "mcp__a__b",
                "navigateur_cliquer",
                "navigateur_ouvrir",
            ] {
                assert!(!d.permet(interdit), "{} : {interdit}", profil.nom);
            }
        }
        let principal = Droits::accorder(&PRINCIPAL, plan);
        for permis in [
            "lire_fichier",
            "chercher",
            "noter_plan",
            "chercher_web",
            "lire_page",
            "poser_question",
            "lancer_agent",
        ] {
            assert!(principal.permet(permis), "{permis}");
        }
        assert!(
            !principal.sans_accord,
            "« écrire sans demander » ne compte pas tant que le plan n'est pas validé"
        );
        assert_eq!(
            disponibles(plan, &[])
                .iter()
                .map(|a| a.nom.to_string())
                .collect::<Vec<_>>(),
            ["explorateur", "chercheur", "relecteur"]
        );
    }

    #[test]
    fn en_plan_d_abord_le_plan_se_note_meme_sans_dossier() {
        let possible = Possible {
            dossier: false,
            web: false,
            plan_d_abord: true,
            ..tout()
        };
        assert!(Droits::accorder(&PRINCIPAL, possible).permet("noter_plan"));
    }

    #[test]
    fn un_agent_de_l_utilisateur_est_propose_quand_la_conversation_le_permet() {
        let perso = [Profil {
            nom: std::borrow::Cow::Owned("correcteur".to_owned()),
            quand: std::borrow::Cow::Borrowed("relire"),
            ecrit: true,
            principal: false,
            outils: std::borrow::Cow::Borrowed(&[Famille::Fichiers]),
            etapes: 5,
            consigne: std::borrow::Cow::Borrowed("corrige"),
        }];
        assert!(disponibles(tout(), &perso).iter().any(|a| a.nom == "correcteur"));
        let sans_dossier = Possible {
            dossier: false,
            ..tout()
        };
        assert!(
            !disponibles(sans_dossier, &perso)
                .iter()
                .any(|a| a.nom == "correcteur")
        );
        // En « Plan d'abord », il lit sans écrire ; jamais plus de droits que la conversation.
        let plan = Possible {
            plan_d_abord: true,
            ..tout()
        };
        let droits = Droits::accorder(&perso[0], plan);
        assert!(droits.dossier && !droits.ecrire);
        assert!(!droits.permet("lancer_agent") && !droits.permet("github_pr"));
    }
}
