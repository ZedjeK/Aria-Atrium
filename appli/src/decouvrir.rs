//! Chercher des modèles GGUF sur Hugging Face et les télécharger dans le dossier commun. Ce qui part : les mots
//! cherchés et le nom du dépôt ouvert. Chaque fichier est pris à un commit précis, avec la taille et l'empreinte que
//! Hugging Face annonce : elles prouvent qu'il est intact, pas qu'il est sain. Un dépôt à conditions demande en plus
//! le compte de l'utilisateur (`huggingface.rs`).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use aria_coeur::telechargement::{Attendu, telecharger, verifier};
use serde::Serialize;
use serde_json::Value;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::huggingface::{self, Refus};
use crate::modeles::morceau;

const SITE: &str = "https://huggingface.co";
const REPONSE_MAX: u64 = 8 * 1024 * 1024;
/// La place à laisser libre sur le disque après un téléchargement.
const MARGE: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Depot {
    pub id: String,
    pub telechargements: u64,
    pub aimes: u64,
    pub licence: Option<String>,
    /// Il faut un compte Hugging Face et accepter des conditions sur le site.
    pub restreint: bool,
    pub modifie: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fichier {
    /// Son chemin dans le dépôt.
    pub chemin: String,
    pub taille: u64,
    pub sha256: String,
}

/// Une version d'un modèle : un fichier, ou ses morceaux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub nom: String,
    pub taille: u64,
    pub fichiers: Vec<Fichier>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fiche {
    pub id: String,
    pub commit: String,
    pub restreint: bool,
    pub licence: Option<String>,
    pub contexte: Option<u64>,
    pub versions: Vec<Version>,
    /// Le fichier de vision le plus léger, s'il y en a.
    pub vision: Option<Fichier>,
}

/// « auteur/nom », sans rien qui puisse sortir d'un dossier ou changer l'adresse.
pub fn depot_valide(id: &str) -> bool {
    let segment = |s: &str| {
        !s.is_empty()
            && s.len() <= 96
            && !s.starts_with('.')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    };
    id.split_once('/')
        .is_some_and(|(auteur, nom)| segment(auteur) && segment(nom))
}

fn hexa(texte: &str, longueur: usize) -> bool {
    texte.len() == longueur && texte.bytes().all(|c| c.is_ascii_hexdigit())
}

/// Le nom sous lequel ranger un fichier du dépôt : le dernier segment, s'il est un `.gguf` sans piège.
fn nom_local(chemin: &str) -> Option<&str> {
    let nom = chemin.rsplit('/').next()?;
    let sain = nom.len() <= 200
        && !nom.starts_with('.')
        && nom.to_ascii_lowercase().ends_with(".gguf")
        && nom
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'+'));
    sain.then_some(nom)
}

fn encoder(texte: &str) -> String {
    texte
        .bytes()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~') {
                char::from(c).to_string()
            } else {
                format!("%{c:02X}")
            }
        })
        .collect()
}

/// La configuration des requêtes vers Hugging Face : HTTPS seulement, TLS et certificats de Windows.
// À remplacer par `aria_coeur::http::configuration()` avec le socle 2.5.0, comme dans `moteurs/publication.rs`.
pub(crate) fn configuration() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!("Aria-Pilote/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
}

fn lire_json(adresse: &str) -> Result<Value, String> {
    let client: Agent = configuration().build().into();
    let mut reponse = client
        .get(adresse)
        .call()
        .map_err(|e| format!("Hugging Face injoignable : {e}"))?;
    let mut texte = String::new();
    reponse
        .body_mut()
        .as_reader()
        .take(REPONSE_MAX)
        .read_to_string(&mut texte)
        .map_err(|e| format!("réponse de Hugging Face illisible : {e}"))?;
    serde_json::from_str(&texte).map_err(|e| format!("réponse de Hugging Face illisible : {e}"))
}

fn licence_de(valeur: &Value) -> Option<String> {
    valeur
        .get("tags")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .find_map(|t| t.strip_prefix("license:"))
        .map(str::to_owned)
}

