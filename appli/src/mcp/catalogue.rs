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
use serde_json::Value;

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
    /// Un programme que son éditeur a déjà installé sur le PC : rien n'est téléchargé.
    Installe {
        /// Le cherche depuis le dossier des données locales de l'utilisateur (`%LOCALAPPDATA%`).
        chercher: fn(&Path) -> Option<PathBuf>,
        arguments: &'static [&'static str],
        /// Ce que l'utilisateur doit faire quand il n'est pas là.
        absent: &'static str,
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
    /// Les conseils d'Atrium, que le modèle lit en chargeant le connecteur, après le mode d'emploi du serveur.
    pub conseils: &'static str,
    pub rendus: Option<Rendus>,
}

/// Des outils qui écrivent une image dans un fichier et n'en renvoient que le chemin (`filepath`) : Atrium la lit et la
/// montre au modèle, comme une capture.
pub struct Rendus {
    pub outils: &'static [&'static str],
    /// Le nom du dossier, pris dans le dossier temporaire de l'utilisateur, où le serveur les écrit : rien n'est lu
    /// ailleurs.
    pub dossier: &'static str,
}

/// Les outils d'Unity donnés au modèle : sur les 199 de l'éditeur, une sélection pour lire et modifier la scène, les
/// objets, les scripts et la console. Le reste (réglages du projet, compilation, paquets, profileur, menus, fermeture
/// de l'éditeur) pèserait 34 000 jetons et ne se justifie pas ici ; `--tools` accepte `*`.
const OUTILS_UNITY: &str = "editor_status,editor_search,editor_save_all,editor_playmode_start,editor_playmode_stop,\
    editor_playmode_pause,console_get,console_status,console_clear,gameobject_*,component_*,scene_create,\
    scene_get_hierarchy,scene_list_open,scene_open,scene_save,scene_set_active,asset_find,asset_read_text,\
    asset_write_text,asset_create_folder,material_get_properties,material_set_properties,script_create,script_attach,\
    script_recompile,script_recompile_status,script_eval,capture_scene_view,capture_game_view,test_list,test_run,\
    test_status,prefab_create,prefab_instantiate,package_list";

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
        conseils: "",
        rendus: None,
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
        conseils: CONSEILS_BLENDER,
        rendus: Some(Rendus {
            outils: &["render_viewport_to_path", "render_thumbnail_to_path"],
            dossier: "blender_mcp",
        }),
    },
    Connecteur {
        id: "unity",
        nom: "Unity",
        editeur: "Unity (officiel)",
        resume: "Unity : lire et modifier le projet ouvert dans l'éditeur (scènes, objets, composants, matériaux, \
                 scripts C#), lire la console, lancer le jeu et les tests, capturer la vue.",
        quoi: "Agir dans l'éditeur Unity ouvert : lire la scène, créer et modifier des objets, des composants et des \
               scripts, lancer le jeu. Un de ses outils exécute du C# avec tes droits : lis-le avant d'accepter.",
        prerequis: "L'outil en ligne de commande d'Unity (Unity Hub 4 l'installe), ton compte connecté (`unity auth \
                    login`), et un projet Unity 6 ouvert dans l'éditeur avec son paquet Pipeline (`unity pipeline \
                    install`).",
        version: "1.0",
        source: Source::Installe {
            chercher: unity_installe,
            arguments: &["--no-banner", "mcp", "--tools", OUTILS_UNITY],
            absent: "L'outil en ligne de commande d'Unity est introuvable : installe ou mets à jour Unity Hub, qui \
                     l'installe, ou lance « winget install Unity.CLI ».",
        },
        jeton: None,
        coupes: &[],
        conseils: "",
        rendus: None,
    },
];

