//! Le catalogue : des connecteurs connus, branchés en un clic. Chacun est figé à une version, téléchargé avec sa taille
//! et son empreinte vérifiées, et rangé dans `connecteurs\` du dossier de données. L'utilisateur crée lui-même son
//! jeton ; les outils qui doubleraient les garde-fous de l'appli sont coupés d'office.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::telechargement::{Attendu, telecharger};

use super::{Mode, Propose};
use crate::moteurs::installation::extraire;

pub struct Connecteur {
    /// Aussi le nom du serveur dans la liste des extensions.
    pub id: &'static str,
    pub nom: &'static str,
    pub editeur: &'static str,
    /// Ce que le modèle lit pour savoir quand le charger.
    pub resume: &'static str,
    /// Ce que l'utilisateur lit avant de l'ajouter.
    pub quoi: &'static str,
    pub version: &'static str,
    pub adresse: &'static str,
    pub taille: u64,
    pub sha256: &'static str,
    pub programme: &'static str,
    pub arguments: &'static [&'static str],
    /// La variable qui reçoit le jeton, et les débuts qu'il peut avoir.
    pub variable: &'static str,
    pub debuts: &'static [&'static str],
    pub aide_jeton: &'static str,
    pub page_jeton: &'static str,
    /// Coupés d'office ; l'utilisateur peut les rouvrir dans la liste des outils.
    pub coupes: &'static [&'static str],
}

pub const CATALOGUE: &[Connecteur] = &[Connecteur {
    id: "github",
    nom: "GitHub",
    editeur: "GitHub (officiel)",
    resume: "GitHub : issues, pull requests (lecture, commentaires, revues), recherche de code et de dépôts, releases.",
    quoi: "Lire et chercher dans tes dépôts, gérer les issues, commenter et relire les pull requests. Les branches, \
           les envois et les fusions restent à l'agent livreur.",
    version: "2.3.0",
    adresse: "https://github.com/github/github-mcp-server/releases/download/v2.3.0/github-mcp-server_Windows_x86_64.zip",
    taille: 9_844_592,
    sha256: "15b658171f82622975f9d72037c7ad1ce8a5124cd1d516925c19c908a5b646d8",
    programme: "github-mcp-server.exe",
    arguments: &["stdio", "--toolsets=context,issues,pull_requests,repos"],
    variable: "GITHUB_PERSONAL_ACCESS_TOKEN",
    debuts: &["github_pat_", "ghp_"],
    aide_jeton: "Un jeton « fine-grained » limité à tes dépôts, avec seulement les droits dont tu as besoin.",
    page_jeton: "https://github.com/settings/personal-access-tokens/new",
    coupes: &[
        "create_branch",
        "create_or_update_file",
        "create_pull_request",
        "create_repository",
        "delete_file",
        "fork_repository",
        "merge_pull_request",
        "push_files",
        "update_pull_request_branch",
    ],
}];

pub fn trouver(id: &str) -> Result<&'static Connecteur, String> {
    CATALOGUE
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| "connecteur inconnu".to_owned())
}

/// Où sont rangés les connecteurs téléchargés par l'appli.
pub fn racine(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("connecteurs")
}

fn jeton_valide(connecteur: &Connecteur, jeton: &str) -> bool {
    jeton.len() <= 300
        && jeton.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && connecteur
            .debuts
            .iter()
            .any(|d| jeton.len() > d.len() + 8 && jeton.starts_with(d))
}

/// Le programme du connecteur, téléchargé et décompressé s'il n'est pas déjà là.
fn programme(
    dossier: &Dossier,
    connecteur: &Connecteur,
    avancer: impl FnMut(u64, u64),
    annulee: impl Fn() -> bool,
) -> Result<PathBuf, String> {
    let base = racine(dossier).join(connecteur.id);
    let vers = base.join(connecteur.version);
    let programme = vers.join(connecteur.programme);
    if programme.is_file() {
        return Ok(programme);
    }
    let zip = base.join(format!("{}.zip", connecteur.version));
    let attendu = Attendu {
        adresse: connecteur.adresse.to_owned(),
        taille: connecteur.taille,
        sha256: connecteur.sha256.to_owned(),
    };
    telecharger(&attendu, &zip, avancer, annulee)?;
    // Décompressé à côté, puis renommé : une extraction coupée ne laisse pas un programme à moitié là.
    let partiel = base.join(format!("{}.partiel", connecteur.version));
    if partiel.exists() {
        fs::remove_dir_all(&partiel).map_err(|e| format!("{} : {e}", partiel.display()))?;
    }
    extraire(&zip, &partiel)?;
    if !partiel.join(connecteur.programme).is_file() {
        return Err(format!("{} est absent de l'archive", connecteur.programme));
    }
    if vers.exists() {
        fs::remove_dir_all(&vers).map_err(|e| format!("{} : {e}", vers.display()))?;
    }
    fs::rename(&partiel, &vers).map_err(|e| format!("{} : {e}", vers.display()))?;
    // L'archive ne sert plus ; si elle reste, elle sera réécrite la prochaine fois.
    let _ = fs::remove_file(&zip);
    Ok(programme)
}

