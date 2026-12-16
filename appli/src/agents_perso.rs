//! Les agents écrits par l'utilisateur : un nom, quand l'appeler, les outils permis et sa méthode, dans
//! `agents\<nom>.md` du dossier de données. L'assistant principal les appelle comme les quatre agents livrés, qui eux ne
//! se modifient pas. Un agent n'a jamais plus de droits que la conversation qui l'appelle (`agent/droits.rs`), et ne
//! peut ni livrer sur GitHub, ni appeler un autre agent, ni poser de question.

use std::borrow::Cow;
use std::fs;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};

use crate::agent::equipe::{AGENTS, Famille, Profil};
use crate::competences;

const DESCRIPTION_MAX: usize = 300;
/// La méthode d'un agent : plus courte qu'une compétence, il la porte à chaque étape.
const CONSIGNE_MAX: usize = 8_000;
/// Au-delà, la liste des agents prendrait le contexte du modèle à chaque demande.
const AGENTS_MAX: usize = 12;
/// Les étapes d'un agent, comme ceux qui lisent.
const ETAPES: u32 = 25;

/// Les outils qu'on peut donner, par leur nom dans le fichier.
pub const OUTILS: [(&str, Famille); 7] = [
    ("fichiers", Famille::Fichiers),
    ("powershell", Famille::Powershell),
    ("linux", Famille::Linux),
    ("web", Famille::Web),
    ("artefacts", Famille::Artefacts),
    ("competences", Famille::Competences),
    ("memoire", Famille::Memoire),
];
/// Le droit de changer des fichiers, à part des familles d'outils.
const ECRITURE: &str = "ecriture";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub nom: String,
    pub description: String,
    /// Les noms d'outils de `OUTILS`, et `ecriture`.
    pub outils: Vec<String>,
    pub consigne: String,
    /// Pourquoi le fichier n'est pas utilisable ; absent pour un agent sain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probleme: Option<String>,
}

fn base(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("agents")
}

fn fichier(dossier: &Dossier, nom: &str) -> PathBuf {
    base(dossier).join(format!("{nom}.md"))
}

/// Ce qui rend un agent inutilisable, dit à l'utilisateur.
pub fn verifier(agent: &Agent) -> Result<(), String> {
    if !competences::nom_valide(&agent.nom) {
        return Err(
            "le nom n'accepte que des minuscules, des chiffres et des tirets (40 au plus)".to_owned(),
        );
    }
    if agent.nom == "principal" || AGENTS.iter().any(|p| p.nom == agent.nom.as_str()) {
        return Err("ce nom est celui d'un agent livré avec l'appli".to_owned());
    }
    let description = agent.description.trim();
    if description.is_empty() || description.chars().count() > DESCRIPTION_MAX || description.contains('\n') {
        return Err(format!(
            "dis en une ligne quand l'appeler ({DESCRIPTION_MAX} caractères au plus)"
        ));
    }
    let consigne = agent.consigne.trim();
    if consigne.is_empty() || consigne.chars().count() > CONSIGNE_MAX {
        return Err(format!("écris sa méthode ({CONSIGNE_MAX} caractères au plus)"));
    }
    if let Some(inconnu) = agent
        .outils
        .iter()
        .find(|o| o.as_str() != ECRITURE && !OUTILS.iter().any(|(n, _)| n == o))
    {
        return Err(format!("outil inconnu : {inconnu}"));
    }
    let a = |nom: &str| agent.outils.iter().any(|o| o == nom);
    if !a("fichiers") && !a("web") && !a("artefacts") && !a("competences") {
        return Err("donne-lui au moins un outil : fichiers, web, artefacts ou compétences".to_owned());
    }
    if !a("fichiers") && (a(ECRITURE) || a("linux") || a("memoire")) {
        return Err("écrire, le Linux isolé et les notes du projet demandent aussi « fichiers »".to_owned());
    }
    if a("powershell") && !a(ECRITURE) {
        return Err("les commandes PowerShell demandent aussi le droit d'écrire".to_owned());
    }
    Ok(())
}

fn lire_texte(nom: &str, texte: &str) -> Agent {
    let (entete, corps) = competences::decouper(texte);
    let mut agent = Agent {
        nom: nom.to_owned(),
        description: competences::valeur(&entete, "description"),
        outils: competences::valeur(&entete, "outils")
            .split(',')
            .map(|o| o.trim().to_lowercase())
            .filter(|o| !o.is_empty())
            .collect(),
        consigne: corps,
        probleme: None,
    };
    agent.probleme = verifier(&agent).err();
    agent
}

/// Les agents de l'utilisateur, par nom ; un fichier mal formé est rendu avec ce qui ne va pas.
pub fn lister(dossier: &Dossier) -> Vec<Agent> {
    let mut noms: Vec<String> = fs::read_dir(base(dossier))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let chemin = e.path();
            let md = chemin.extension().is_some_and(|x| x == "md");
            let nom = chemin.file_stem()?.to_str()?.to_owned();
            (md && competences::nom_valide(&nom)).then_some(nom)
        })
        .collect();
    noms.sort();
    noms.iter()
        .map(|nom| match competences::lire_borne(&fichier(dossier, nom)) {
            Ok(texte) => lire_texte(nom, &texte),
            Err(e) => Agent {
                nom: nom.clone(),
                probleme: Some(e),
                ..Agent::default()
            },
        })
        .collect()
}

