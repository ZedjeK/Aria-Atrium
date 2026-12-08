//! Le catalogue : des connecteurs connus, branchés en un clic. Chacun est figé : un fichier téléchargé avec sa taille
//! et son empreinte vérifiées, des sources à un commit précis, des bibliothèques avec leurs empreintes. Tout est rangé
//! dans `connecteurs\` du dossier de données. L'utilisateur crée lui-même ses jetons ; les outils qui doubleraient les
//! garde-fous de l'appli sont coupés d'office.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use aria_coeur::Dossier;
use aria_coeur::telechargement::{Attendu, telecharger};

use super::{Mode, Propose};
use crate::moteurs::installation::extraire;

/// Les bibliothèques Python du serveur Blender, chacune avec ses empreintes (`uv pip compile --generate-hashes`).
const BIBLIOTHEQUES: &str = include_str!("blender/bibliotheques.txt");
const LANCEUR: &str = include_str!("blender/lancer.py");

/// Un fichier à télécharger, vérifiable.
pub struct Fichier {
    pub adresse: &'static str,
    pub taille: u64,
    pub sha256: &'static str,
}

pub struct Jeton {
    /// La variable qui le reçoit, et les débuts qu'il peut avoir.
    pub variable: &'static str,
    pub debuts: &'static [&'static str],
    pub aide: &'static str,
    pub page: &'static str,
}

pub enum Source {
    /// Un programme prêt, dans une archive.
    Archive {
        archive: Fichier,
        programme: &'static str,
        arguments: &'static [&'static str],
    },
    /// Des sources Python prises par Git à un commit précis, lancées dans leur propre environnement fait par `uv`.
    Python {
        uv: Fichier,
        depot: &'static str,
        etiquette: &'static str,
        commit: &'static str,
    },
}

/// Ce qui sera pris sur Internet, montré avant l'ajout.
pub struct Telechargement {
    pub quoi: &'static str,
    pub adresse: &'static str,
    pub taille: u64,
    /// Sinon la taille est un ordre de grandeur.
    pub exacte: bool,
}

pub struct Connecteur {
    /// Aussi le nom du serveur dans la liste des extensions.
    pub id: &'static str,
    pub nom: &'static str,
    pub editeur: &'static str,
    /// Ce que le modèle lit pour savoir quand le charger.
    pub resume: &'static str,
    /// Ce que l'utilisateur lit avant de l'ajouter.
    pub quoi: &'static str,
    /// Ce qu'il doit déjà avoir.
    pub prerequis: &'static str,
    pub version: &'static str,
    pub source: Source,
    pub jeton: Option<Jeton>,
    /// Coupés d'office ; l'utilisateur peut les rouvrir dans la liste des outils.
    pub coupes: &'static [&'static str],
}

