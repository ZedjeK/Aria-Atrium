//! Le compte Hugging Face, pour les dépôts qui demandent d'accepter leurs conditions. L'utilisateur colle lui-même un
//! jeton : il est chiffré par Windows, jamais rendu à l'interface, et envoyé à `huggingface.co` seulement. Le fichier
//! est ensuite pris à l'adresse temporaire que Hugging Face donne, sans le jeton. L'appli n'accepte aucune condition :
//! elle ouvre la page du dépôt dans le navigateur de l'utilisateur.

use std::io::Read;

use aria_coeur::donnees::Dossier;
use aria_coeur::http::ureq::Agent;
use aria_coeur::journal;
use aria_coeur::secrets::Coffre;
use serde::{Deserialize, Serialize};

use crate::decouvrir;
use crate::liens;
use crate::protection::Protection;

const SITE: &str = "https://huggingface.co";
const SECRET: &str = "huggingface";
const REPONSE_MAX: u64 = 256 * 1024;
const REDIRECTIONS_MAX: usize = 5;
pub const PAGE_JETONS: &str = "https://huggingface.co/settings/tokens";

#[derive(Serialize, Deserialize)]
struct Garde {
    jeton: String,
    compte: String,
}

/// Ce que l'interface sait du compte : son nom, jamais le jeton.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Compte {
    pub nom: Option<String>,
}

/// Ce que Hugging Face répond quand on lui demande un fichier d'un dépôt à conditions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    /// Le jeton est refusé.
    Jeton,
    /// Les conditions du dépôt ne sont pas acceptées par ce compte, ou le jeton n'a pas le droit de le lire.
    Conditions,
    Autre(String),
}

fn jeton_valide(jeton: &str) -> bool {
    jeton.len() <= 200
        && jeton
            .strip_prefix("hf_")
            .is_some_and(|reste| reste.len() >= 8 && reste.bytes().all(|c| c.is_ascii_alphanumeric()))
}

fn client() -> Agent {
    decouvrir::configuration()
        // Les redirections sont suivies à la main : le jeton ne doit jamais partir vers un autre site.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .build()
        .into()
}

fn lire(dossier: &Dossier) -> Option<Garde> {
    let texte = Coffre::du_dossier(dossier, &Protection).lire(SECRET).ok()??;
    serde_json::from_str(&texte).ok()
}

pub fn compte(dossier: &Dossier) -> Compte {
    Compte {
        nom: lire(dossier).map(|g| g.compte),
    }
}

/// Le jeton enregistré, pour l'envoyer à Hugging Face.
pub fn jeton(dossier: &Dossier) -> Option<String> {
    lire(dossier).map(|g| g.jeton)
}

/// Vérifie le jeton auprès de Hugging Face, puis le garde chiffré.
pub fn enregistrer(dossier: &Dossier, jeton: &str) -> Result<Compte, String> {
    let jeton = jeton.trim();
    if !jeton_valide(jeton) {
        return Err("ce n'est pas un jeton Hugging Face : il commence par « hf_ »".to_owned());
    }
    let mut reponse = client()
        .get(format!("{SITE}/api/whoami-v2"))
        .header("Authorization", format!("Bearer {jeton}"))
        .call()
        .map_err(|e| format!("Hugging Face injoignable : {e}"))?;
    if reponse.status().as_u16() == 401 {
        return Err("Hugging Face refuse ce jeton".to_owned());
    }
    if !reponse.status().is_success() {
        return Err(format!("Hugging Face répond {}", reponse.status().as_u16()));
    }
    let mut texte = String::new();
    reponse
        .body_mut()
        .as_reader()
        .take(REPONSE_MAX)
        .read_to_string(&mut texte)
        .map_err(|e| format!("réponse de Hugging Face illisible : {e}"))?;
    let nom: String = serde_json::from_str::<serde_json::Value>(&texte)
        .ok()
        .and_then(|v| v.get("name")?.as_str().map(str::to_owned))
        .ok_or_else(|| "réponse de Hugging Face illisible".to_owned())?
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect();
    let garde = serde_json::to_string(&Garde {
        jeton: jeton.to_owned(),
        compte: nom.clone(),
    })
    .map_err(|e| e.to_string())?;
    Coffre::du_dossier(dossier, &Protection)
        .enregistrer(SECRET, &garde)
        .map_err(|e| e.to_string())?;
    Ok(Compte { nom: Some(nom) })
}

