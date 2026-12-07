//! Ce que les deux dépôts de moteurs ont publié : la version à suivre, et ses fichiers avec leur taille et leur
//! empreinte. La règle des versions est dans docs\FICHE.md, « Mise à jour des moteurs ».

use std::io::Read;
use std::time::Duration;

use aria_coeur::mises_a_jour::{Version, lire_sha256, lire_version};
use aria_coeur::telechargement::Attendu;
use serde_json::Value;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Un moteur suivi par Pilote. La source est fixée ici, dans l'exe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moteur {
    /// Le nom de son dossier dans le dossier commun.
    pub id: &'static str,
    pub nom: &'static str,
    depot: &'static str,
}

pub const LLAMA: Moteur = Moteur {
    id: "llama-cpp",
    nom: "llama.cpp",
    depot: "ggml-org/llama.cpp",
};
pub const PRISM: Moteur = Moteur {
    id: "llama-prism",
    nom: "Fork PrismML",
    depot: "PrismML-Eng/llama.cpp",
};
pub const MOTEURS: [Moteur; 2] = [LLAMA, PRISM];

/// La plus haute version majeure que cette version de Pilote a validée.
pub const MAJEURE_ACCEPTEE: u32 = 1;
/// La build de llama.cpp v1.0.0 : le fork de PrismML hérite de la majeure de la build sur laquelle il est fondé.
const BUILD_V1: u32 = 12359;
/// Les binaires pour une carte NVIDIA, et leur runtime CUDA.
const VARIANTE: &str = "bin-win-cuda-12.4-x64.zip";
const RUNTIME: &str = "cudart-llama-bin-win-cuda-12.4-x64.zip";

/// La dernière version stable d'un moteur. `fichiers` est vide pour une majeure non validée : rien n'est à prendre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Publication {
    pub version: Version,
    pub fichiers: Vec<Attendu>,
}

/// La version telle qu'on la montre : « v1.1.1 » pour llama.cpp, « b12303 » pour le fork.
pub fn afficher(moteur: Moteur, (majeure, mineure, correctif): Version) -> String {
    if moteur == PRISM {
        format!("b{mineure}")
    } else {
        format!("v{majeure}.{mineure}.{correctif}")
    }
}

/// « v1.1.1 », l'étiquette d'une release stable de llama.cpp → (1, 1, 1). Le socle lit « X.Y.Z », sans le « v ».
fn version_stable(etiquette: &str) -> Option<Version> {
    lire_version(etiquette.strip_prefix('v')?)
}

/// « prism-b12303-ba8becb » → 12303.
fn build_prism(etiquette: &str) -> Option<u32> {
    etiquette.strip_prefix("prism-b")?.split('-').next()?.parse().ok()
}

/// La version d'une build du fork : majeure héritée, puis numéro de build. `suivante` est la première build de la
/// majeure qui suit celle que Pilote accepte, quand elle est sortie.
fn version_prism(build: u32, suivante: Option<u32>) -> Version {
    let majeure = if suivante.is_some_and(|premiere| build >= premiere) {
        MAJEURE_ACCEPTEE + 1
    } else {
        u32::from(build >= BUILD_V1)
    };
    (majeure, build, 0)
}

fn etiquette(release: &Value) -> Result<&str, String> {
    release
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or_else(|| "réponse de GitHub sans numéro de version".to_owned())
}