pub const CATALOGUE: &[Connecteur] = &[
    Connecteur {
        id: "github",
        nom: "GitHub",
        editeur: "GitHub (officiel)",
        resume: "GitHub : issues, pull requests (lecture, commentaires, revues), recherche de code et de dépôts, \
                 releases.",
        quoi: "Lire et chercher dans tes dépôts, gérer les issues, commenter et relire les pull requests. Les \
               branches, les envois et les fusions restent à l'agent livreur.",
        prerequis: "Un jeton que tu crées sur GitHub.",
        version: "2.3.0",
        source: Source::Archive {
            archive: Fichier {
                adresse: "https://github.com/github/github-mcp-server/releases/download/v2.3.0/\
                          github-mcp-server_Windows_x86_64.zip",
                taille: 9_844_592,
                sha256: "15b658171f82622975f9d72037c7ad1ce8a5124cd1d516925c19c908a5b646d8",
            },
            programme: "github-mcp-server.exe",
            arguments: &["stdio", "--toolsets=context,issues,pull_requests,repos"],
        },
        jeton: Some(Jeton {
            variable: "GITHUB_PERSONAL_ACCESS_TOKEN",
            debuts: &["github_pat_", "ghp_"],
            aide: "Un jeton « fine-grained » limité à tes dépôts, avec seulement les droits dont tu as besoin.",
            page: "https://github.com/settings/personal-access-tokens/new",
        }),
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
    },
    Connecteur {
        id: "blender",
        nom: "Blender",
        editeur: "Blender Lab (officiel)",
        resume: "Blender : voir la scène ouverte (objets, matériaux, fichiers), prendre des captures et des rendus, \
                 exécuter du Python (bpy) pour modéliser et modifier, chercher dans la documentation.",
        quoi: "Agir dans le Blender ouvert : lire ta scène, la capturer, exécuter du Python pour la modifier. Ce \
               Python s'exécute avec tes droits : lis-le avant d'accepter.",
        prerequis: "Blender 5.1 ou plus, avec le module « MCP » du dépôt lab.blender.org activé ; Git et Python 3.10 \
                    à 3.13 sur le PC.",
        version: "1.0.3",
        source: Source::Python {
            uv: Fichier {
                adresse: "https://github.com/astral-sh/uv/releases/download/0.13.13/uv-x86_64-pc-windows-msvc.zip",
                taille: 15_732_878,
                sha256: "b656d0fee47bfac6d2656743c74131b248aaadcfa7359fa0b0c05b07d8ed576a",
            },
            depot: "https://projects.blender.org/lab/blender_mcp.git",
            etiquette: "v1.0.3",
            commit: "2cea8d566dde07fbac28a61d698909d69724e853",
        },
        jeton: None,
        // Ceux-là lancent un autre Blender en arrière-plan, au lieu d'agir dans celui qui est ouvert.
        coupes: &[
            "execute_blender_code_for_cli",
            "get_blendfile_summary_datablocks_for_cli",
            "get_blendfile_summary_missing_files_for_cli",
            "get_blendfile_summary_of_linked_libraries_for_cli",
            "get_blendfile_summary_path_info_for_cli",
            "get_blendfile_summary_usage_guess_for_cli",
        ],
    },
];

pub fn trouver(id: &str) -> Result<&'static Connecteur, String> {
    CATALOGUE
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| "connecteur inconnu".to_owned())
}

pub fn telechargements(connecteur: &Connecteur) -> Vec<Telechargement> {
    match &connecteur.source {
        Source::Archive { archive, .. } => vec![Telechargement {
            quoi: "Le serveur, empreinte vérifiée",
            adresse: archive.adresse,
            taille: archive.taille,
            exacte: true,
        }],
        Source::Python { uv, depot, .. } => vec![
            Telechargement {
                quoi: "uv, qui installe le reste, empreinte vérifiée",
                adresse: uv.adresse,
                taille: uv.taille,
                exacte: true,
            },
            Telechargement {
                quoi: "Le serveur et sa documentation, par Git, à un commit précis",
                adresse: depot,
                taille: 30_000_000,
                exacte: false,
            },
            Telechargement {
                quoi: "Ses bibliothèques Python, empreintes figées",
                adresse: "https://pypi.org",
                taille: 50_000_000,
                exacte: false,
            },
        ],
    }
}

/// Où sont rangés les connecteurs téléchargés par l'appli.
pub fn racine(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("connecteurs")
}

fn jeton_valide(attendu: &Jeton, jeton: &str) -> bool {
    jeton.len() <= 300
        && jeton.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && attendu
            .debuts
            .iter()
            .any(|d| jeton.len() > d.len() + 8 && jeton.starts_with(d))
}

fn effacer(chemin: &Path) -> Result<(), String> {
    match fs::remove_dir_all(chemin) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("{} : {e}", chemin.display())),
        _ => Ok(()),
    }
}