pub fn oublier(dossier: &Dossier) -> Result<(), String> {
    Coffre::du_dossier(dossier, &Protection)
        .supprimer(SECRET)
        .map_err(|e| e.to_string())
}

#[derive(Debug, PartialEq, Eq)]
enum Etape {
    /// Encore chez Hugging Face : on continue avec le jeton.
    Suivre(String),
    /// Ailleurs : l'adresse temporaire du fichier, à prendre sans le jeton.
    Directe(String),
}

fn etape(statut: u16, ou: Option<&str>, code: Option<&str>) -> Result<Etape, Refus> {
    match statut {
        301 | 302 | 303 | 307 | 308 => {
            let ou = ou.ok_or_else(|| Refus::Autre("redirection sans adresse".to_owned()))?;
            if ou.starts_with('/') && !ou.starts_with("//") {
                Ok(Etape::Suivre(format!("{SITE}{ou}")))
            } else if ou.strip_prefix(SITE).is_some_and(|reste| reste.starts_with('/')) {
                Ok(Etape::Suivre(ou.to_owned()))
            } else if ou.starts_with("https://") {
                Ok(Etape::Directe(ou.to_owned()))
            } else {
                Err(Refus::Autre("redirection refusée".to_owned()))
            }
        }
        401 | 403 if code == Some("GatedRepo") || statut == 403 => Err(Refus::Conditions),
        401 => Err(Refus::Jeton),
        autre => Err(Refus::Autre(format!("Hugging Face répond {autre}"))),
    }
}

/// Où prendre un fichier d'un dépôt à conditions, et son empreinte SHA-256 si Hugging Face l'annonce avec lui.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direct {
    pub adresse: String,
    pub empreinte: Option<String>,
}

/// L'en-tête `X-Linked-ETag` d'un gros fichier est son SHA-256, entre guillemets.
fn empreinte_annoncee(entete: Option<&str>) -> Option<String> {
    let texte = entete?.trim().trim_matches('"');
    (texte.len() == 64 && texte.bytes().all(|c| c.is_ascii_hexdigit())).then(|| texte.to_ascii_lowercase())
}

/// L'adresse temporaire d'un fichier d'un dépôt à conditions. `adresse` est une adresse de fichier chez Hugging Face.
pub fn adresse_directe(adresse: &str, jeton: &str) -> Result<Direct, Refus> {
    let client = client();
    let mut adresse = adresse.to_owned();
    let mut empreinte = None;
    for _ in 0..REDIRECTIONS_MAX {
        if !adresse
            .strip_prefix(SITE)
            .is_some_and(|reste| reste.starts_with('/'))
        {
            return Err(Refus::Autre("adresse refusée".to_owned()));
        }
        let reponse = client
            .get(&adresse)
            .header("Authorization", format!("Bearer {jeton}"))
            // Un seul octet si jamais le fichier venait sans redirection.
            .header("Range", "bytes=0-0")
            .call()
            .map_err(|e| Refus::Autre(format!("Hugging Face injoignable : {e}")))?;
        let entete = |nom: &str| reponse.headers().get(nom).and_then(|v| v.to_str().ok());
        empreinte = empreinte.or_else(|| empreinte_annoncee(entete("x-linked-etag")));
        match etape(
            reponse.status().as_u16(),
            entete("location"),
            entete("x-error-code"),
        )? {
            Etape::Suivre(suite) => adresse = suite,
            Etape::Directe(adresse) => return Ok(Direct { adresse, empreinte }),
        }
    }
    Err(Refus::Autre("trop de redirections".to_owned()))
}

/// Note au journal un échec face à Hugging Face, et rend le résultat tel quel. Ni les mots cherchés ni le jeton
/// n'entrent dans `quoi`.
///
/// # Errors
/// Celle de `resultat`, inchangée.
pub fn noter_echec<T>(dossier: &Dossier, quoi: &str, resultat: Result<T, String>) -> Result<T, String> {
    resultat.inspect_err(|e| journal::consigner(dossier, "modele", &format!("{quoi} : {e}")))
}

