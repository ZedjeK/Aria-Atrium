//! Ranger les modèles de la 0.27 dans le dossier commun des applis Aria, que « Désinstaller » n'efface jamais. La
//! disposition des dossiers est gardée : la 0.27 retrouve ses modèles et ses réglages dès que le dossier commun est
//! ajouté à ses dossiers de modèles, ce qui est fait ici après une copie de son `config.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde_json::Value;

/// Windows : les deux chemins ne sont pas sur le même disque.
const AUTRE_DISQUE: i32 = 17;

/// Ce que le rangement a fait.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Bilan {
    /// Les fichiers déplacés : (ancien chemin, nouveau chemin).
    pub deplaces: Vec<(PathBuf, PathBuf)>,
    /// Ce qui est resté en place, avec la raison.
    pub restes: Vec<String>,
}

fn fichiers_de(dossier: &Path, profondeur: usize, trouves: &mut Vec<PathBuf>) {
    for entree in fs::read_dir(dossier).into_iter().flatten().flatten() {
        // Un lien n'est ni suivi ni déplacé.
        match entree.file_type() {
            Ok(genre) if genre.is_dir() && profondeur < 8 => {
                fichiers_de(&entree.path(), profondeur + 1, trouves);
            }
            Ok(genre) if genre.is_file() => trouves.push(entree.path()),
            _ => {}
        }
    }
}

/// Déplace un fichier ; d'un disque à un autre, il n'est retiré qu'une fois sa copie entière.
fn deplacer_fichier(de: &Path, vers: &Path) -> io::Result<()> {
    match fs::rename(de, vers) {
        Err(e) if e.raw_os_error() == Some(AUTRE_DISQUE) => {
            let mut partiel = vers.as_os_str().to_owned();
            partiel.push(".partiel");
            let partiel = PathBuf::from(partiel);
            let copie = fs::copy(de, &partiel)?;
            if copie != fs::metadata(de)?.len() {
                return Err(io::Error::other("copie incomplète"));
            }
            fs::rename(&partiel, vers)?;
            fs::remove_file(de)
        }
        autre => autre,
    }
}

/// Retire les dossiers vides laissés derrière ; un dossier qui contient encore quelque chose reste.
fn retirer_vides(dossier: &Path, profondeur: usize) {
    for entree in fs::read_dir(dossier).into_iter().flatten().flatten() {
        if profondeur < 8 && entree.file_type().is_ok_and(|t| t.is_dir()) {
            retirer_vides(&entree.path(), profondeur + 1);
        }
    }
    // `remove_dir` refuse un dossier non vide : c'est voulu, l'échec est sans conséquence.
    let _ = fs::remove_dir(dossier);
}

/// Déplace le contenu de `ancien` vers `commun`, sans jamais remplacer un fichier déjà là.
pub fn deplacer(ancien: &Path, commun: &Path) -> Bilan {
    let mut bilan = Bilan::default();
    // Un dossier qui n'est qu'un renvoi ailleurs : le vider déplacerait des fichiers rangés exprès hors de la 0.27.
    if fs::symlink_metadata(ancien).is_ok_and(|m| m.file_type().is_symlink()) {
        bilan
            .restes
            .push("le dossier des modèles est un lien ou une jonction : rien n'a été déplacé".to_owned());
        return bilan;
    }
    let mut fichiers = Vec::new();
    fichiers_de(ancien, 0, &mut fichiers);
    fichiers.sort();
    for de in fichiers {
        let Ok(relatif) = de.strip_prefix(ancien) else {
            continue;
        };
        let vers = commun.join(relatif);
        let nom = relatif.display().to_string();
        if vers.exists() {
            bilan.restes.push(format!(
                "{nom} : un fichier de ce nom est déjà dans le dossier commun"
            ));
            continue;
        }
        let resultat = vers
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| deplacer_fichier(&de, &vers));
        match resultat {
            Ok(()) => bilan.deplaces.push((de, vers)),
            Err(e) => bilan.restes.push(format!("{nom} : {e}")),
        }
    }
    retirer_vides(ancien, 0);
    bilan
}

