//! Ce que l'agent a écrit dans une conversation, pour pouvoir l'annuler : l'état d'avant est copié dans les
//! sauvegardes du socle. Rien n'est supprimé : annuler une création met le fichier de côté.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::{fichiers, sauvegardes};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::messages::{Appel, Message};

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

/// Écrit un fichier de l'utilisateur après avoir gardé son état d'avant, et rend le numéro de la modification. Le socle
/// garde ses droits, sa date de création et ses attributs ; sans copie, rien n'est écrit.
pub fn ecrire(
    dossier: &Dossier,
    conversation: u64,
    fichier: &Path,
    nom: &str,
    contenu: &str,
) -> Result<u32, String> {
    let mut registre = lire(dossier, conversation)?;
    let avant = fichiers::reecrire(dossier, fichier, contenu.as_bytes()).map_err(|e| e.to_string())?;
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
    // Un fichier remplacé par un lien : la réécriture le suivrait, hors du dossier de travail peut-être.
    let devenu_lien = fs::symlink_metadata(&fichier).is_ok_and(|m| m.is_symlink());
    if devenu_lien || empreinte(&actuel) != modification.empreinte {
        return Err(format!(
            "{} a changé depuis : annule d'abord les modifications plus récentes, ou restaure la copie depuis les \
             Paramètres",
            modification.nom
        ));
    }
    // L'état actuel est gardé lui aussi, dans les deux cas.
    match &modification.avant {
        Some(copie) => {
            let contenu = fs::read(copie).map_err(|e| format!("copie introuvable : {e}"))?;
            fichiers::reecrire(dossier, &fichier, &contenu).map_err(|e| e.to_string())?;
        }
        // La copie qui vient d'être faite le garde : le fichier créé peut quitter le dossier de travail.
        None => {
            sauvegardes::sauvegarder(dossier, &fichier).map_err(|e| e.to_string())?;
            fs::remove_file(&fichier).map_err(|e| format!("{} : {e}", modification.nom))?;
        }
    }
    modification.annulee = true;
    ecrire_registre(dossier, conversation, &registre)
}

/// Les numéros des écritures faites par ces messages, agents compris.
pub fn numeros(messages: &[Message]) -> Vec<u32> {
    fn des_appels(appels: &[Appel], sortie: &mut Vec<u32>) {
        for appel in appels {
            sortie.extend(appel.modification);
            des_appels(&appel.sous, sortie);
        }
    }
    let mut sortie = Vec::new();
    for message in messages {
        des_appels(&message.appels, &mut sortie);
    }
    sortie
}