/// Ce qu'un modèle rate avec Blender : le serveur ne le dit pas, ou pas assez.
const CONSEILS_BLENDER: &str = "\
- execute_blender_code s'exécute hors de toute vue 3D : un opérateur de vue (bpy.ops.view3d.*) y échoue avec « expected \
a 3D Viewport region ». Pour cadrer un objet, appelle jump_to_view3d_object_by_name. Pour un autre opérateur de vue, \
trouve la zone VIEW_3D d'une fenêtre et sa région WINDOW, puis appelle-le dans \
`with bpy.context.temp_override(window=fenetre, area=zone, region=region):`.
- Ne devine pas l'API : elle change d'une version de Blender à l'autre. search_api_docs et get_python_api_docs donnent \
la documentation de la version branchée, et `type(x).bl_rna.properties.keys()` liste les propriétés réelles d'un objet.
- Bâtis un ensemble en un seul appel, dans un try : en cas d'erreur, supprime ce que le script a déjà créé, sinon des \
objets à moitié construits restent dans la scène.
- Pour renvoyer des données, affecte un dict à `result`. Vérifie par le code (dimensions, nombre d'objets, \
bound_box) ce qu'une capture ne montre pas clairement.
- render_viewport_to_path et render_thumbnail_to_path écrivent toujours dans le dossier temporaire de Blender, quel que \
soit le chemin donné : Atrium te montre l'image rendue, inutile de chercher le fichier.";

/// L'outil d'Unity, là où Unity Hub ou son script d'installation le range sous `locale` (`%LOCALAPPDATA%`). Le
/// paquet du Hub y a son propre dossier : Windows y redirige ce que l'outil y écrit.
fn unity_installe(locale: &Path) -> Option<PathBuf> {
    let programme =
        |base: PathBuf| Some(base.join("Unity").join("bin").join("unity.exe")).filter(|p| p.is_file());
    if let Some(trouve) = programme(locale.to_path_buf()) {
        return Some(trouve);
    }
    fs::read_dir(locale.join("Packages"))
        .ok()?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("UnityTechnologies.UnityHub_")
        })
        .find_map(|e| programme(e.path().join("LocalCache").join("Local")))
}

/// L'image qu'un outil de rendu a écrite, d'après le chemin (`filepath`) de son résultat `texte`. Le chemin vient du
/// serveur : seul un PNG ou un JPEG rangé directement dans un dossier `rendus.dossier` sous `temporaire` est lu, liens
/// et `..` résolus avant de le vérifier, et seulement si c'est bien une image de taille raisonnable.
pub fn image_rendue(rendus: &Rendus, temporaire: &Path, texte: &str) -> Option<Vec<u8>> {
    let resultat: Value = serde_json::from_str(texte).ok()?;
    let reel = fs::canonicalize(chemin_rendu(&resultat)?).ok()?;
    let base = fs::canonicalize(temporaire).ok()?;
    let range = reel.parent()?.file_name()? == std::ffi::OsStr::new(rendus.dossier);
    let extension = reel.extension()?.to_string_lossy().to_ascii_lowercase();
    let image = matches!(extension.as_str(), "png" | "jpg" | "jpeg");
    (reel.starts_with(&base) && range && image)
        .then(|| crate::pieces::image_du_disque(&reel))
        .flatten()
}

/// Le premier `filepath` texte d'un résultat, où qu'il soit : le serveur l'emballe dans un ou deux niveaux.
fn chemin_rendu(valeur: &Value) -> Option<&str> {
    match valeur {
        Value::Object(champs) => champs
            .get("filepath")
            .and_then(Value::as_str)
            .or_else(|| champs.values().find_map(chemin_rendu)),
        Value::Array(elements) => elements.iter().find_map(chemin_rendu),
        _ => None,
    }
}

pub fn trouver(id: &str) -> Result<&'static Connecteur, String> {
    CATALOGUE
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| "connecteur inconnu".to_owned())
}

