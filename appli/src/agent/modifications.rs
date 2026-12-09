//! Ce que l'agent a écrit dans une conversation, pour pouvoir l'annuler : l'état d'avant est copié dans les
//! sauvegardes du socle. Rien n'est supprimé : annuler une création met le fichier de côté.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

const FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Modification {
    pub numero: u32,
    /// Chemin complet du fichier.
    pub chemin: String,
    /// Chemin montré, relatif au dossier de travail.
    pub nom: String,
    /// La copie de l'état d'avant ; absente pour un fichier créé.
    pub avant: Option<String>,
    /// L'empreinte de ce que l'agent a écrit : un fichier retouché depuis n'est pas écrasé par l'annulation.
    empreinte: String,
    pub annulee: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Registre {
    format: u32,
    modifications: Vec<Modification>,
}

fn chemin(dossier: &Dossier, conversation: u64) -> PathBuf {
    dossier
        .racine()
        .join("conversations")
        .join(format!("{conversation}-modifications.json"))
}

fn empreinte(contenu: &[u8]) -> String {
    Sha1::digest(contenu).iter().map(|o| format!("{o:02x}")).collect()
}

fn lire(dossier: &Dossier, conversation: u64) -> Result<Registre, String> {
    let chemin = chemin(dossier, conversation);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Registre {
                format: FORMAT,
                ..Registre::default()
            });
        }
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    serde_json::from_str::<Registre>(&texte)
        .ok()
        .filter(|r| r.format == FORMAT)
        .ok_or_else(|| format!("{} est illisible", chemin.display()))
}

fn ecrire_registre(dossier: &Dossier, conversation: u64, registre: &Registre) -> Result<(), String> {
    let texte = serde_json::to_vec_pretty(registre).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin(dossier, conversation), &texte).map_err(|e| e.to_string())
}

pub fn lister(dossier: &Dossier, conversation: u64) -> Result<Vec<Modification>, String> {
    Ok(lire(dossier, conversation)?.modifications)
}

/// Écrit un fichier de l'utilisateur après avoir gardé son état d'avant, et rend le numéro de la modification.
pub fn ecrire(
    dossier: &Dossier,
    conversation: u64,
    fichier: &Path,
    nom: &str,
    contenu: &str,
) -> Result<u32, String> {
    let mut registre = lire(dossier, conversation)?;
    let avant = if fichier.exists() {
        // Sans copie, rien n'est écrit.
        Some(sauvegardes::sauvegarder(dossier, fichier).map_err(|e| e.to_string())?)
    } else {
        None
    };
    ecrire_entier(fichier, contenu.as_bytes()).map_err(|e| e.to_string())?;
    let numero = registre.modifications.last().map_or(1, |m| m.numero + 1);
    registre.modifications.push(Modification {
        numero,
        chemin: fichier.display().to_string(),
        nom: nom.to_owned(),
        avant: avant.map(|p| p.display().to_string()),
        empreinte: empreinte(contenu.as_bytes()),
        annulee: false,
    });
    ecrire_registre(dossier, conversation, &registre)?;
    Ok(numero)
}

/// Remet l'état d'avant une modification. Refusé si le fichier a changé depuis : le travail fait après serait perdu.
pub fn annuler(dossier: &Dossier, conversation: u64, numero: u32) -> Result<(), String> {
    let mut registre = lire(dossier, conversation)?;
    let modification = registre
        .modifications
        .iter_mut()
        .find(|m| m.numero == numero && !m.annulee)
        .ok_or_else(|| "cette modification n'est plus là".to_owned())?;
    let fichier = PathBuf::from(&modification.chemin);
    let actuel = fs::read(&fichier).map_err(|_| format!("{} n'est plus là", modification.nom))?;
    if empreinte(&actuel) != modification.empreinte {
        return Err(format!(
            "{} a changé depuis : annule d'abord les modifications plus récentes, ou restaure la copie depuis les \
             Paramètres",
            modification.nom
        ));
    }
    // L'état actuel est gardé lui aussi.
    sauvegardes::sauvegarder(dossier, &fichier).map_err(|e| e.to_string())?;
    match &modification.avant {
        Some(copie) => {
            let contenu = fs::read(copie).map_err(|e| format!("copie introuvable : {e}"))?;
            ecrire_entier(&fichier, &contenu).map_err(|e| e.to_string())?;
        }
        // La copie qui vient d'être faite le garde : le fichier créé peut quitter le dossier de travail.
        None => fs::remove_file(&fichier).map_err(|e| format!("{} : {e}", modification.nom))?,
    }
    modification.annulee = true;
    ecrire_registre(dossier, conversation, &registre)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn essai() -> (tempfile::TempDir, Dossier, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let fichier = temp.path().join("projet").join("a.txt");
        (temp, dossier, fichier)
    }

    #[test]
    fn annuler_remet_l_etat_d_avant_dans_l_ordre_inverse() {
        let (_t, dossier, fichier) = essai();
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(&fichier, "origine").unwrap();
        let un = ecrire(&dossier, 1, &fichier, "a.txt", "un").unwrap();
        let deux = ecrire(&dossier, 1, &fichier, "a.txt", "deux").unwrap();
        assert!(annuler(&dossier, 1, un).is_err(), "le fichier a changé depuis");
        annuler(&dossier, 1, deux).unwrap();
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "un");
        annuler(&dossier, 1, un).unwrap();
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "origine");
        assert!(annuler(&dossier, 1, un).is_err());
    }

    #[test]
    fn annuler_une_creation_met_le_fichier_de_cote() {
        let (_t, dossier, fichier) = essai();
        let numero = ecrire(&dossier, 1, &fichier, "a.txt", "neuf").unwrap();
        annuler(&dossier, 1, numero).unwrap();
        assert!(!fichier.exists());
        assert!(!sauvegardes::lister(&dossier).is_empty());
    }

    #[test]
    fn un_fichier_retouche_a_la_main_n_est_pas_ecrase() {
        let (_t, dossier, fichier) = essai();
        let numero = ecrire(&dossier, 1, &fichier, "a.txt", "agent").unwrap();
        fs::write(&fichier, "à la main").unwrap();
        assert!(annuler(&dossier, 1, numero).is_err());
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "à la main");
    }
}
