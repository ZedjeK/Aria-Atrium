//! Installer la dictée : le modèle (Hugging Face, quatre fichiers) et les DLL de sherpa-onnx (une archive de la
//! release GitHub, dont on ne garde que trois DLL). Tout est téléchargé sur accord, à une adresse figée, taille et
//! SHA-256 vérifiés avant usage par le module « téléchargement vérifié » du socle (contrat, « Modules en option »).
//!
//! Le modèle vit sous `modeles\voix\` du dossier commun et le moteur sous `moteurs\sherpa-onnx\2.0.4\` (décision 0009),
//! posés comme les autres moteurs : une version par dossier, essai avant de remplacer, déclaration au registre d'usage.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use aria_coeur::commun::Commun;
use aria_coeur::moteurs::{self as socle, Issue, Plage};
use aria_coeur::telechargement::{Attendu, telecharger, verifier};
use bzip2::read::BzDecoder;
use serde::Serialize;
use tar::Archive;

use super::{
    Epingle, MODELE, MODELE_NOM, MOTEUR_ARCHIVE, MOTEUR_DLL, MOTEUR_ID, MOTEUR_VERSION, adresse_modele,
    adresse_moteur,
};
use crate::moteurs::APPLI;

/// Seule la version exacte est acceptée : la configuration C a la disposition de la 2.0.4.
pub const PLAGE_MOTEUR: Plage = Plage {
    minimum: MOTEUR_VERSION,
    maximum: (2, 0, 5),
};

/// Au-delà de cette taille décompressée, l'archive n'est pas celle qu'on croit.
const EXTRAIT_MAX: u64 = 64 * 1024 * 1024;

/// Ce que la page « Voix » montre de l'installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    /// Le modèle et les DLL sont là, aux bonnes tailles.
    pub installee: bool,
    pub modele_present: bool,
    pub moteur_present: bool,
    /// Ce qui reste à télécharger, en octets.
    pub a_telecharger: u64,
    /// Ce que l'installation occupe sur le disque, en octets.
    pub sur_le_disque: u64,
    /// Le modèle seul, en octets : ce que « Retirer le modèle » supprime.
    pub taille_modele: u64,
    /// Là où tout est rangé.
    pub dossier_modele: String,
}

/// Le dossier du modèle : `modeles\voix\parakeet-tdt-0.6b-v3-int8\`.
pub fn dossier_modele(commun: &Commun) -> PathBuf {
    commun.modeles().join("voix").join(MODELE_NOM)
}

/// Le dossier des DLL, s'il est installé dans la plage acceptée.
pub fn dossier_moteur(commun: &Commun) -> Option<PathBuf> {
    socle::choisir(commun, MOTEUR_ID, PLAGE_MOTEUR).map(|(_, dossier)| dossier)
}

fn taille_du(fichier: &Path) -> Option<u64> {
    fs::metadata(fichier)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
}

fn attendu(epingle: &Epingle, adresse: String) -> Attendu {
    Attendu {
        adresse,
        taille: epingle.taille,
        sha256: epingle.sha256.to_owned(),
    }
}

/// Ce qui est installé, sans lire les gros fichiers : une présence aux bonnes tailles. L'empreinte se relit au
/// chargement ([`verifier_moteur`], [`verifier_modele`]).
pub fn etat(commun: &Commun) -> Etat {
    let dossier = dossier_modele(commun);
    let modele_present = MODELE
        .iter()
        .all(|f| taille_du(&dossier.join(f.nom)) == Some(f.taille));
    let moteur_present = dossier_moteur(commun).is_some_and(|d| {
        MOTEUR_DLL
            .iter()
            .all(|f| taille_du(&d.join(f.nom)) == Some(f.taille))
    });
    let modele_total: u64 = MODELE.iter().map(|f| f.taille).sum();
    let moteur_total: u64 = MOTEUR_DLL.iter().map(|f| f.taille).sum();
    let mut a_telecharger = 0;
    if !modele_present {
        a_telecharger += modele_total;
    }
    if !moteur_present {
        a_telecharger += MOTEUR_ARCHIVE.taille;
    }
    Etat {
        installee: modele_present && moteur_present,
        modele_present,
        moteur_present,
        a_telecharger,
        sur_le_disque: modele_total + moteur_total,
        taille_modele: modele_total,
        dossier_modele: dossier.display().to_string(),
    }
}