/// Télécharge le connecteur, garde le jeton chiffré, et le branche, actif.
pub fn installer(
    dossier: &Dossier,
    id: &str,
    jeton: &str,
    avancer: impl FnMut(u64, u64),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    let connecteur = trouver(id)?;
    let jeton = jeton.trim();
    if !jeton_valide(connecteur, jeton) {
        return Err(format!(
            "ce n'est pas un jeton {} : il commence par « {} »",
            connecteur.nom,
            connecteur.debuts.join(" » ou « ")
        ));
    }
    if super::lire(dossier)?.contains_key(connecteur.id) {
        return Err(format!(
            "« {} » est déjà dans ta liste : retire-le d'abord",
            connecteur.id
        ));
    }
    let programme = programme(dossier, connecteur, avancer, annulee)?;
    super::ajouter(
        dossier,
        vec![Propose {
            nom: connecteur.id.to_owned(),
            commande: programme.to_string_lossy().into_owned(),
            arguments: connecteur.arguments.iter().map(|a| (*a).to_owned()).collect(),
            variables: BTreeMap::from([(connecteur.variable.to_owned(), jeton.to_owned())]),
        }],
    )?;
    super::modifier(dossier, connecteur.id, |serveur| {
        serveur.description = connecteur.resume.to_owned();
        serveur.modes = connecteur
            .coupes
            .iter()
            .map(|outil| ((*outil).to_owned(), Mode::Non))
            .collect();
        serveur.actif = true;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_connecteur_est_fige_et_verifiable() {
        for c in CATALOGUE {
            assert!(
                c.adresse.starts_with("https://") && c.adresse.contains(c.version),
                "{}",
                c.id
            );
            assert!(c.sha256.len() == 64 && c.sha256.bytes().all(|o| o.is_ascii_hexdigit()));
            assert!(c.page_jeton.starts_with("https://") && c.taille > 0);
        }
    }

    /// Le vrai téléchargement, puis le vrai serveur interrogé sans compte. `GITHUB_HOST` doit pointer sur ce PC pour
    /// que le faux jeton ne parte nulle part.
    #[test]
    #[ignore = "télécharge le serveur GitHub (9 Mo) ; demande GITHUB_HOST=http://127.0.0.1:1"]
    fn le_connecteur_github_s_installe_et_repond() {
        assert_eq!(std::env::var("GITHUB_HOST").as_deref(), Ok("http://127.0.0.1:1"));
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        installer(
            &dossier,
            "github",
            "ghp_000000000000000000000000",
            |_, _| {},
            || false,
        )
        .unwrap();
        let offerts: Vec<String> = {
            let connexion = super::super::connexion(&dossier, "github").unwrap();
            let connexion = connexion.lock().unwrap();
            connexion.outils.iter().map(|o| o.nom.clone()).collect()
        };
        println!("{} outils : {offerts:?}", offerts.len());
        assert!(offerts.iter().any(|n| n == "list_issues"));
        // Chaque outil à couper existe vraiment sous ce nom.
        for coupe in CATALOGUE[0].coupes {
            assert!(offerts.iter().any(|n| n == coupe), "{coupe} absent");
        }
        super::super::retirer(&dossier, "github").unwrap();
    }

    #[test]
    fn un_jeton_mal_forme_n_installe_rien() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        for mauvais in [
            "",
            "ghp_",
            "hf_abcdefghijklmnop",
            "ghp_abc def ghijklmnop",
            "github_pat_x\r\ny12345678",
        ] {
            assert!(
                installer(&dossier, "github", mauvais, |_, _| {}, || false).is_err(),
                "{mauvais:?}"
            );
        }
        assert!(!racine(&dossier).exists());
        assert!(jeton_valide(&CATALOGUE[0], "github_pat_0123456789abcdef"));
    }
}