/// Le programme d'une archive vérifiée, décompressée dans `vers` s'il n'y est pas déjà.
fn depuis_archive(
    vers: &Path,
    archive: &Fichier,
    programme: &str,
    avancer: &mut dyn FnMut(u64, u64),
    annulee: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    let chemin = vers.join(programme);
    if chemin.is_file() {
        return Ok(chemin);
    }
    let zip = vers.with_extension("zip");
    let attendu = Attendu {
        adresse: archive.adresse.to_owned(),
        taille: archive.taille,
        sha256: archive.sha256.to_owned(),
    };
    telecharger(&attendu, &zip, avancer, annulee)?;
    // Décompressé à côté, puis renommé : une extraction coupée ne laisse pas un programme à moitié là.
    let partiel = vers.with_extension("partiel");
    effacer(&partiel)?;
    extraire(&zip, &partiel)?;
    if !partiel.join(programme).is_file() {
        return Err(format!("{programme} est absent de l'archive"));
    }
    effacer(vers)?;
    fs::rename(&partiel, vers).map_err(|e| format!("{} : {e}", vers.display()))?;
    // L'archive ne sert plus ; si elle reste, elle sera réécrite la prochaine fois.
    let _ = fs::remove_file(&zip);
    Ok(chemin)
}

/// Lance un programme sans fenêtre et rend ce qu'il écrit ; en cas d'échec, ses dernières lignes d'erreur.
fn lancer(mut commande: Command, quoi: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        commande.creation_flags(0x0800_0000);
    }
    let sortie = commande.output().map_err(|e| match e.kind() {
        ErrorKind::NotFound => format!("{quoi} : programme introuvable sur ce PC"),
        _ => format!("{quoi} : {e}"),
    })?;
    if !sortie.status.success() {
        let erreurs = String::from_utf8_lossy(&sortie.stderr);
        let mut fin: Vec<&str> = erreurs
            .lines()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .take(3)
            .collect();
        fin.reverse();
        let fin: String = fin.join(" ").chars().take(300).collect();
        return Err(format!("{quoi} a échoué : {fin}"));
    }
    Ok(String::from_utf8_lossy(&sortie.stdout).trim().to_owned())
}

fn uv(dossier: &Dossier, uv: &Path) -> Command {
    let mut commande = Command::new(uv);
    commande
        // Ni les réglages de uv de l'utilisateur, ni un Python téléchargé sans le dire.
        .env("UV_NO_CONFIG", "1")
        .env("UV_PYTHON_DOWNLOADS", "never")
        .env("UV_LINK_MODE", "copy")
        .env("UV_CACHE_DIR", dossier.cache().join("uv"));
    commande
}

/// Installe un serveur Python dans `vers` : sources à un commit précis, environnement à part, bibliothèques avec
/// empreintes. Le témoin « pret » n'est écrit qu'à la fin : une installation coupée recommence.
#[allow(clippy::too_many_arguments)]
fn depuis_python(
    dossier: &Dossier,
    vers: &Path,
    outil: &Fichier,
    depot: &str,
    etiquette: &str,
    commit: &str,
    avancer: &mut dyn FnMut(u64, u64),
    annulee: &dyn Fn() -> bool,
) -> Result<(PathBuf, PathBuf), String> {
    let environnement = vers.join("env");
    let python = environnement.join("Scripts").join("python.exe");
    let lanceur = vers.join("lancer.py");
    let pret = vers.join("pret");
    if pret.is_file() && python.is_file() {
        return Ok((python, lanceur));
    }
    let outils = racine(dossier).join("outils");
    let programme_uv = depuis_archive(&outils.join("uv-0.13.13"), outil, "uv.exe", avancer, annulee)?;
    let continuer = |etape: u64, avancer: &mut dyn FnMut(u64, u64)| {
        avancer(etape, 4);
        if annulee() {
            Err("ajout annulé".to_owned())
        } else {
            Ok(())
        }
    };
    continuer(1, avancer)?;
    effacer(vers)?;
    fs::create_dir_all(vers).map_err(|e| format!("{} : {e}", vers.display()))?;
    let sources = vers.join("source");
    let mut git = Command::new("git");
    git.env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "protocol.allow=never", "-c", "protocol.https.allow=always"])
        .args(["-c", "advice.detachedHead=false", "-c", "core.autocrlf=false"])
        .args(["clone", "--quiet", "--depth", "1", "--branch", etiquette, depot])
        .arg(&sources);
    lancer(git, "Git (à installer depuis git-scm.com s'il manque)")?;
    let mut lu = Command::new("git");
    lu.arg("-C").arg(&sources).args(["rev-parse", "HEAD"]);
    if lancer(lu, "Git")? != commit {
        return Err("les sources reçues ne sont pas celles attendues : rien n'est installé".to_owned());
    }
    effacer(&sources.join(".git"))?;
    continuer(2, avancer)?;
    let liste = vers.join("bibliotheques.txt");
    fs::write(&liste, BIBLIOTHEQUES).map_err(|e| e.to_string())?;
    let mut creer = uv(dossier, &programme_uv);
    creer
        .arg("venv")
        .arg(&environnement)
        .args(["--python", ">=3.10,<3.14"]);
    lancer(creer, "Préparer l'environnement (Python 3.10 à 3.13 nécessaire)")?;
    continuer(3, avancer)?;
    let mut installer = uv(dossier, &programme_uv);
    installer
        .args([
            "pip",
            "install",
            "--require-hashes",
            "--only-binary",
            ":all:",
            "--python",
        ])
        .arg(&python)
        .arg("-r")
        .arg(&liste);
    lancer(installer, "Installer les bibliothèques")?;
    fs::write(&lanceur, LANCEUR).map_err(|e| e.to_string())?;
    fs::write(&pret, "").map_err(|e| e.to_string())?;
    // Le cache ne sert qu'à l'installation.
    let _ = effacer(&dossier.cache().join("uv"));
    continuer(4, avancer)?;
    Ok((python, lanceur))
}