/// Les profils des agents sains, prêts pour la répartition des droits.
pub fn profils(dossier: &Dossier) -> Vec<Profil> {
    lister(dossier)
        .into_iter()
        .filter(|a| a.probleme.is_none())
        .take(AGENTS_MAX)
        .map(|a| {
            let outils: Vec<Famille> = OUTILS
                .iter()
                .filter(|(nom, _)| a.outils.iter().any(|o| o == nom))
                .map(|(_, famille)| *famille)
                .collect();
            Profil {
                ecrit: a.outils.iter().any(|o| o == ECRITURE),
                nom: Cow::Owned(a.nom),
                quand: Cow::Owned(a.description),
                principal: false,
                outils: Cow::Owned(outils),
                etapes: ETAPES,
                consigne: Cow::Owned(a.consigne),
            }
        })
        .collect()
}

/// Enregistre un agent, neuf ou modifié. Un fichier qui existe est copié d'abord dans `sauvegardes\`.
///
/// # Errors
/// L'agent est mal formé, son nom est pris (neuf), il y en a déjà trop, ou l'écriture échoue.
pub fn enregistrer(dossier: &Dossier, agent: &Agent, neuf: bool) -> Result<(), String> {
    verifier(agent)?;
    let chemin = fichier(dossier, &agent.nom);
    if neuf {
        if chemin.exists() {
            return Err("un agent porte déjà ce nom".to_owned());
        }
        if lister(dossier).len() >= AGENTS_MAX {
            return Err(format!("{AGENTS_MAX} agents au plus : retires-en un d'abord"));
        }
    }
    if chemin.is_file() {
        sauvegardes::sauvegarder(dossier, &chemin).map_err(|e| e.to_string())?;
    }
    let texte = format!(
        "---\ndescription: {}\noutils: {}\n---\n\n{}\n",
        agent.description.trim(),
        agent.outils.join(", "),
        agent.consigne.trim()
    );
    ecrire_entier(&chemin, texte.as_bytes()).map_err(|e| e.to_string())
}

/// Retire un agent ; son fichier est copié d'abord dans `sauvegardes\`.
///
/// # Errors
/// Le nom n'est pas valide, l'agent n'existe plus, ou sa copie échoue.
pub fn supprimer(dossier: &Dossier, nom: &str) -> Result<(), String> {
    if !competences::nom_valide(nom) {
        return Err("nom d'agent refusé".to_owned());
    }
    let chemin = fichier(dossier, nom);
    if !chemin.is_file() {
        return Err("cet agent n'est plus là".to_owned());
    }
    sauvegardes::sauvegarder(dossier, &chemin).map_err(|e| e.to_string())?;
    fs::remove_file(&chemin).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(nom: &str, outils: &[&str]) -> Agent {
        Agent {
            nom: nom.to_owned(),
            description: "relire un texte".to_owned(),
            outils: outils.iter().map(|o| (*o).to_owned()).collect(),
            consigne: "Lis puis corrige.".to_owned(),
            probleme: None,
        }
    }

    #[test]
    fn un_agent_bien_forme_se_relit_et_devient_un_profil() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        enregistrer(
            &dossier,
            &agent("correcteur", &["fichiers", "ecriture", "web"]),
            true,
        )
        .unwrap();
        let lu = lister(&dossier);
        assert_eq!(lu.len(), 1);
        assert_eq!(
            (lu[0].nom.as_str(), lu[0].probleme.as_deref()),
            ("correcteur", None)
        );
        let profil = &profils(&dossier)[0];
        assert!(profil.ecrit && !profil.principal);
        assert_eq!(profil.outils.as_ref(), [Famille::Fichiers, Famille::Web]);
        assert_eq!(profil.consigne, "Lis puis corrige.");
    }

    #[test]
    fn un_nom_pris_un_nom_livre_ou_un_outil_interdit_sont_refuses() {
        for nom in ["explorateur", "principal", "Mal Écrit", ""] {
            assert!(verifier(&agent(nom, &["fichiers"])).is_err(), "{nom}");
        }
        assert!(
            verifier(&agent("a", &["github"])).is_err(),
            "livrer n'est pas donnable"
        );
        assert!(verifier(&agent("a", &[])).is_err());
        assert!(
            verifier(&agent("a", &["web", "ecriture"])).is_err(),
            "écrire demande des fichiers"
        );
        assert!(
            verifier(&agent("a", &["fichiers", "powershell"])).is_err(),
            "une commande peut tout écrire"
        );
        assert!(verifier(&agent("a", &["fichiers", "ecriture", "powershell"])).is_ok());
    }

    #[test]
    fn un_fichier_mal_forme_est_dit_et_ne_devient_pas_un_agent() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        fs::create_dir_all(temp.path().join("agents")).unwrap();
        fs::write(temp.path().join("agents").join("casse.md"), "pas d'en-tête").unwrap();
        let lu = lister(&dossier);
        assert!(lu[0].probleme.is_some());
        assert!(profils(&dossier).is_empty());
    }

    #[test]
    fn supprimer_garde_une_copie_et_un_neuf_n_ecrase_pas() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let a = agent("trieur", &["fichiers"]);
        enregistrer(&dossier, &a, true).unwrap();
        assert!(enregistrer(&dossier, &a, true).is_err());
        enregistrer(&dossier, &a, false).unwrap();
        supprimer(&dossier, "trieur").unwrap();
        assert!(lister(&dossier).is_empty() && !sauvegardes::lister(&dossier).is_empty());
        assert!(supprimer(&dossier, "trieur").is_err());
        assert!(supprimer(&dossier, "../hors").is_err());
    }

    #[test]
    fn le_nombre_d_agents_est_borne() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        for i in 0..AGENTS_MAX {
            enregistrer(&dossier, &agent(&format!("a{i}"), &["fichiers"]), true).unwrap();
        }
        assert!(enregistrer(&dossier, &agent("de-trop", &["fichiers"]), true).is_err());
    }
}
