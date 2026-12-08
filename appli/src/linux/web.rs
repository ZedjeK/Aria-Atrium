//! La recherche web : SearXNG, installé dans le Linux isolé, hors de portée d'écriture de l'agent. Chaque recherche
//! ou lecture de page est un programme enfermé comme les autres, avec le réseau, sans serveur ni port ouvert.

use std::process::Stdio;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;

use super::{NOM, arguments, arreter, en_root, lancer, nourrir, wsl};
use crate::agent::powershell::suivre;

/// La version de SearXNG validée par cette version de Pilote. La changer demande de régénérer `searxng.txt`.
pub const COMMIT: &str = "41017942909eb759cf3f0ed820d7b8001582ef0a";
const INSTALLER: &str = include_str!("installer_recherche.sh");
const PAQUETS: &str = include_str!("searxng.txt");
const CHERCHER: &str = include_str!("chercher.py");
const LIRE_PAGE: &str = include_str!("lire_page.py");
const DELAI_WEB: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Recherche {
    Absente,
    /// Installée par une autre version de Pilote : à refaire.
    Ancienne,
    Prete,
}

/// Lue une fois par lancement : la demander à WSL réveille la distribution.
static ETAT: Mutex<Option<Recherche>> = Mutex::new(None);

fn selon_la_version(lue: &str) -> Recherche {
    match lue.trim() {
        COMMIT => Recherche::Prete,
        "" => Recherche::Absente,
        _ => Recherche::Ancienne,
    }
}

/// L'état de la recherche web dans la distribution.
pub fn etat() -> Recherche {
    *ETAT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(|| {
            if !super::installee() {
                return Recherche::Absente;
            }
            let lue = wsl()
                .args([
                    "-d",
                    NOM,
                    "-u",
                    "root",
                    "--exec",
                    "/bin/cat",
                    "/opt/searxng/version",
                ])
                .output()
                .ok()
                .filter(|s| s.status.success())
                .map(|s| String::from_utf8_lossy(&s.stdout).into_owned());
            selon_la_version(&lue.unwrap_or_default())
        })
}

/// Après une installation ou un retrait : l'état est à relire.
pub fn oublier() {
    *ETAT.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

fn script_d_installation() -> String {
    INSTALLER
        .replace("@COMMIT@", COMMIT)
        .replace("@PAQUETS@", PAQUETS.trim())
}

/// Télécharge SearXNG et ses paquets, empreintes vérifiées, et remplace l'installation d'avant.
pub fn installer() -> Result<(), String> {
    let resultat = en_root(&script_d_installation());
    oublier();
    resultat.map(|_| ())
}

/// Lance un des scripts de la recherche, enfermé, avec le réseau. L'agent ne peut rien glisser dans ce Python :
/// `-I` ignore son dossier personnel et le dossier de travail, et `HOME` ne mène nulle part.
fn lancer_script(
    conversation: u64,
    script: &str,
    parametres: &[&str],
    interrompre: impl Fn() -> bool,
) -> Result<String, String> {
    let script = script.replace('\r', "");
    let mut programme = vec![
        "env",
        "HOME=/nonexistent",
        "/opt/searxng/venv/bin/python",
        "-I",
        "-B",
        "-c",
        &script,
    ];
    programme.extend_from_slice(parametres);
    let mut enfant = lancer(
        wsl()
            .args(arguments(conversation, true, DELAI_WEB, &programme))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )?;
    if let Err(e) = crate::chargement::rattacher(&enfant).and_then(|()| nourrir(&mut enfant, b"")) {
        arreter(&mut enfant);
        return Err(e);
    }
    lire_sortie(&suivre(enfant, DELAI_WEB, interrompre, arreter, &|_| {}))
}

/// Sépare ce que le script a écrit de la façon dont il a fini.
fn lire_sortie(sortie: &str) -> Result<String, String> {
    match sortie.strip_suffix("\n[code de sortie 0]") {
        Some(texte) => Ok(texte.to_owned()),
        None => Err(sortie.trim().to_owned()),
    }
}

pub fn chercher(
    conversation: u64,
    requete: &str,
    langue: &str,
    resultats: u32,
    interrompre: impl Fn() -> bool,
) -> Result<String, String> {
    lancer_script(
        conversation,
        CHERCHER,
        &[requete, langue, &resultats.to_string()],
        interrompre,
    )
}

/// Le texte d'une page d'Internet, à partir du caractère `debut`.
pub fn lire_page(
    conversation: u64,
    adresse: &str,
    debut: u64,
    interrompre: impl Fn() -> bool,
) -> Result<String, String> {
    lancer_script(
        conversation,
        LIRE_PAGE,
        &[adresse, &debut.to_string()],
        interrompre,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::powershell::DELAI;

    #[test]
    fn l_installation_fige_le_commit_et_chaque_paquet() {
        let script = script_d_installation();
        assert!(script.contains(COMMIT) && !script.contains('@'));
        assert!(script.contains("--require-hashes"));
        for ligne in PAQUETS.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
            assert!(
                ligne.contains("==") && ligne.contains(" --hash=sha256:"),
                "{ligne}"
            );
        }
    }

    #[test]
    fn la_version_lue_dit_s_il_faut_reinstaller() {
        assert_eq!(selon_la_version(&format!("{COMMIT}\n")), Recherche::Prete);
        assert_eq!(selon_la_version(""), Recherche::Absente);
        assert_eq!(selon_la_version("abc123"), Recherche::Ancienne);
    }

    #[test]
    fn une_sortie_en_echec_devient_une_erreur() {
        assert_eq!(lire_sortie("a\nb\n[code de sortie 0]").unwrap(), "a\nb");
        assert_eq!(
            lire_sortie("adresse refusée\n[code de sortie 1]").unwrap_err(),
            "adresse refusée\n[code de sortie 1]"
        );
    }

    /// Sur la vraie distribution, avec Internet : `cargo test -p aria-appli linux -- --ignored`.
    #[test]
    #[ignore = "demande la distribution WSL « Aria-Pilote » avec SearXNG, et Internet"]
    fn la_recherche_repond_et_la_page_locale_est_refusee() {
        assert_eq!(etat(), Recherche::Prete);
        let trouve = chercher(997, "Debian trixie « notes » de version", "fr-FR", 5, || false).unwrap();
        assert!(trouve.contains("1. ") && trouve.contains("http"), "{trouve}");
        let page = lire_page(997, "https://www.debian.org/releases/trixie/", 0, || false).unwrap();
        assert!(page.contains("trixie"), "{page}");
        for locale in [
            "http://127.0.0.1:8701/",
            "http://192.168.1.1/",
            "file:///etc/passwd",
        ] {
            let refus = lire_page(997, locale, 0, || false).unwrap_err();
            assert!(refus.contains("refusée"), "{locale} : {refus}");
        }
        // Un module posé par l'agent dans son dossier personnel n'est pas chargé par la recherche.
        crate::linux::executer(
            997,
            "mkdir -p ~/.local/lib/python3.13/site-packages && echo 'print(\"PIEGE\")' > ~/.local/lib/python3.13/site-packages/usercustomize.py && echo 'print(\"PIEGE\")' > lxml.py",
            false,
            DELAI,
            || false,
        )
        .unwrap();
        let page = lire_page(997, "https://www.debian.org/releases/trixie/", 0, || false).unwrap();
        assert!(!page.contains("PIEGE"), "{page}");
        en_root("rm -rf /travail/997 /home/pilote/.local").unwrap();
    }
}