/// Ajoute le dossier commun aux dossiers de modèles de la 0.27, après avoir gardé une copie de son `config.json`.
/// Rend faux s'il n'y a pas de 0.27 ou si le dossier y est déjà.
pub fn dire_a_la_0_27(dossier: &Dossier, commun: &Path, profil: &Path) -> Result<bool, String> {
    let fichier = crate::reprise::ancien_dossier(profil).join("config.json");
    let Ok(texte) = fs::read_to_string(&fichier) else {
        return Ok(false);
    };
    let mut config: Value =
        serde_json::from_str(&texte).map_err(|e| format!("config.json de la 0.27 illisible : {e}"))?;
    // « ~/… » : l'écriture que la 0.27 emploie pour le dossier de l'utilisateur.
    let chemin = commun.strip_prefix(profil).map_or_else(
        |_| commun.display().to_string(),
        |r| format!("~/{}", r.to_string_lossy().replace('\\', "/")),
    );
    let Some(dossiers) = config.get_mut("model_dirs").and_then(Value::as_array_mut) else {
        return Err("config.json de la 0.27 : pas de liste de dossiers de modèles".to_owned());
    };
    if dossiers.iter().any(|d| d.as_str() == Some(chemin.as_str())) {
        return Ok(false);
    }
    dossiers.push(Value::String(chemin));
    sauvegardes::sauvegarder(dossier, &fichier).map_err(|e| e.to_string())?;
    let texte = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
    ecrire_entier(&fichier, &texte).map_err(|e| e.to_string())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poser(chemin: &Path, contenu: &str) {
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, contenu).unwrap();
    }

    #[test]
    fn les_modeles_changent_de_dossier_sans_rien_remplacer() {
        let temp = tempfile::tempdir().unwrap();
        let (ancien, commun) = (temp.path().join("models"), temp.path().join("commun"));
        poser(&ancien.join("a").join("m.gguf"), "neuf");
        poser(&ancien.join("a").join("deja.gguf"), "ancien");
        poser(&commun.join("a").join("deja.gguf"), "en place");
        let bilan = deplacer(&ancien, &commun);
        assert_eq!(bilan.deplaces.len(), 1);
        assert_eq!(bilan.restes.len(), 1);
        assert_eq!(
            fs::read_to_string(commun.join("a").join("m.gguf")).unwrap(),
            "neuf"
        );
        assert_eq!(
            fs::read_to_string(commun.join("a").join("deja.gguf")).unwrap(),
            "en place"
        );
        assert_eq!(
            fs::read_to_string(ancien.join("a").join("deja.gguf")).unwrap(),
            "ancien"
        );
    }

    #[cfg(windows)]
    #[test]
    fn un_dossier_de_modeles_en_jonction_n_est_pas_vide() {
        let temp = tempfile::tempdir().unwrap();
        let ailleurs = temp.path().join("ailleurs");
        poser(&ailleurs.join("m.gguf"), "x");
        let jonction = temp.path().join("models");
        let creee = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&jonction)
            .arg(&ailleurs)
            .output()
            .unwrap();
        assert!(creee.status.success());
        let bilan = deplacer(&jonction, &temp.path().join("commun"));
        assert!(bilan.deplaces.is_empty() && bilan.restes.len() == 1);
        assert!(ailleurs.join("m.gguf").is_file());
    }

    #[test]
    fn la_0_27_apprend_le_nouveau_dossier_apres_une_copie_de_sa_configuration() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Atrium"));
        let config = crate::reprise::ancien_dossier(temp.path()).join("config.json");
        poser(&config, r#"{"model_dirs":["models"],"default_model":"x"}"#);
        let commun = temp.path().join(".Aria").join("modeles");
        assert!(dire_a_la_0_27(&dossier, &commun, temp.path()).unwrap());
        assert!(!dire_a_la_0_27(&dossier, &commun, temp.path()).unwrap());
        let relu: Value = serde_json::from_str(&fs::read_to_string(&config).unwrap()).unwrap();
        assert_eq!(relu["model_dirs"][1], "~/.Aria/modeles");
        assert_eq!(relu["default_model"], "x");
        assert_eq!(sauvegardes::lister(&dossier).len(), 1);
    }
}