/// Vérifie la taille et le SHA-256 des trois DLL : à faire avant de charger la moindre d'entre elles. L'empreinte du
/// téléchargement ne protège pas après coup d'un programme lancé sous le même compte (décision 0009).
///
/// # Errors
/// Une DLL manque ou n'est pas celle attendue.
pub fn verifier_moteur(dossier: &Path) -> Result<(), String> {
    for dll in &MOTEUR_DLL {
        verifier(&dossier.join(dll.nom), &attendu(dll, String::new()))
            .map_err(|e| format!("{} n'est pas celle attendue ({e})", dll.nom))?;
    }
    Ok(())
}

/// Vérifie le modèle : la taille de chaque fichier, et le SHA-256 de tous sauf du gros encodeur (650 Mo, une seconde
/// de lecture à chaque chargement) dont la taille et l'empreinte ont été contrôlées au téléchargement.
///
/// # Errors
/// Un fichier manque ou n'est pas celui attendu.
pub fn verifier_modele(dossier: &Path) -> Result<(), String> {
    for fichier in &MODELE {
        let chemin = dossier.join(fichier.nom);
        if taille_du(&chemin) != Some(fichier.taille) {
            return Err(format!("{} manque ou n'est pas celui attendu", fichier.nom));
        }
        if fichier.taille < 64 * 1024 * 1024 {
            verifier(&chemin, &attendu(fichier, String::new()))
                .map_err(|e| format!("{} n'est pas celui attendu ({e})", fichier.nom))?;
        }
    }
    Ok(())
}

/// Tire de l'archive `.tar.bz2` les trois DLL de `lib\` et rien d'autre, dans `vers`. Un nom d'entrée n'est jamais
/// repris : on cherche chaque DLL attendue par son nom exact, directement sous `<dossier>\lib\`, et on écrit sous le
/// nom que nous connaissons (pas de `..`, pas de lien, pas de chemin absolu). Ce qui sort vraiment est compté.
///
/// # Errors
/// L'archive ne se lit pas, ne contient pas les trois DLL, ou est anormalement grosse.
pub fn extraire_dll(archive: &Path, vers: &Path) -> Result<(), String> {
    let erreur = |e: &dyn std::fmt::Display| format!("{} : {e}", archive.display());
    let fichier = File::open(archive).map_err(|e| erreur(&e))?;
    let mut tar = Archive::new(BzDecoder::new(fichier));
    let mut trouvees = 0;
    let mut total = 0u64;
    for entree in tar.entries().map_err(|e| erreur(&e))? {
        let mut entree = entree.map_err(|e| erreur(&e))?;
        if !entree.header().entry_type().is_file() {
            continue;
        }
        let chemin = entree.path().map_err(|e| erreur(&e))?.into_owned();
        let morceaux: Vec<_> = chemin.components().collect();
        // `<dossier>\lib\<nom>` : trois éléments, tous des noms simples.
        if morceaux.len() != 3
            || !morceaux
                .iter()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
        {
            continue;
        }
        if morceaux[1].as_os_str() != "lib" {
            continue;
        }
        let Some(dll) = MOTEUR_DLL.iter().find(|d| morceaux[2].as_os_str() == d.nom) else {
            continue;
        };
        let cible = vers.join(dll.nom);
        let mut sortie = File::create(&cible).map_err(|e| erreur(&e))?;
        let ecrit = io::copy(&mut io::Read::take(&mut entree, dll.taille + 1), &mut sortie)
            .map_err(|e| erreur(&e))?;
        total += ecrit;
        if ecrit != dll.taille || total > EXTRAIT_MAX {
            return Err(erreur(&format!("{} n'a pas la taille attendue", dll.nom)));
        }
        trouvees += 1;
    }
    if trouvees != MOTEUR_DLL.len() {
        return Err(erreur(&"il manque une DLL dans l'archive"));
    }
    verifier_moteur(vers)
}