/// Défait les écritures désignées, de la plus récente à la plus ancienne. Rend le nombre de modifications défaites et
/// les noms des fichiers laissés tels quels, parce qu'ils ont changé depuis ou qu'ils ne sont plus là. Une modification
/// déjà annulée ne compte pas.
///
/// # Errors
/// Le registre des modifications est illisible : rien n'est alors défait.
pub fn defaire(
    dossier: &Dossier,
    conversation: u64,
    numeros: &[u32],
) -> Result<(usize, Vec<String>), String> {
    let mut cibles: Vec<(u32, String)> = lire(dossier, conversation)?
        .modifications
        .into_iter()
        .filter(|m| !m.annulee && numeros.contains(&m.numero))
        .map(|m| (m.numero, m.nom))
        .collect();
    cibles.sort_by_key(|(numero, _)| std::cmp::Reverse(*numero));
    let mut defaites = 0;
    let mut gardes: Vec<String> = Vec::new();
    for (numero, nom) in cibles {
        match annuler(dossier, conversation, numero) {
            Ok(()) => defaites += 1,
            Err(_) if !gardes.contains(&nom) => gardes.push(nom),
            Err(_) => {}
        }
    }
    Ok((defaites, gardes))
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

    #[test]
    fn ecrire_et_annuler_ne_mettent_au_journal_ni_le_nom_ni_le_dossier() {
        let (_t, dossier, fichier) = essai();
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        let fichier = fichier.with_file_name("lettre-au-notaire.txt");
        fs::write(&fichier, "origine").unwrap();
        let numero = ecrire(&dossier, 1, &fichier, "lettre-au-notaire.txt", "agent").unwrap();
        annuler(&dossier, 1, numero).unwrap();
        let journal = fs::read_to_string(dossier.racine().join("journal.json")).unwrap();
        assert!(journal.contains("un fichier réécrit"), "{journal}");
        assert!(
            !journal.contains("notaire") && !journal.contains("projet"),
            "{journal}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn un_fichier_ecrit_puis_annule_garde_sa_date_de_creation() {
        let (_t, dossier, fichier) = essai();
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(&fichier, "origine").unwrap();
        let creation = |f: &Path| fs::metadata(f).unwrap().created().unwrap();
        let avant = creation(&fichier);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let numero = ecrire(&dossier, 1, &fichier, "a.txt", "agent").unwrap();
        assert_eq!(creation(&fichier), avant);
        annuler(&dossier, 1, numero).unwrap();
        assert_eq!(creation(&fichier), avant);
    }

    fn appel(modification: Option<u32>, sous: Vec<Appel>) -> Appel {
        Appel {
            modification,
            sous,
            ..Appel::default()
        }
    }

    #[test]
    fn les_numeros_des_ecritures_comptent_celles_des_agents() {
        let message = Message {
            role: crate::messages::Role::Assistant,
            contenu: String::new(),
            reflexion: None,
            date: 1,
            appels: vec![
                appel(Some(2), Vec::new()),
                appel(None, vec![appel(Some(5), Vec::new())]),
            ],
            pieces: Vec::new(),
            coupee: false,
        };
        assert_eq!(numeros(&[message]), vec![2, 5]);
        assert!(numeros(&[]).is_empty());
    }

    #[test]
    fn defaire_remet_chaque_fichier_a_son_etat_d_avant_du_plus_recent_au_plus_ancien() {
        let (_t, dossier, fichier) = essai();
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(&fichier, "origine").unwrap();
        let un = ecrire(&dossier, 1, &fichier, "a.txt", "un").unwrap();
        let deux = ecrire(&dossier, 1, &fichier, "a.txt", "deux").unwrap();
        let autre = fichier.with_file_name("b.txt");
        let trois = ecrire(&dossier, 1, &autre, "b.txt", "neuf").unwrap();
        assert_eq!(defaire(&dossier, 1, &[un, deux, trois]).unwrap(), (3, Vec::new()));
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "origine");
        assert!(!autre.exists());
    }

    #[test]
    fn defaire_laisse_un_fichier_retouche_a_la_main_et_le_nomme_une_fois() {
        let (_t, dossier, fichier) = essai();
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(&fichier, "origine").unwrap();
        let un = ecrire(&dossier, 1, &fichier, "a.txt", "un").unwrap();
        let deux = ecrire(&dossier, 1, &fichier, "a.txt", "deux").unwrap();
        fs::write(&fichier, "à la main").unwrap();
        assert_eq!(
            defaire(&dossier, 1, &[un, deux]).unwrap(),
            (0, vec!["a.txt".to_owned()])
        );
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "à la main");
    }

    #[test]
    fn defaire_ignore_une_modification_deja_annulee_et_celles_qu_on_ne_designe_pas() {
        let (_t, dossier, fichier) = essai();
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(&fichier, "origine").unwrap();
        let un = ecrire(&dossier, 1, &fichier, "a.txt", "un").unwrap();
        let deux = ecrire(&dossier, 1, &fichier, "a.txt", "deux").unwrap();
        annuler(&dossier, 1, deux).unwrap();
        assert_eq!(defaire(&dossier, 1, &[deux]).unwrap(), (0, Vec::new()));
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "un");
        assert_eq!(defaire(&dossier, 1, &[un]).unwrap(), (1, Vec::new()));
        assert_eq!(fs::read_to_string(&fichier).unwrap(), "origine");
    }
}
