//! Ce que l'agent a le droit de faire pour une demande : la carte choisie, croisée avec ce que le PC permet. La liste
//! des outils donnée au modèle et l'exécution de ses appels lisent la même règle.

use crate::cartes::{Autonomie, Carte, Famille};

/// Ce que le PC et la conversation permettent, quelle que soit la carte.
#[derive(Debug, Clone, Copy, Default)]
pub struct Possible {
    pub dossier: bool,
    pub linux: bool,
    pub web: bool,
    pub artefacts: bool,
    pub competences: bool,
    pub github: bool,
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
}

impl Droits {
    /// `plan` : « Plan d'abord », qui retire tout ce qui change quelque chose.
    pub fn accorder(carte: &Carte, plan: bool, possible: Possible) -> Self {
        let Possible {
            dossier: avec_dossier,
            linux,
            web,
            artefacts,
            competences,
            github,
        } = possible;
        let a = |famille: Famille| carte.outils.contains(&famille);
        let autonomie = if plan { Autonomie::Lecture } else { carte.autonomie };
        let dossier = avec_dossier && a(Famille::Fichiers);
        let ecrire = dossier && autonomie != Autonomie::Lecture;
        Self {
            dossier,
            ecrire,
            commandes: dossier && autonomie != Autonomie::Lecture && a(Famille::Powershell),
            linux: dossier && linux && a(Famille::Linux),
            web: web && a(Famille::Web),
            artefacts: artefacts && a(Famille::Artefacts),
            competences: competences && a(Famille::Competences),
            memoire: dossier && a(Famille::Memoire),
            github: dossier && github && a(Famille::Github),
            sans_accord: ecrire && autonomie == Autonomie::Ecriture,
        }
    }

    /// Un outil est-il permis ? Un nom inconnu ne l'est pas.
    pub fn permet(&self, outil: &str) -> bool {
        match outil {
            "lister_dossier" | "lire_fichier" | "chercher" | "noter_plan" => self.dossier,
            "ecrire_fichier" | "modifier_fichier" => self.ecrire,
            "executer_commande" => self.commandes,
            "linux_commande" | "linux_deposer" => self.linux,
            "linux_rapporter" => self.linux && self.ecrire,
            "chercher_web" | "lire_page" => self.web,
            "creer_artefact" => self.artefacts,
            "charger_competence" => self.competences,
            "git_etat" | "github_ci" => self.github,
            // Livrer change le dépôt : pas en lecture seule ni en « Plan d'abord ».
            "git_branche" | "git_commit" | "github_pr" | "github_fusionner" => self.github && self.ecrire,
            // Demander n'abîme rien : permis dès que l'agent a un outil.
            "poser_question" => self.quelque_chose(),
            _ => false,
        }
    }

    pub fn quelque_chose(&self) -> bool {
        self.dossier || self.web || self.artefacts || self.competences
    }
}
