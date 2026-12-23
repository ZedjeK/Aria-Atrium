//! Les modèles de voix dans le dossier commun des applis Aria : les prendre, dire qu'Atrium s'en sert, les retirer.
//!
//! Le verrou du dossier commun ne se tient que le temps d'écrire le registre ou d'effacer un dossier, jamais pendant un
//! téléchargement : aucune autre appli ne pourrait écrire pendant ce temps. Un modèle dont une autre appli se sert ne
//! s'efface pas.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, TryLockError};

use aria_coeur::commun::Commun;
use aria_coeur::moteurs as socle;
use aria_coeur::telechargement::{Attendu, telecharger, verifier};

use crate::moteurs::APPLI;

/// Le dossier d'un modèle de voix : `modeles\voix\<nom>\`.
pub fn dossier(commun: &Commun, nom: &str) -> PathBuf {
    commun.modeles().join("voix").join(nom)
}

/// Une seule installation ou un seul retrait à la fois pour une même voix : deux téléchargements écriraient dans le
/// même fichier partiel.
///
/// # Errors
/// Une opération est déjà en cours.
pub fn seul(operation: &'static Mutex<()>) -> Result<MutexGuard<'static, ()>, String> {
    match operation.try_lock() {
        Ok(garde) => Ok(garde),
        Err(TryLockError::Poisoned(e)) => Ok(e.into_inner()),
        Err(TryLockError::WouldBlock) => {
            Err("une installation ou un retrait de cette voix est déjà en cours".to_owned())
        }
    }
}

/// Prend les fichiers d'un modèle, puis note qu'Atrium s'en sert. Un fichier déjà là et intact est gardé ; un fichier
/// différent du même nom n'est jamais remplacé. `avancer` reçoit les octets faits et ce qui se passe.
///
/// # Errors
/// Téléchargement refusé, annulé ou différent de ce qui est attendu ; fichier différent déjà là ; registre tenu.
pub fn prendre(
    commun: &Commun,
    nom: &str,
    fichiers: &[(&str, Attendu)],
    quoi: &str,
    avancer: impl Fn(u64, &str),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    let dossier = dossier(commun, nom);
    fs::create_dir_all(&dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    let mut deja = 0;
    for (fichier, voulu) in fichiers {
        let cible = dossier.join(fichier);
        if cible.exists() {
            avancer(deja, "vérification d'un fichier déjà là");
            verifier(&cible, voulu)
                .map_err(|_| format!("un fichier différent porte déjà ce nom : {}", cible.display()))?;
        } else {
            telecharger(voulu, &cible, |recu, _| avancer(deja + recu, quoi), &annulee)?;
        }
        deja += voulu.taille;
    }
    socle::declarer_modele(commun, APPLI, nom)
}

/// Note qu'Atrium se sert de ce modèle, si le registre ne le dit pas encore : une version plus ancienne l'a installé
/// sans le déclarer.
///
/// # Errors
/// Le registre ne se lit pas ou ne s'écrit pas.
pub fn declarer_s_il_manque(commun: &Commun, nom: &str) -> Result<(), String> {
    if socle::utilisateurs_du_modele(commun, nom)?
        .iter()
        .any(|a| a == APPLI)
    {
        return Ok(());
    }
    socle::declarer_modele(commun, APPLI, nom)
}

/// Personne d'autre qu'Atrium ne se sert de ce modèle.
///
/// # Errors
/// Une autre appli s'en sert, ou le registre ne se lit pas : on ne sait alors pas qui s'en sert.
pub fn verifier_libre(commun: &Commun, nom: &str) -> Result<(), String> {
    let mut autres = socle::utilisateurs_du_modele(commun, nom)?;
    autres.retain(|a| a != APPLI);
    if autres.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "ce modèle sert aussi à : {}. Il reste en place.",
            autres.join(", ")
        ))
    }
}