/// Un fichier d'une release : son adresse doit être celle du dépôt suivi, et son empreinte annoncée.
fn fichier(release: &Value, moteur: Moteur, nom: &str) -> Result<Attendu, String> {
    let prefixe = format!(
        "https://github.com/{}/releases/download/{}/",
        moteur.depot,
        etiquette(release)?
    );
    let asset = release
        .get("assets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|a| a.get("name").and_then(Value::as_str) == Some(nom))
        .ok_or_else(|| format!("{} : le fichier {nom} n'est pas (encore) publié", moteur.nom))?;
    let texte = |cle: &str| asset.get(cle).and_then(Value::as_str);
    let adresse = texte("browser_download_url")
        .filter(|a| a.starts_with(&prefixe))
        .ok_or_else(|| format!("{nom} : adresse de téléchargement refusée"))?;
    let sha256 = texte("digest")
        .and_then(lire_sha256)
        .ok_or_else(|| format!("{nom} : GitHub n'annonce pas d'empreinte, fichier refusé"))?;
    let taille = asset
        .get("size")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{nom} : taille inconnue"))?;
    Ok(Attendu {
        adresse: adresse.to_owned(),
        taille,
        sha256,
    })
}

/// Le texte d'une adresse HTTPS, borné à 4 Mo.
// À remplacer par `aria_coeur::http` avec le socle 2.5.0. D'ici là, le TLS de Windows est choisi explicitement :
// celui par défaut d'`ureq` n'est pas compilé et ferait planter l'appli à la première requête.
fn lire(adresse: &str) -> Result<String, String> {
    let client: Agent = Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(concat!("Aria-Pilote/", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut reponse = client
        .get(adresse)
        .call()
        .map_err(|e| format!("GitHub injoignable : {e}"))?;
    let mut texte = String::new();
    reponse
        .body_mut()
        .as_reader()
        .take(4 * 1024 * 1024)
        .read_to_string(&mut texte)
        .map_err(|e| format!("réponse de GitHub illisible : {e}"))?;
    Ok(texte)
}

fn release(moteur: Moteur, quelle: &str) -> Result<Value, String> {
    let adresse = format!("https://api.github.com/repos/{}/releases/{quelle}", moteur.depot);
    serde_json::from_str(&lire(&adresse)?).map_err(|e| format!("réponse de GitHub illisible : {e}"))
}

/// La build « bNNNN » qu'une release stable de llama.cpp désigne dans `nightly-tag.txt`.
fn build_de(stable: &Value) -> Result<(String, u32), String> {
    let annonce = fichier(stable, LLAMA, "nightly-tag.txt")?;
    let texte = lire(&annonce.adresse)?;
    let nom = texte.trim();
    let numero = nom
        .strip_prefix('b')
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| "llama.cpp : build de la release illisible".to_owned())?;
    Ok((nom.to_owned(), numero))
}

/// La dernière release stable de llama.cpp.
pub fn chercher_llama() -> Result<Publication, String> {
    let stable = release(LLAMA, "latest")?;
    let version = version_stable(etiquette(&stable)?)
        .ok_or_else(|| "llama.cpp : numéro de version illisible".to_owned())?;
    if version.0 > MAJEURE_ACCEPTEE {
        return Ok(Publication {
            version,
            fichiers: Vec::new(),
        });
    }
    let (nom, _) = build_de(&stable)?;
    let build = release(LLAMA, &format!("tags/{nom}"))?;
    Ok(Publication {
        version,
        fichiers: vec![
            fichier(&build, LLAMA, &format!("llama-{nom}-{VARIANTE}"))?,
            fichier(&build, LLAMA, RUNTIME)?,
        ],
    })
}

/// La dernière release du fork. `majeure_llama` est celle de la dernière release stable de llama.cpp : sans elle,
/// on ne sait pas dire si le fork est passé à une majeure non validée, et rien n'est proposé.
pub fn chercher_prism(majeure_llama: u32) -> Result<Publication, String> {
    let suivante = if majeure_llama > MAJEURE_ACCEPTEE {
        let premiere = release(LLAMA, &format!("tags/v{}.0.0", MAJEURE_ACCEPTEE + 1))?;
        Some(build_de(&premiere)?.1)
    } else {
        None
    };
    let derniere = release(PRISM, "latest")?;
    let nom = etiquette(&derniere)?;
    let build = build_prism(nom).ok_or_else(|| "fork PrismML : numéro de version illisible".to_owned())?;
    let version = version_prism(build, suivante);
    let fichiers = if version.0 > MAJEURE_ACCEPTEE {
        Vec::new()
    } else {
        vec![
            fichier(&derniere, PRISM, &format!("llama-{nom}-{VARIANTE}"))?,
            fichier(&derniere, PRISM, RUNTIME)?,
        ]
    };
    Ok(Publication { version, fichiers })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn publiee(adresse: &str, digest: Option<&str>) -> Value {
        json!({
            "tag_name": "b100",
            "assets": [{ "name": "a.zip", "size": 12, "browser_download_url": adresse, "digest": digest }]
        })
    }

    const BONNE: &str = "https://github.com/ggml-org/llama.cpp/releases/download/b100/a.zip";

    #[test]
    fn un_fichier_publie_donne_son_adresse_sa_taille_et_son_empreinte() {
        let digest = format!("sha256:{}", "ab".repeat(32));
        let attendu = fichier(&publiee(BONNE, Some(&digest)), LLAMA, "a.zip").unwrap();
        assert_eq!(attendu.adresse, BONNE);
        assert_eq!(attendu.taille, 12);
        assert_eq!(attendu.sha256, "ab".repeat(32));
    }

    #[test]
    fn un_fichier_d_un_autre_depot_ou_sans_empreinte_est_refuse() {
        let digest = format!("sha256:{}", "ab".repeat(32));
        let ailleurs = "https://github.com/quelqu-un/llama.cpp/releases/download/b100/a.zip";
        assert!(fichier(&publiee(ailleurs, Some(&digest)), LLAMA, "a.zip").is_err());
        assert!(fichier(&publiee(BONNE, None), LLAMA, "a.zip").is_err());
        assert!(fichier(&publiee(BONNE, Some(&digest)), LLAMA, "b.zip").is_err());
    }

    #[test]
    fn l_etiquette_d_une_release_stable_se_lit_avec_son_v() {
        assert_eq!(version_stable("v1.1.1"), Some((1, 1, 1)));
        assert_eq!(version_stable("b12977"), None);
        assert_eq!(version_stable("1.1.1"), None);
    }

    #[test]
    fn la_build_du_fork_se_lit_dans_son_etiquette() {
        assert_eq!(build_prism("prism-b12303-ba8becb"), Some(12303));
        assert_eq!(build_prism("v1.1.1"), None);
    }

    #[test]
    fn le_fork_herite_de_la_majeure_de_sa_build() {
        assert_eq!(version_prism(12303, None), (0, 12303, 0));
        assert_eq!(version_prism(BUILD_V1, None), (1, BUILD_V1, 0));
        assert_eq!(version_prism(15000, Some(14000)), (2, 15000, 0));
        assert_eq!(version_prism(13000, Some(14000)), (1, 13000, 0));
    }

    #[test]
    fn chaque_moteur_montre_sa_version_a_sa_facon() {
        assert_eq!(afficher(LLAMA, (1, 1, 1)), "v1.1.1");
        assert_eq!(afficher(PRISM, (0, 12303, 0)), "b12303");
    }
}
