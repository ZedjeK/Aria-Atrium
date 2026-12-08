//! L'équipe : l'assistant principal, et les quatre agents qu'il appelle lui-même. Ils sont dans l'exe et ne se
//! modifient pas. Leurs droits ne dépassent jamais ceux du dossier de travail (`droits.rs`).

/// Une famille d'outils.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Famille {
    Fichiers,
    Powershell,
    Linux,
    Web,
    Artefacts,
    Competences,
    Memoire,
    Github,
}

#[derive(Debug)]
pub struct Profil {
    pub nom: &'static str,
    /// Dit à l'assistant principal quand l'appeler.
    pub quand: &'static str,
    /// Peut changer des fichiers ; sinon lecture seule, et plusieurs peuvent travailler en même temps.
    pub ecrit: bool,
    /// L'assistant principal : lui seul pose des questions et appelle des agents.
    pub principal: bool,
    pub outils: &'static [Famille],
    pub etapes: u32,
    /// Sa méthode.
    pub consigne: &'static str,
}

pub const PRINCIPAL: Profil = Profil {
    nom: "principal",
    quand: "",
    ecrit: true,
    principal: true,
    outils: &[
        Famille::Fichiers,
        Famille::Powershell,
        Famille::Linux,
        Famille::Web,
        Famille::Artefacts,
        Famille::Competences,
        Famille::Memoire,
    ],
    etapes: 25,
    consigne: "",
};

pub const EXPLORATEUR: Profil = Profil {
    nom: "explorateur",
    quand: "comprendre un projet qu'on ne connaît pas, trouver où se fait quelque chose, faire un état des lieux",
    ecrit: false,
    principal: false,
    outils: &[Famille::Fichiers, Famille::Memoire, Famille::Competences],
    etapes: 25,
    consigne: "Commence par la vue d'ensemble, puis cherche avant de lire. Lis ce qui répond à la mission, pas tout \
        le projet. Rends les chemins, avec les lignes quand tu les as.",
};

pub const CHERCHEUR: Profil = Profil {
    nom: "chercheur",
    quand: "une recherche sur le web qui demande de lire plusieurs pages et de comparer les sources",
    ecrit: false,
    principal: false,
    outils: &[Famille::Web, Famille::Competences],
    etapes: 25,
    consigne: "Cherche, puis lis les pages qui comptent avant de conclure. Recoupe au moins deux sources quand \
        l'enjeu le mérite, signale ce qui se contredit, et termine par les adresses utilisées.",
};

pub const RELECTEUR: Profil = Profil {
    nom: "relecteur",
    quand: "relire un travail d'un œil neuf avant de s'y fier : code, documents, correctif",
    ecrit: false,
    principal: false,
    outils: &[
        Famille::Fichiers,
        Famille::Linux,
        Famille::Memoire,
        Famille::Competences,
    ],
    etapes: 25,
    consigne: "Lis en entier ce que tu juges avant de te prononcer. Classe les problèmes du plus grave au moins \
        grave, avec pour chacun le fichier, la ligne et le correctif proposé. Si tout est sain, dis-le simplement.",
};

pub const LIVREUR: Profil = Profil {
    nom: "livreur",
    quand: "publier un changement sur GitHub, de la branche à la fusion",
    ecrit: true,
    principal: false,
    outils: &[
        Famille::Fichiers,
        Famille::Linux,
        Famille::Github,
        Famille::Memoire,
        Famille::Competences,
    ],
    etapes: 60,
    consigne: "Un changement à la fois, dans le dépôt du dossier de travail.\n\
        1. Regarde l'état avec git_etat, puis lis les fichiers concernés avant de modifier.\n\
        2. Crée une branche courte et parlante avec git_branche, avant le premier commit.\n\
        3. Fais le changement le plus petit qui règle la demande, dans le style du dépôt.\n\
        4. Essaie-le dans le Linux isolé avant de commiter : copie les fichiers, lance les tests.\n\
        5. Commite avec git_commit en nommant les fichiers, message court qui dit quoi et pourquoi.\n\
        6. Ouvre la demande de fusion avec github_pr : titre « Sujet : détail » ; description avec ce qui change, ce \
        que tu as vérifié et ce que tu n'as pas vérifié. Voix neutre, sans emoji.\n\
        7. Attends les vérifications avec github_ci. En échec, trouve la cause, corrige sur la même branche et \
        repousse.\n\
        8. Quand tout est vert, fusionne avec github_fusionner.\n\
        Arrête-toi et explique au lieu d'insister : un secret détecté, deux corrections ratées, un conflit, ou tout \
        ce que ces outils ne font pas (release, tag, suppression, réglages du dépôt).",
};

/// Ceux que l'assistant principal peut appeler.
pub const AGENTS: [&Profil; 4] = [&EXPLORATEUR, &CHERCHEUR, &RELECTEUR, &LIVREUR];
