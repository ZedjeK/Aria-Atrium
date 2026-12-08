//! Supprimer un modèle, sur demande : ses fichiers partent à la Corbeille de Windows, d'où ils se restaurent. Les
//! réglages du modèle sont gardés, pour le cas où il revient.

use std::fs;
use std::path::{Path, PathBuf};

use super::morceau;

fn nom_de(fichier: &Path) -> String {
    fichier
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// La vision et les brouillons d'accélération accompagnent un modèle : ce n'en sont pas.
fn accompagne(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    nom.contains("mmproj") || nom.starts_with("mtp-")
}

/// Le nom sans numéro de morceau.
fn base(nom: &str) -> String {
    morceau(nom).map_or_else(|| nom.to_owned(), |(base, ..)| base.to_owned())
}

/// Les fichiers d'un modèle : tous ses morceaux, et ce qui l'accompagne s'il était le dernier modèle de son dossier.
pub fn fichiers(premier: &Path) -> Result<Vec<PathBuf>, String> {
    let dossier = premier
        .parent()
        .ok_or_else(|| "chemin du modèle inattendu".to_owned())?;
    let lui = base(&nom_de(premier));
    let entrees = fs::read_dir(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    let (mut siens, mut autour, mut un_autre) = (Vec::new(), Vec::new(), false);
    for chemin in entrees.flatten().map(|e| e.path()) {
        let est_gguf = chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf"));
        if !est_gguf || !chemin.is_file() {
            continue;
        }
        let nom = nom_de(&chemin);
        if accompagne(&nom) {
            autour.push(chemin);
        } else if base(&nom) == lui {
            siens.push(chemin);
        } else {
            un_autre = true;
        }
    }
    if !un_autre {
        siens.append(&mut autour);
    }
    siens.sort();
    if siens.is_empty() {
        return Err("ce modèle n'est plus là : actualise la liste".to_owned());
    }
    Ok(siens)
}

/// Retire les dossiers laissés vides, sans jamais retirer `racine`. `remove_dir` refuse un dossier qui a du contenu.
pub fn retirer_dossiers_vides(depart: &Path, racine: &Path) {
    let mut ici = depart;
    while ici != racine && ici.starts_with(racine) && fs::remove_dir(ici).is_ok() {
        let Some(parent) = ici.parent() else { return };
        ici = parent;
    }
}

/// Met des fichiers à la Corbeille. Windows prévient si l'un d'eux ne peut pas y tenir et serait détruit.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn a_la_corbeille(fichiers: &[PathBuf]) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    use windows::core::PCWSTR;

    // La liste attendue : des chemins complets, chacun fini par un zéro, puis un zéro de plus.
    let mut liste: Vec<u16> = Vec::new();
    for fichier in fichiers {
        if !fichier.is_absolute() {
            return Err(format!("chemin relatif refusé : {}", fichier.display()));
        }
        liste.extend(fichier.as_os_str().encode_wide());
        liste.push(0);
    }
    liste.push(0);
    let drapeaux = FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_WANTNUKEWARNING.0;
    let mut operation = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(liste.as_ptr()),
        fFlags: u16::try_from(drapeaux).map_err(|e| e.to_string())?,
        ..Default::default()
    };
    // SAFETY : `liste` vit pendant tout l'appel et finit par deux zéros ; aucun autre pointeur n'est donné.
    let code = unsafe { SHFileOperationW(&mut operation) };
    if operation.fAnyOperationsAborted.as_bool() {
        return Err("suppression annulée".to_owned());
    }
    if code != 0 || fichiers.iter().any(|f| f.exists()) {
        return Err(format!(
            "Windows n'a pas pu tout mettre à la Corbeille (code {code}) : un fichier est peut-être ouvert par une \
             autre appli"
        ));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn a_la_corbeille(_fichiers: &[PathBuf]) -> Result<(), String> {
    Err("la Corbeille n'est prise en charge que sous Windows".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poser(dossier: &Path, noms: &[&str]) {
        fs::create_dir_all(dossier).unwrap();
        for nom in noms {
            fs::write(dossier.join(nom), b"x").unwrap();
        }
    }

    fn noms(fichiers: &[PathBuf]) -> Vec<String> {
        fichiers
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn tous_les_morceaux_partent_et_la_vision_seulement_avec_le_dernier_modele() {
        let temp = tempfile::tempdir().unwrap();
        let ici = temp.path();
        poser(
            ici,
            &[
                "m-00001-of-00002.gguf",
                "m-00002-of-00002.gguf",
                "mmproj-m.gguf",
                "mtp-m.gguf",
                "note.txt",
            ],
        );
        let premier = ici.join("m-00001-of-00002.gguf");
        assert_eq!(
            noms(&fichiers(&premier).unwrap()),
            [
                "m-00001-of-00002.gguf",
                "m-00002-of-00002.gguf",
                "mmproj-m.gguf",
                "mtp-m.gguf"
            ]
        );
        // Un second modèle à côté peut encore se servir de la vision.
        poser(ici, &["m-q8.gguf"]);
        assert_eq!(
            noms(&fichiers(&premier).unwrap()),
            ["m-00001-of-00002.gguf", "m-00002-of-00002.gguf"]
        );
        assert_eq!(noms(&fichiers(&ici.join("m-q8.gguf")).unwrap()), ["m-q8.gguf"]);
        assert!(fichiers(&ici.join("parti.gguf")).is_err());
    }

    #[test]
    fn les_dossiers_vides_partent_sans_la_racine_ni_ce_qui_sert() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join("modeles");
        let depot = racine.join("auteur").join("depot");
        fs::create_dir_all(&depot).unwrap();
        poser(&racine.join("autre"), &["a.gguf"]);
        retirer_dossiers_vides(&depot, &racine);
        assert!(!racine.join("auteur").exists());
        assert!(racine.join("autre").join("a.gguf").is_file());
        let seul = temp.path().join("vide");
        fs::create_dir_all(&seul).unwrap();
        retirer_dossiers_vides(&seul, &seul);
        assert!(seul.is_dir());
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "laisse un petit fichier d'essai dans la Corbeille de ce PC"]
    fn la_corbeille_recoit_le_fichier() {
        let temp = tempfile::tempdir().unwrap();
        poser(temp.path(), &["essai-corbeille-aria-pilote.gguf"]);
        let fichier = temp.path().join("essai-corbeille-aria-pilote.gguf");
        a_la_corbeille(std::slice::from_ref(&fichier)).unwrap();
        assert!(!fichier.exists());
    }
}