pub fn telechargements(connecteur: &Connecteur) -> Vec<Telechargement> {
    match &connecteur.source {
        Source::Installe { .. } => Vec::new(),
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
        Source::Installe {
            chercher,
            arguments,
            absent,
        } => {
            let locale = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let programme = locale
                .as_deref()
                .and_then(chercher)
                .ok_or_else(|| (*absent).to_owned())?;
            (programme, arguments.iter().map(|a| (*a).to_owned()).collect())
        }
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
    use serde_json::json;

    use super::*;

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];

    /// Le résultat que rend le serveur de Blender après un rendu, avec ses deux niveaux.
    fn resultat(chemin: &Path) -> String {
        json!({ "status": "ok", "result": { "status": "ok", "filepath": chemin } }).to_string()
    }

    fn rendus() -> &'static Rendus {
        trouver("blender").unwrap().rendus.as_ref().unwrap()
    }

    #[test]
    fn un_rendu_du_dossier_de_blender_est_lu() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("blender_a1b2").join("blender_mcp");
        fs::create_dir_all(&dossier).unwrap();
        fs::write(dossier.join("Apercu.PNG"), PNG).unwrap();
        let lue = image_rendue(rendus(), temp.path(), &resultat(&dossier.join("Apercu.PNG")));
        assert_eq!(lue.as_deref(), Some(PNG));
    }

    #[test]
    fn un_rendu_hors_du_dossier_de_blender_ou_qui_n_est_pas_une_image_est_laisse() {
        let temp = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("blender_mcp");
        fs::create_dir_all(&dossier).unwrap();
        fs::create_dir_all(ailleurs.path().join("blender_mcp")).unwrap();
        fs::write(dossier.join("faux.png"), b"pas une image").unwrap();
        fs::write(dossier.join("secret.txt"), PNG).unwrap();
        fs::write(temp.path().join("racine.png"), PNG).unwrap();
        fs::write(ailleurs.path().join("blender_mcp").join("hors.png"), PNG).unwrap();
        for chemin in [
            dossier.join("faux.png"),
            dossier.join("secret.txt"),
            dossier.join("absent.png"),
            temp.path().join("racine.png"),
            dossier.join("..").join("racine.png"),
            ailleurs.path().join("blender_mcp").join("hors.png"),
        ] {
            assert!(
                image_rendue(rendus(), temp.path(), &resultat(&chemin)).is_none(),
                "{}",
                chemin.display()
            );
        }
        assert!(image_rendue(rendus(), temp.path(), "pas du json").is_none());
        assert!(image_rendue(rendus(), temp.path(), r#"{"status":"ok"}"#).is_none());
    }

    /// Une jonction `blender_mcp` posée dans le dossier temporaire mais qui mène ailleurs : la cible réelle compte.
    #[cfg(windows)]
    #[test]
    fn un_rendu_derriere_une_jonction_qui_sort_est_laisse() {
        let temp = tempfile::tempdir().unwrap();
        let ailleurs = tempfile::tempdir().unwrap();
        let cible = ailleurs.path().join("blender_mcp");
        fs::create_dir_all(&cible).unwrap();
        fs::write(cible.join("vole.png"), PNG).unwrap();
        let porte = temp.path().join("blender_mcp");
        let creee = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&porte)
            .arg(&cible)
            .output()
            .unwrap();
        assert!(creee.status.success());
        assert!(porte.join("vole.png").is_file());
        assert!(image_rendue(rendus(), temp.path(), &resultat(&porte.join("vole.png"))).is_none());
    }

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
                Source::Installe {
                    arguments, absent, ..
                } => {
                    assert!(arguments.contains(&"mcp") && !absent.is_empty(), "{}", c.id);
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

    #[test]
    fn l_outil_d_unity_se_trouve_ou_le_hub_et_le_script_le_rangent() {
        let temp = tempfile::tempdir().unwrap();
        assert!(unity_installe(temp.path()).is_none());
        let hub = temp
            .path()
            .join("Packages")
            .join("UnityTechnologies.UnityHub_abc")
            .join("LocalCache")
            .join("Local")
            .join("Unity")
            .join("bin");
        fs::create_dir_all(&hub).unwrap();
        fs::write(hub.join("unity.exe"), "").unwrap();
        // Le dossier d'un autre paquet ne compte pas.
        let autre = temp
            .path()
            .join("Packages")
            .join("Autre_xyz")
            .join("LocalCache")
            .join("Local");
        fs::create_dir_all(autre.join("Unity").join("bin")).unwrap();
        assert_eq!(unity_installe(temp.path()), Some(hub.join("unity.exe")));
        let direct = temp.path().join("Unity").join("bin");
        fs::create_dir_all(&direct).unwrap();
        fs::write(direct.join("unity.exe"), "").unwrap();
        assert_eq!(unity_installe(temp.path()), Some(direct.join("unity.exe")));
    }

    #[test]
    fn la_selection_d_outils_d_unity_est_une_liste_sans_blanc() {
        assert!(
            OUTILS_UNITY
                .split(',')
                .all(|o| !o.is_empty() && !o.contains(char::is_whitespace))
        );
        // Ni la fermeture de l'éditeur, ni un menu au choix, ni la suppression d'un fichier, ni un paquet à ajouter.
        for dangereux in [
            "editor_quit",
            "editor_invoke_menu",
            "asset_delete",
            "package_add",
            "build_run",
        ] {
            assert!(!OUTILS_UNITY.split(',').any(|o| o == dangereux), "{dangereux}");
        }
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

    /// L'éditeur Unity ouvert sur un projet avec le paquet Pipeline : le vrai connecteur, ajouté par l'appli, offre sa
    /// sélection d'outils.
    #[test]
    #[ignore = "demande l'éditeur Unity ouvert sur un projet avec Pipeline"]
    fn le_connecteur_unity_s_ajoute_et_repond() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        installer(&dossier, "unity", "", |_, _| {}, || false).unwrap();
        let offerts = offerts(&dossier, "unity");
        assert!(offerts.iter().any(|n| n == "scene_get_hierarchy"));
        assert!(offerts.len() < 80, "{}", offerts.len());
        super::super::retirer(&dossier, "unity").unwrap();
        assert!(!racine(&dossier).exists());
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