/// Ouvre une page de Hugging Face dans le navigateur de l'utilisateur.
pub fn ouvrir_page(adresse: &str) -> Result<(), String> {
    if !adresse
        .strip_prefix(SITE)
        .is_some_and(|reste| reste.starts_with('/'))
    {
        return Err("adresse refusée".to_owned());
    }
    liens::ouvrir(adresse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_echec_est_note_au_journal_et_pas_une_reussite() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert_eq!(noter_echec(&dossier, "recherche ratée", Ok(1)), Ok(1));
        assert!(journal::lire(&dossier).is_empty());

        let rate: Result<(), String> = Err("Hugging Face injoignable".to_owned());
        assert_eq!(noter_echec(&dossier, "recherche ratée", rate.clone()), rate);
        let lignes = journal::lire(&dossier);
        assert_eq!(lignes.len(), 1);
        assert_eq!(lignes[0].bilan, "recherche ratée : Hugging Face injoignable");
    }

    #[test]
    fn le_jeton_ne_suit_que_les_redirections_de_hugging_face() {
        let suivre = |ou| etape(302, Some(ou), None);
        assert_eq!(
            suivre("/api/resolve-cache/x"),
            Ok(Etape::Suivre("https://huggingface.co/api/resolve-cache/x".into()))
        );
        assert_eq!(
            suivre("https://huggingface.co/a/b"),
            Ok(Etape::Suivre("https://huggingface.co/a/b".into()))
        );
        // Un autre site, même au nom ressemblant, ne reçoit pas le jeton.
        for ailleurs in [
            "https://us.aws.cdn.hf.co/f?sig=1",
            "https://huggingface.co.exemple.net/f",
        ] {
            assert_eq!(suivre(ailleurs), Ok(Etape::Directe(ailleurs.into())));
        }
        for refusee in ["http://huggingface.co/f", "//exemple.net/f", "f"] {
            assert!(suivre(refusee).is_err(), "{refusee}");
        }
    }

    /// Sans jeton, sur un dépôt public : le client lit la redirection au lieu de la suivre.
    #[test]
    #[ignore = "demande le réseau"]
    fn la_redirection_reelle_est_lue_sans_etre_suivie() {
        let reponse = client()
            .get(format!(
                "{SITE}/bartowski/SmolLM2-135M-Instruct-GGUF/resolve/main/SmolLM2-135M-Instruct-Q4_K_M.gguf"
            ))
            .header("Range", "bytes=0-0")
            .call()
            .unwrap();
        let ou = reponse.headers().get("location").and_then(|v| v.to_str().ok());
        let lue = etape(reponse.status().as_u16(), ou, None);
        assert!(
            matches!(lue, Ok(Etape::Directe(_))),
            "{} {lue:?}",
            reponse.status()
        );
        let annoncee = reponse
            .headers()
            .get("x-linked-etag")
            .and_then(|v| v.to_str().ok());
        assert!(empreinte_annoncee(annoncee).is_some(), "{annoncee:?}");
    }

    #[test]
    fn un_refus_dit_s_il_faut_les_conditions_ou_un_autre_jeton() {
        assert_eq!(etape(401, None, Some("GatedRepo")), Err(Refus::Conditions));
        assert_eq!(etape(403, None, None), Err(Refus::Conditions));
        assert_eq!(etape(401, None, None), Err(Refus::Jeton));
        assert!(matches!(etape(404, None, None), Err(Refus::Autre(_))));
    }

    #[test]
    fn l_empreinte_annoncee_avec_le_fichier_est_lue() {
        let sha = "2E8040ce".repeat(8);
        assert_eq!(
            empreinte_annoncee(Some(&format!("\"{sha}\""))),
            Some(sha.to_ascii_lowercase())
        );
        for autre in [None, Some(""), Some("\"abc\""), Some("W/\"1234\"")] {
            assert_eq!(empreinte_annoncee(autre), None, "{autre:?}");
        }
    }

    #[test]
    fn seul_un_jeton_bien_forme_part() {
        assert!(jeton_valide("hf_abcdEFGH1234"));
        for mauvais in ["", "hf_", "abcdEFGH1234", "hf_abc def gh", "hf_abcdefgh\r\nX: 1"] {
            assert!(!jeton_valide(mauvais), "{mauvais:?}");
        }
    }

    #[test]
    fn seule_une_page_de_hugging_face_s_ouvre() {
        for mauvaise in [
            "file:///C:/x",
            "https://exemple.net/",
            "https://huggingface.co.exemple.net/",
        ] {
            assert!(ouvrir_page(mauvaise).is_err(), "{mauvaise}");
        }
    }
}