/// Télécharge le connecteur, garde le jeton chiffré s'il en faut un, et le branche, actif.
pub fn installer(
    dossier: &Dossier,
    id: &str,
    jeton: &str,
    mut avancer: impl FnMut(u64, u64),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    let connecteur = trouver(id)?;
    let mut variables = BTreeMap::new();
    if let Some(attendu) = &connecteur.jeton {
        let jeton = jeton.trim();
        if !jeton_valide(attendu, jeton) {
            return Err(format!(
                "ce n'est pas un jeton {} : il commence par « {} »",
                connecteur.nom,
                attendu.debuts.join(" » ou « ")
            ));
        }
        variables.insert(attendu.variable.to_owned(), jeton.to_owned());
    }
    if super::lire(dossier)?.contains_key(connecteur.id) {
        return Err(format!(
            "« {} » est déjà dans ta liste : retire-le d'abord",
            connecteur.id
        ));
    }
    let vers = racine(dossier).join(connecteur.id).join(connecteur.version);
    let (commande, arguments) = match &connecteur.source {
        Source::Archive {
            archive,
            programme,
            arguments,
        } => (
            depuis_archive(&vers, archive, programme, &mut avancer, &annulee)?,
            arguments.iter().map(|a| (*a).to_owned()).collect(),
        ),
        Source::Python {
            uv,
            depot,
            etiquette,
            commit,
        } => {
            let (python, lanceur) = depuis_python(
                dossier,
                &vers,
                uv,
                depot,
                etiquette,
                commit,
                &mut avancer,
                &annulee,
            )?;
            // Python isolé des réglages et des paquets de l'utilisateur, sans cache écrit à côté des sources.
            let lanceur = lanceur.to_string_lossy().into_owned();
            (python, vec!["-I".to_owned(), "-B".to_owned(), lanceur])
        }
    };
    super::ajouter(
        dossier,
        vec![Propose {
            nom: connecteur.id.to_owned(),
            commande: commande.to_string_lossy().into_owned(),
            arguments,
            variables,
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
        let verifiable =
            |f: &Fichier| f.adresse.starts_with("https://") && f.taille > 0 && f.sha256.len() == 64;
        for c in CATALOGUE {
            match &c.source {
                Source::Archive { archive, .. } => {
                    assert!(
                        verifiable(archive) && archive.adresse.contains(c.version),
                        "{}",
                        c.id
                    );
                }
                Source::Python {
                    uv,
                    depot,
                    etiquette,
                    commit,
                } => {
                    assert!(verifiable(uv) && depot.starts_with("https://"), "{}", c.id);
                    assert!(etiquette.ends_with(c.version) && commit.len() == 40);
                }
            }
            assert!(
                telechargements(c)
                    .iter()
                    .all(|t| t.adresse.starts_with("https://"))
            );
        }
        // Chaque bibliothèque a au moins une empreinte.
        let paquets = BIBLIOTHEQUES
            .split("\n")
            .filter(|l| l.contains("==") && !l.starts_with(' '))
            .count();
        assert!(paquets > 20 && BIBLIOTHEQUES.matches("--hash=sha256:").count() >= paquets);
    }

    fn github(dossier: &Dossier, jeton: &str) -> Result<(), String> {
        installer(dossier, "github", jeton, |_, _| {}, || false)
    }

    /// Les outils qu'offre un connecteur installé, après avoir vérifié que ceux à couper existent sous ces noms.
    fn offerts(dossier: &Dossier, id: &str) -> Vec<String> {
        let offerts: Vec<String> = {
            let connexion = super::super::connexion(dossier, id).unwrap();
            let connexion = connexion.lock().unwrap();
            connexion.outils.iter().map(|o| o.nom.clone()).collect()
        };
        println!("{} outils : {offerts:?}", offerts.len());
        for coupe in trouver(id).unwrap().coupes {
            assert!(offerts.iter().any(|n| n == coupe), "{coupe} absent");
        }
        offerts
    }

    /// Le vrai téléchargement, puis le vrai serveur interrogé sans compte. `GITHUB_HOST` doit pointer sur ce PC pour
    /// que le faux jeton ne parte nulle part.
    #[test]
    #[ignore = "télécharge le serveur GitHub (9 Mo) ; demande GITHUB_HOST=http://127.0.0.1:1"]
    fn le_connecteur_github_s_installe_et_repond() {
        assert_eq!(std::env::var("GITHUB_HOST").as_deref(), Ok("http://127.0.0.1:1"));
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        github(&dossier, "ghp_000000000000000000000000").unwrap();
        assert!(offerts(&dossier, "github").iter().any(|n| n == "list_issues"));
        super::super::retirer(&dossier, "github").unwrap();
    }

    /// La vraie installation, puis le vrai serveur.
    #[test]
    #[ignore = "télécharge uv, le serveur Blender et ses bibliothèques (environ 100 Mo)"]
    fn le_connecteur_blender_s_installe_et_repond() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        installer(&dossier, "blender", "", |_, _| {}, || false).unwrap();
        let vers = racine(&dossier).join("blender").join("1.0.3");
        assert!(!vers.join("source").join(".git").exists());
        assert!(
            offerts(&dossier, "blender")
                .iter()
                .any(|n| n == "execute_blender_code")
        );
        super::super::retirer(&dossier, "blender").unwrap();
        assert!(!racine(&dossier).join("blender").exists());
    }

    /// Blender ouvert avec son module : la scène se lit et la capture arrive en image. `ARIA_ESSAI_BLENDER` donne un
    /// serveur déjà installé, « python|lancer.py ».
    #[test]
    #[ignore = "demande Blender ouvert et un serveur installé (ARIA_ESSAI_BLENDER)"]
    fn la_scene_ouverte_se_lit_et_se_capture() {
        let donne = std::env::var("ARIA_ESSAI_BLENDER").expect("donne ARIA_ESSAI_BLENDER");
        let (programme, lanceur) = donne.split_once('|').expect("python|lancer.py");
        let mut commande = Command::new(programme);
        commande.args(["-I", "-B", lanceur]);
        let mut connexion = crate::mcp::connexion::Connexion::ouvrir(commande).unwrap();
        let mut appeler = |outil: &str| connexion.appeler(outil, serde_json::json!({}), &|| false);
        let objets = appeler("get_objects_summary").unwrap();
        println!("{}", objets.chars().take(400).collect::<String>());
        println!("{:?}", appeler("get_screenshot_of_window_as_image"));
        println!(
            "images : {:?}",
            connexion.images.iter().map(Vec::len).collect::<Vec<_>>()
        );
        assert!(!connexion.images.is_empty());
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
            assert!(github(&dossier, mauvais).is_err(), "{mauvais:?}");
        }
        assert!(!racine(&dossier).exists());
        let attendu = CATALOGUE[0].jeton.as_ref().unwrap();
        assert!(jeton_valide(attendu, "github_pat_0123456789abcdef"));
    }
}