/// `gated` vaut `false`, « auto » ou « manual ».
fn restreint(valeur: &Value) -> bool {
    valeur.get("gated").is_some_and(|g| g.as_bool() != Some(false))
}

fn depots(reponse: &Value) -> Vec<Depot> {
    let nombre = |v: &Value, cle: &str| v.get(cle).and_then(Value::as_u64).unwrap_or(0);
    reponse
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = v.get("id")?.as_str()?;
            depot_valide(id).then(|| Depot {
                id: id.to_owned(),
                telechargements: nombre(v, "downloads"),
                aimes: nombre(v, "likes"),
                licence: licence_de(v),
                restreint: restreint(v),
                modifie: v
                    .get("lastModified")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

/// Les dépôts GGUF qui répondent aux mots, les plus téléchargés d'abord.
pub fn chercher(texte: &str) -> Result<Vec<Depot>, String> {
    let texte: String = texte.trim().chars().take(100).collect();
    let mut adresse = format!("{SITE}/api/models?filter=gguf&sort=downloads&direction=-1&limit=25");
    for champ in ["downloads", "likes", "gated", "tags", "lastModified"] {
        adresse.push_str(&format!("&expand%5B%5D={champ}"));
    }
    if !texte.is_empty() {
        adresse.push_str(&format!("&search={}", encoder(&texte)));
    }
    Ok(depots(&lire_json(&adresse)?))
}

/// L'empreinte d'un fichier dans la liste du dépôt. Un dépôt à conditions la cache par des astérisques à qui n'est
/// pas identifié : elle est alors vide ici, et demandée avec le fichier au moment de le télécharger.
fn empreinte_listee(oid: &str) -> Option<String> {
    if hexa(oid, 64) {
        Some(oid.to_owned())
    } else {
        (oid.len() == 64 && oid.bytes().all(|c| c == b'*')).then(String::new)
    }
}

/// Les fichiers GGUF d'un dépôt, rangés en versions ; les morceaux d'un même modèle sont réunis.
fn versions(arbre: &Value) -> (Vec<Version>, Option<Fichier>) {
    let fichiers = arbre.as_array().into_iter().flatten().filter_map(|v| {
        let chemin = v.get("path")?.as_str()?;
        let lfs = v.get("lfs")?;
        let sha256 = empreinte_listee(lfs.get("oid")?.as_str()?)?;
        let taille = lfs.get("size")?.as_u64()?;
        nom_local(chemin).is_some().then(|| Fichier {
            chemin: chemin.to_owned(),
            taille,
            sha256,
        })
    });
    // Nom sans numéro de morceau → (fichiers, nombre attendu).
    let mut groupes: BTreeMap<String, (Vec<Fichier>, u32)> = BTreeMap::new();
    let mut visions = Vec::new();
    for fichier in fichiers {
        let Some(nom) = nom_local(&fichier.chemin) else {
            continue;
        };
        let nom = nom[..nom.len() - ".gguf".len()].to_owned();
        let minuscules = nom.to_ascii_lowercase();
        if minuscules.contains("mmproj") {
            visions.push(fichier);
            continue;
        }
        if minuscules.contains("imatrix") || minuscules.starts_with("mtp-") {
            continue;
        }
        let (base, attendus) = match morceau(&nom) {
            Some((base, _, total)) => (base.to_owned(), total),
            None => (nom, 1),
        };
        let groupe = groupes.entry(base).or_insert((Vec::new(), attendus));
        groupe.0.push(fichier);
    }
    let mut versions: Vec<Version> = groupes
        .into_iter()
        .filter(|(_, (fichiers, attendus))| u32::try_from(fichiers.len()) == Ok(*attendus))
        .map(|(nom, (mut fichiers, _))| {
            fichiers.sort_by(|a, b| a.chemin.cmp(&b.chemin));
            Version {
                nom,
                taille: fichiers.iter().map(|f| f.taille).sum(),
                fichiers,
            }
        })
        .collect();
    versions.sort_by_key(|v| v.taille);
    visions.sort_by_key(|f| f.taille);
    (versions, visions.into_iter().next())
}

/// La fiche d'un dépôt à son commit actuel, ou à `commit`.
pub fn fiche(depot: &str, commit: Option<&str>) -> Result<Fiche, String> {
    if !depot_valide(depot) || commit.is_some_and(|c| !hexa(c, 40)) {
        return Err("dépôt refusé".to_owned());
    }
    let infos = lire_json(&format!("{SITE}/api/models/{depot}"))?;
    let commit = match commit {
        Some(c) => c.to_owned(),
        None => infos
            .get("sha")
            .and_then(Value::as_str)
            .filter(|c| hexa(c, 40))
            .ok_or_else(|| "Hugging Face n'annonce pas la version de ce dépôt".to_owned())?
            .to_owned(),
    };
    let arbre = lire_json(&format!("{SITE}/api/models/{depot}/tree/{commit}?recursive=true"))?;
    let (versions, vision) = versions(&arbre);
    Ok(Fiche {
        id: depot.to_owned(),
        commit,
        restreint: restreint(&infos),
        licence: licence_de(&infos),
        contexte: infos
            .get("gguf")
            .and_then(|g| g.get("context_length"))
            .and_then(Value::as_u64),
        versions,
        vision,
    })
}

/// Les octets libres sur le disque qui porte `dossier` (ou son premier parent qui existe).
#[cfg(windows)]
#[allow(unsafe_code)]
fn place_libre(dossier: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::PCWSTR;

    let existant = dossier.ancestors().find(|p| p.is_dir())?;
    let chemin: Vec<u16> = existant.as_os_str().encode_wide().chain([0]).collect();
    let mut libre = 0u64;
    // SAFETY : `chemin` se termine par un zéro et vit pendant l'appel ; `libre` est une variable locale valide où
    // Windows écrit un entier.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(chemin.as_ptr()), Some(&raw mut libre), None, None) }.ok()?;
    Some(libre)
}

#[cfg(not(windows))]
fn place_libre(_: &Path) -> Option<u64> {
    None
}

/// La mémoire de la carte graphique, en octets, si `nvidia-smi` la donne.
pub fn memoire_carte() -> Option<u64> {
    let windows = std::env::var_os("SystemRoot")?;
    let mut commande = Command::new(PathBuf::from(windows).join(r"System32\nvidia-smi.exe"));
    commande.args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console.
        commande.creation_flags(0x0800_0000);
    }
    let sortie = commande.output().ok().filter(|s| s.status.success())?;
    let mo: u64 = String::from_utf8_lossy(&sortie.stdout)
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()?;
    Some(mo * 1024 * 1024)
}

fn adresse_du_fichier(fiche: &Fiche, fichier: &Fichier) -> String {
    format!("{SITE}/{}/resolve/{}/{}", fiche.id, fiche.commit, fichier.chemin)
}

fn refus_lisible(refus: Refus) -> String {
    match refus {
        Refus::Jeton => "Hugging Face refuse ton jeton : enregistres-en un nouveau".to_owned(),
        Refus::Conditions => {
            "accepte les conditions sur la page du dépôt (jeton de type « Read »), puis recommence".to_owned()
        }
        Refus::Autre(e) => e,
    }
}

/// Ce que Hugging Face permet à ce compte sur un dépôt à conditions, demandé avant de télécharger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Acces {
    Ouvert,
    Conditions,
    Jeton,
}

pub fn acces(fiche: &Fiche, jeton: Option<&str>) -> Result<Acces, String> {
    let Some(jeton) = jeton else {
        return Ok(Acces::Jeton);
    };
    let fichier = fiche
        .versions
        .first()
        .and_then(|v| v.fichiers.first())
        .ok_or_else(|| "aucun fichier à télécharger".to_owned())?;
    match huggingface::adresse_directe(&adresse_du_fichier(fiche, fichier), jeton) {
        Ok(_) => Ok(Acces::Ouvert),
        Err(Refus::Conditions) => Ok(Acces::Conditions),
        Err(Refus::Jeton) => Ok(Acces::Jeton),
        Err(Refus::Autre(e)) => Err(e),
    }
}

/// Télécharge une version (et la vision si demandée) dans `modeles\auteur\nom`. Un fichier déjà là et intact est
/// gardé ; un fichier différent du même nom n'est jamais remplacé. Rend le dossier.
pub fn telecharger_version(
    modeles: &Path,
    fiche: &Fiche,
    version: &str,
    vision: bool,
    jeton: Option<&str>,
    avancer: impl Fn(f64, &str),
    annulee: impl Fn() -> bool,
) -> Result<PathBuf, String> {
    if fiche.restreint && jeton.is_none() {
        return Err("ce dépôt demande ton compte Hugging Face : ajoute d'abord ton jeton".to_owned());
    }
    let choisie = fiche
        .versions
        .iter()
        .find(|v| v.nom == version)
        .ok_or_else(|| "cette version n'est plus dans le dépôt".to_owned())?;
    let (auteur, nom) = fiche
        .id
        .split_once('/')
        .ok_or_else(|| "dépôt refusé".to_owned())?;
    let dossier = modeles.join(auteur).join(nom);
    let mut fichiers: Vec<&Fichier> = choisie.fichiers.iter().collect();
    if vision && let Some(v) = &fiche.vision {
        fichiers.push(v);
    }
    let total: u64 = fichiers.iter().map(|f| f.taille).sum::<u64>().max(1);
    if place_libre(&dossier).is_some_and(|libre| libre < total.saturating_add(MARGE)) {
        return Err("pas assez de place sur le disque (2 Go de marge compris)".to_owned());
    }
    let mut deja = 0;
    for fichier in fichiers {
        let nom_fichier = nom_local(&fichier.chemin).ok_or_else(|| "nom de fichier refusé".to_owned())?;
        let cible = dossier.join(nom_fichier);
        let mut attendu = Attendu {
            adresse: adresse_du_fichier(fiche, fichier),
            taille: fichier.taille,
            sha256: fichier.sha256.clone(),
        };
        // Dépôt à conditions : le jeton sert à obtenir l'adresse temporaire, juste avant de s'en servir, et
        // l'empreinte si la liste la cachait.
        if fiche.restreint
            && let Some(jeton) = jeton
        {
            let direct = huggingface::adresse_directe(&attendu.adresse, jeton).map_err(refus_lisible)?;
            attendu.adresse = direct.adresse;
            if attendu.sha256.is_empty() {
                attendu.sha256 = direct.empreinte.unwrap_or_default();
            }
        }
        if attendu.sha256.is_empty() {
            return Err(
                "Hugging Face n'annonce pas l'empreinte de ce fichier : il n'est pas téléchargé".to_owned(),
            );
        }
        if cible.exists() {
            avancer(deja as f64 / total as f64, "vérification d'un fichier déjà là");
            verifier(&cible, &attendu)
                .map_err(|_| format!("un fichier différent porte déjà ce nom : {}", cible.display()))?;
        } else {
            telecharger(
                &attendu,
                &cible,
                |recu, _| avancer((deja + recu) as f64 / total as f64, nom_fichier),
                &annulee,
            )?;
        }
        deja += fichier.taille;
    }
    Ok(dossier)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn un_nom_qui_sortirait_du_dossier_ou_de_l_adresse_est_refuse() {
        assert!(depot_valide("bartowski/SmolLM2-135M-Instruct-GGUF"));
        for mauvais in ["x", "a/b/c", "../b", "a/..", "a /b", "a/b?x=1", "a/", ".a/b"] {
            assert!(!depot_valide(mauvais), "{mauvais}");
        }
        assert_eq!(nom_local("BF16/m-1.gguf"), Some("m-1.gguf"));
        for mauvais in ["a/..", "a\\..\\x.gguf", "x.exe", ".cache.gguf", "a b.gguf", ""] {
            assert!(nom_local(mauvais).is_none(), "{mauvais}");
        }
    }

    #[test]
    fn les_morceaux_sont_reunis_et_la_vision_est_a_part() {
        let f = |chemin: &str, taille: u64| json!({ "path": chemin, "lfs": { "oid": "a".repeat(64), "size": taille } });
        let arbre = json!([
            f("m-Q8_0.gguf", 80),
            f("Q4/m-Q4-00002-of-00002.gguf", 20),
            f("Q4/m-Q4-00001-of-00002.gguf", 20),
            f("incomplet-00001-of-00003.gguf", 5),
            f("mmproj-F16.gguf", 9),
            f("mmproj-BF16.gguf", 7),
            f("imatrix.gguf", 1),
            { "path": "README.md", "size": 3 },
        ]);
        let (versions, vision) = versions(&arbre);
        let noms: Vec<(&str, u64, usize)> = versions
            .iter()
            .map(|v| (v.nom.as_str(), v.taille, v.fichiers.len()))
            .collect();
        assert_eq!(noms, [("m-Q4", 40, 2), ("m-Q8_0", 80, 1)]);
        assert_eq!(vision.map(|v| v.chemin), Some("mmproj-BF16.gguf".to_owned()));
    }

    #[test]
    fn un_depot_a_conditions_montre_ses_versions_meme_empreintes_cachees() {
        let f = |chemin: &str, oid: String| json!({ "path": chemin, "lfs": { "oid": oid, "size": 7 } });
        let (versions, _) = versions(&json!([
            f("m-Q4.gguf", "*".repeat(64)),
            f("m-Q8.gguf", "x".repeat(64))
        ]));
        assert_eq!(versions.len(), 1);
        assert_eq!(versions.first().map(|v| v.fichiers[0].sha256.as_str()), Some(""));
    }

    /// Le dépôt qui a montré le défaut, lu sans compte.
    #[test]
    #[ignore = "demande le réseau"]
    fn un_vrai_depot_a_conditions_a_des_versions() {
        let fiche = fiche("heabsy/Qwen4-35B-A3B-Uncensored-GGUF", None).unwrap();
        assert!(fiche.restreint);
        assert!(fiche.versions.len() > 10, "{}", fiche.versions.len());
        assert!(fiche.vision.is_some());
    }

    #[test]
    fn la_liste_des_depots_se_lit_et_dit_s_il_faut_un_compte() {
        let reponse = json!([
            { "id": "a/b", "downloads": 5, "likes": 2, "gated": false, "tags": ["gguf", "license:mit"] },
            { "id": "c/d", "gated": "manual" },
            { "id": "pas valide" },
        ]);
        let lus = depots(&reponse);
        assert_eq!(lus.len(), 2);
        assert_eq!(
            (lus[0].licence.as_deref(), lus[0].restreint),
            (Some("mit"), false)
        );
        assert!(lus[1].restreint);
    }

    #[test]
    fn les_mots_cherches_ne_changent_pas_l_adresse() {
        assert_eq!(encoder("a b&limit=999#é"), "a%20b%26limit%3D999%23%C3%A9");
    }

    #[test]
    fn un_fichier_different_deja_la_n_est_pas_remplace() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = temp.path().join("a").join("b");
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("m.gguf"), "le mien").unwrap();
        let fichier = Fichier {
            chemin: "m.gguf".into(),
            taille: 3,
            sha256: "0".repeat(64),
        };
        let fiche = Fiche {
            id: "a/b".into(),
            commit: "1".repeat(40),
            restreint: false,
            licence: None,
            contexte: None,
            versions: vec![Version {
                nom: "m".into(),
                taille: 3,
                fichiers: vec![fichier],
            }],
            vision: None,
        };
        let erreur =
            telecharger_version(temp.path(), &fiche, "m", true, None, |_, _| {}, || false).unwrap_err();
        assert!(erreur.contains("porte déjà ce nom"), "{erreur}");
        assert_eq!(
            std::fs::read_to_string(dossier.join("m.gguf")).unwrap(),
            "le mien"
        );
    }
}