/// Installe le moteur (les DLL) puis le modèle. `avancer` reçoit la part faite (de 0 à 1) et ce qui se passe ;
/// `annulee` est lue entre deux morceaux, et une annulation garde les fichiers partiels pour une reprise.
///
/// # Errors
/// Pas assez de place, téléchargement refusé, annulé ou différent de ce qui est attendu.
pub fn installer(
    commun: &Commun,
    telechargements: &Path,
    avancer: impl Fn(f64, &str),
    annulee: impl Fn() -> bool,
) -> Result<String, String> {
    let etat_avant = etat(commun);
    let total = etat_avant.a_telecharger.max(1);
    if crate::decouvrir::place_libre(commun.racine())
        .is_some_and(|libre| libre < etat_avant.a_telecharger.saturating_add(crate::decouvrir::MARGE))
    {
        return Err("pas assez de place sur le disque (2 Go de marge compris)".to_owned());
    }
    let mut deja = 0u64;

    if !etat_avant.moteur_present {
        fs::create_dir_all(telechargements).map_err(|e| format!("{} : {e}", telechargements.display()))?;
        let issue = socle::mettre_a_jour(
            commun,
            APPLI,
            MOTEUR_ID,
            PLAGE_MOTEUR,
            MOTEUR_VERSION,
            |travail| {
                let archive = telechargements.join(MOTEUR_ARCHIVE.nom);
                telecharger(
                    &attendu(&MOTEUR_ARCHIVE, adresse_moteur()),
                    &archive,
                    |recu, _| avancer(recu as f64 / total as f64, "moteur de reconnaissance"),
                    &annulee,
                )?;
                avancer(MOTEUR_ARCHIVE.taille as f64 / total as f64, "décompression");
                extraire_dll(&archive, travail)?;
                // L'archive a servi : s'il en reste une, le prochain téléchargement la remplace.
                let _ = fs::remove_file(&archive);
                Ok(())
            },
            verifier_moteur,
        )?;
        match issue {
            Issue::Installee(_) | Issue::DejaLa(_) => {
                socle::declarer_moteur(commun, APPLI, MOTEUR_ID, MOTEUR_VERSION)?;
            }
            Issue::HorsPlage => return Err("version du moteur non validée par Atrium".to_owned()),
            Issue::EssaiRate(raison) => {
                return Err(format!(
                    "les DLL de sherpa-onnx ne passent pas le contrôle ({raison})"
                ));
            }
        }
        deja += MOTEUR_ARCHIVE.taille;
    } else if let Some(dossier) = dossier_moteur(commun) {
        // Déjà là : on vérifie que ce sont les bonnes, sinon on ne s'en sert pas.
        verifier_moteur(&dossier)?;
    }

    if !etat_avant.modele_present {
        let dossier = dossier_modele(commun);
        fs::create_dir_all(&dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
        let _verrou = commun.verrouiller(APPLI)?;
        for fichier in &MODELE {
            let cible = dossier.join(fichier.nom);
            let voulu = attendu(fichier, adresse_modele(fichier.nom));
            if cible.exists() {
                avancer(deja as f64 / total as f64, "vérification d'un fichier déjà là");
                verifier(&cible, &voulu)
                    .map_err(|_| format!("un fichier différent porte déjà ce nom : {}", cible.display()))?;
            } else {
                telecharger(
                    &voulu,
                    &cible,
                    |recu, _| avancer((deja + recu) as f64 / total as f64, "modèle de reconnaissance"),
                    &annulee,
                )?;
            }
            deja += fichier.taille;
        }
    }
    avancer(1.0, "terminé");
    Ok("dictée installée".to_owned())
}

/// Retire le modèle (le moteur, partagé et versionné, reste : il ne s'efface que par le ménage des moteurs).
///
/// # Errors
/// Le dossier ne s'efface pas.
pub fn desinstaller(commun: &Commun) -> Result<(), String> {
    let dossier = dossier_modele(commun);
    if !dossier.exists() {
        return Ok(());
    }
    let _verrou = commun.verrouiller(APPLI)?;
    fs::remove_dir_all(&dossier).map_err(|e| format!("{} : {e}", dossier.display()))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use bzip2::Compression;
    use bzip2::write::BzEncoder;

    use super::*;

    /// Une archive `.tar.bz2` qui ressemble à celle de la release : `<racine>/lib/<fichier>`.
    fn archive_de(entrees: &[(&str, &[u8])], vers: &Path) {
        let mut constructeur =
            tar::Builder::new(BzEncoder::new(File::create(vers).unwrap(), Compression::fast()));
        for (nom, contenu) in entrees {
            let mut entete = tar::Header::new_gnu();
            entete.set_size(contenu.len() as u64);
            entete.set_mode(0o644);
            entete.set_cksum();
            constructeur.append_data(&mut entete, nom, *contenu).unwrap();
        }
        constructeur
            .into_inner()
            .unwrap()
            .finish()
            .unwrap()
            .flush()
            .unwrap();
    }

    #[test]
    fn les_empreintes_figees_sont_bien_formees() {
        for f in MODELE.iter().chain(MOTEUR_DLL.iter()).chain([&MOTEUR_ARCHIVE]) {
            assert_eq!(f.sha256.len(), 64, "{}", f.nom);
            assert!(
                f.sha256
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                "{}",
                f.nom
            );
            assert!(f.taille > 0 && !f.nom.contains(['/', '\\']), "{}", f.nom);
        }
    }

    #[test]
    fn les_adresses_sont_en_https_vers_les_bons_hotes_et_figees() {
        let modele = adresse_modele("encoder.int8.onnx");
        assert!(modele.starts_with("https://huggingface.co/csukuangfj/"));
        assert!(modele.contains("/resolve/47ae16ffe8296c615b38407145d645adf5f9e8c0/"));
        assert!(!modele.contains("/main/"));
        let moteur = adresse_moteur();
        assert!(moteur.starts_with("https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/"));
        assert!(moteur.ends_with(MOTEUR_ARCHIVE.nom));
    }

    #[test]
    fn la_plage_n_accepte_que_la_version_exacte() {
        assert!(PLAGE_MOTEUR.contient((2, 0, 4)));
        assert!(!PLAGE_MOTEUR.contient((2, 0, 3)));
        assert!(!PLAGE_MOTEUR.contient((2, 0, 5)));
        assert!(!PLAGE_MOTEUR.contient((2, 1, 0)));
    }

    #[test]
    fn rien_n_est_installe_dans_un_dossier_commun_vide() {
        let temp = tempfile::tempdir().unwrap();
        let etat = etat(&Commun::a(temp.path()));
        assert!(!etat.installee && !etat.modele_present && !etat.moteur_present);
        assert_eq!(
            etat.a_telecharger,
            MODELE.iter().map(|f| f.taille).sum::<u64>() + MOTEUR_ARCHIVE.taille
        );
    }

    #[test]
    fn le_modele_est_present_quand_les_quatre_fichiers_ont_la_bonne_taille() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let dossier = dossier_modele(&commun);
        fs::create_dir_all(&dossier).unwrap();
        for f in &MODELE {
            // Un fichier creux à la bonne taille suffit à la présence ; l'empreinte se vérifie au chargement.
            let fichier = File::create(dossier.join(f.nom)).unwrap();
            fichier.set_len(f.taille).unwrap();
        }
        let etat = etat(&commun);
        assert!(etat.modele_present && !etat.moteur_present && !etat.installee);
        assert_eq!(etat.a_telecharger, MOTEUR_ARCHIVE.taille);
        // Mais ce ne sont pas les bons fichiers : la vérification complète les refuse.
        assert!(verifier_modele(&dossier).is_err());
    }

    #[test]
    fn un_fichier_du_modele_a_la_mauvaise_taille_n_est_pas_present() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let dossier = dossier_modele(&commun);
        fs::create_dir_all(&dossier).unwrap();
        for f in &MODELE {
            fs::write(dossier.join(f.nom), b"trop court").unwrap();
        }
        assert!(!etat(&commun).modele_present);
    }

    #[test]
    fn des_dll_qui_ne_sont_pas_les_bonnes_sont_refusees() {
        let temp = tempfile::tempdir().unwrap();
        for dll in &MOTEUR_DLL {
            let f = File::create(temp.path().join(dll.nom)).unwrap();
            f.set_len(dll.taille).unwrap();
        }
        assert!(verifier_moteur(temp.path()).is_err());
        assert!(verifier_moteur(&temp.path().join("absent")).is_err());
    }

    #[test]
    fn l_extraction_ne_prend_que_les_trois_dll_sous_lib() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("a.tar.bz2");
        // Les DLL ont de faux contenus : la taille attendue n'est pas la leur, l'extraction doit donc refuser.
        archive_de(
            &[
                ("racine/lib/sherpa-onnx-c-api.dll", b"pas la bonne taille"),
                ("racine/lib/autre.dll", b"x"),
                // Une DLL attendue, mais rangée trop profond ou ailleurs que sous `lib\` : jamais prise.
                ("racine/lib/sous/onnxruntime.dll", b"x"),
                ("racine/bin/onnxruntime.dll", b"x"),
            ],
            &archive,
        );
        let vers = temp.path().join("vers");
        fs::create_dir_all(&vers).unwrap();
        let e = extraire_dll(&archive, &vers).unwrap_err();
        assert!(e.contains("n'a pas la taille attendue"), "{e}");
        // Seule la DLL attendue, bien rangée, est sortie ; ni l'autre, ni celles rangées ailleurs.
        assert!(!vers.join("autre.dll").exists());
        assert!(!vers.join("onnxruntime.dll").exists());
    }

    #[test]
    fn une_archive_sans_les_trois_dll_est_refusee() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("a.tar.bz2");
        archive_de(
            &[("racine/lib/autre.dll", b"x"), ("racine/readme.txt", b"x")],
            &archive,
        );
        let vers = temp.path().join("vers");
        fs::create_dir_all(&vers).unwrap();
        let e = extraire_dll(&archive, &vers).unwrap_err();
        assert!(e.contains("il manque une DLL"), "{e}");
    }

    #[test]
    fn desinstaller_un_modele_absent_ne_fait_rien() {
        let temp = tempfile::tempdir().unwrap();
        assert!(desinstaller(&Commun::a(temp.path())).is_ok());
    }
}