/// Efface le modèle et le retire du registre. Un modèle absent ne laisse que sa ligne du registre à retirer.
///
/// # Errors
/// Une autre appli s'en sert, le dossier ne s'efface pas, ou le registre est tenu.
pub fn retirer(commun: &Commun, nom: &str) -> Result<(), String> {
    let dossier = dossier(commun, nom);
    if dossier.exists() {
        let _verrou = commun.verrouiller(APPLI)?;
        verifier_libre(commun, nom)?;
        fs::remove_dir_all(&dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    }
    socle::oublier_modele(commun, APPLI, nom)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const NOM: &str = "essai";
    /// Le SHA-256 de « abc ».
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn attendu() -> Attendu {
        Attendu {
            adresse: "https://exemple.invalid/a.bin".to_owned(),
            taille: 3,
            sha256: ABC.to_owned(),
        }
    }

    /// Un dossier commun où le fichier `a.bin` du modèle est déjà là : rien ne part sur le réseau.
    fn commun_avec(contenu: &str) -> (tempfile::TempDir, Commun) {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        fs::create_dir_all(dossier(&commun, NOM)).unwrap();
        fs::write(dossier(&commun, NOM).join("a.bin"), contenu).unwrap();
        (temp, commun)
    }

    fn applis(commun: &Commun) -> Vec<String> {
        socle::utilisateurs_du_modele(commun, NOM).unwrap()
    }

    #[test]
    fn une_autre_appli_peut_ecrire_pendant_qu_un_modele_se_prend() {
        let (_temp, commun) = commun_avec("abc");
        let libre = Cell::new(None);
        prendre(
            &commun,
            NOM,
            &[("a.bin", attendu())],
            "modèle",
            |_, _| libre.set(Some(commun.verrouiller("Autre").is_ok())),
            || false,
        )
        .unwrap();
        assert_eq!(libre.get(), Some(true));
        assert_eq!(applis(&commun), [APPLI]);
    }

    #[test]
    fn un_fichier_different_du_meme_nom_n_est_ni_remplace_ni_declare() {
        let (_temp, commun) = commun_avec("le mien");
        let e = prendre(
            &commun,
            NOM,
            &[("a.bin", attendu())],
            "modèle",
            |_, _| {},
            || false,
        )
        .unwrap_err();
        assert!(e.contains("porte déjà ce nom"), "{e}");
        assert_eq!(
            fs::read_to_string(dossier(&commun, NOM).join("a.bin")).unwrap(),
            "le mien"
        );
        assert!(applis(&commun).is_empty());
    }

    #[test]
    fn un_modele_qui_sert_a_une_autre_appli_reste_en_place() {
        let (_temp, commun) = commun_avec("abc");
        declarer_s_il_manque(&commun, NOM).unwrap();
        socle::declarer_modele(&commun, "Aria-Autre", NOM).unwrap();
        let e = retirer(&commun, NOM).unwrap_err();
        assert!(e.contains("Aria-Autre") && !e.contains(APPLI), "{e}");
        assert!(dossier(&commun, NOM).join("a.bin").is_file());
        assert_eq!(applis(&commun).len(), 2);
    }

    #[test]
    fn un_registre_illisible_ne_laisse_rien_effacer() {
        let (_temp, commun) = commun_avec("abc");
        fs::write(commun.registre(), "pas du json").unwrap();
        assert!(retirer(&commun, NOM).is_err());
        assert!(dossier(&commun, NOM).join("a.bin").is_file());
    }

    #[test]
    fn un_modele_retire_quitte_le_disque_et_le_registre() {
        let (_temp, commun) = commun_avec("abc");
        declarer_s_il_manque(&commun, NOM).unwrap();
        declarer_s_il_manque(&commun, NOM).unwrap();
        assert_eq!(applis(&commun), [APPLI]);
        retirer(&commun, NOM).unwrap();
        assert!(!dossier(&commun, NOM).exists());
        assert!(applis(&commun).is_empty());
        // Déjà parti : rien à faire, sans erreur.
        retirer(&commun, NOM).unwrap();
    }

    #[test]
    fn deux_operations_sur_la_meme_voix_ne_se_melangent_pas() {
        static ESSAI: Mutex<()> = Mutex::new(());
        let premiere = seul(&ESSAI).unwrap();
        assert!(seul(&ESSAI).unwrap_err().contains("déjà en cours"));
        drop(premiere);
        assert!(seul(&ESSAI).is_ok());
    }
}
