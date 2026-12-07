//! Décompresser un moteur téléchargé, puis vérifier qu'il démarre et voit la carte graphique.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use zip::ZipArchive;

/// Un moteur et son runtime CUDA tiennent largement dessous : au-delà, le zip n'est pas celui qu'on croit.
const TAILLE_EXTRAITE_MAX: u64 = 4 * 1024 * 1024 * 1024;
const SERVEUR: &str = "llama-server.exe";

/// Décompresse `zip` dans `vers`. Un nom qui sortirait du dossier fait tout refuser.
pub fn extraire(zip: &Path, vers: &Path) -> Result<(), String> {
    let erreur = |e: &dyn std::fmt::Display| format!("{} : {e}", zip.display());
    let mut archive = ZipArchive::new(File::open(zip).map_err(|e| erreur(&e))?).map_err(|e| erreur(&e))?;
    let mut total = 0u64;
    for numero in 0..archive.len() {
        let entree = archive.by_index(numero).map_err(|e| erreur(&e))?;
        let Some(nom) = entree.enclosed_name() else {
            return Err(erreur(&"nom de fichier refusé dans l'archive"));
        };
        let cible = vers.join(nom);
        if entree.is_dir() {
            fs::create_dir_all(&cible).map_err(|e| erreur(&e))?;
            continue;
        }
        if let Some(parent) = cible.parent() {
            fs::create_dir_all(parent).map_err(|e| erreur(&e))?;
        }
        let mut sortie = File::create(&cible).map_err(|e| erreur(&e))?;
        // La taille annoncée par l'archive n'est pas crue : on compte ce qui sort vraiment.
        let reste = TAILLE_EXTRAITE_MAX - total;
        let ecrit = io::copy(&mut entree.take(reste + 1), &mut sortie).map_err(|e| erreur(&e))?;
        if ecrit > reste {
            return Err(erreur(&"archive anormalement grosse"));
        }
        total += ecrit;
    }
    Ok(())
}

/// Si l'archive range tout dans un sous-dossier, son contenu remonte : le moteur se lance depuis la racine.
pub fn remonter(dossier: &Path) -> Result<(), String> {
    if dossier.join(SERVEUR).is_file() {
        return Ok(());
    }
    let erreur = |e: io::Error| format!("{} : {e}", dossier.display());
    for entree in fs::read_dir(dossier).map_err(erreur)? {
        let sous = entree.map_err(erreur)?.path();
        if !sous.join(SERVEUR).is_file() {
            continue;
        }
        for fichier in fs::read_dir(&sous).map_err(erreur)? {
            let fichier = fichier.map_err(erreur)?;
            fs::rename(fichier.path(), dossier.join(fichier.file_name())).map_err(erreur)?;
        }
        return Ok(());
    }
    Err(format!("{SERVEUR} est absent de l'archive"))
}

/// Lance `llama-server --list-devices` : il doit finir proprement et nommer une carte CUDA.
pub fn essayer(dossier: &Path) -> Result<(), String> {
    let mut commande = Command::new(dossier.join(SERVEUR));
    commande
        .arg("--list-devices")
        .current_dir(dossier)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console.
        commande.creation_flags(0x0800_0000);
    }
    let mut enfant = commande
        .spawn()
        .map_err(|e| format!("le moteur ne démarre pas : {e}"))?;
    let lecteurs = [
        enfant.stdout.take().map(|f| thread::spawn(move || lire(f))),
        enfant.stderr.take().map(|f| thread::spawn(move || lire(f))),
    ];
    let limite = Instant::now() + Duration::from_secs(60);
    let fin = loop {
        match enfant.try_wait() {
            Ok(Some(statut)) => break Ok(statut),
            Ok(None) if Instant::now() < limite => thread::sleep(Duration::from_millis(100)),
            Ok(None) => break Err("le moteur ne répond pas en 60 secondes".to_owned()),
            Err(e) => break Err(format!("essai du moteur impossible : {e}")),
        }
    };
    if fin.is_err() {
        // Il peut s'être terminé entre-temps : l'échec de l'arrêt ne change rien à l'essai raté.
        let _ = enfant.kill();
        let _ = enfant.wait();
    }
    let sortie: String = lecteurs
        .into_iter()
        .flatten()
        .filter_map(|l| l.join().ok())
        .collect();
    let statut = fin?;
    if !statut.success() {
        return Err(format!("le moteur s'arrête en erreur ({statut})"));
    }
    if !voit_une_carte(&sortie) {
        return Err("le moteur démarre mais ne voit pas de carte NVIDIA".to_owned());
    }
    Ok(())
}

fn lire(mut flux: impl Read) -> String {
    let mut octets = Vec::new();
    // Une lecture coupée donne ce qui est arrivé : l'essai juge là-dessus.
    let _ = flux.read_to_end(&mut octets);
    String::from_utf8_lossy(&octets).into_owned()
}

/// La liste des périphériques nomme une carte « CUDA0: … ».
fn voit_une_carte(sortie: &str) -> bool {
    sortie.lines().any(|l| l.trim_start().starts_with("CUDA0"))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;

    fn archive(dossier: &Path, noms: &[&str]) -> std::path::PathBuf {
        let chemin = dossier.join("moteur.zip");
        let mut zip = ZipWriter::new(File::create(&chemin).unwrap());
        for nom in noms {
            zip.start_file(*nom, SimpleFileOptions::default()).unwrap();
            zip.write_all(b"contenu").unwrap();
        }
        zip.finish().unwrap();
        chemin
    }

    #[test]
    fn un_sous_dossier_unique_est_remonte() {
        let temp = tempfile::tempdir().unwrap();
        let zip = archive(temp.path(), &["llama/llama-server.exe", "llama/ggml.dll"]);
        let vers = temp.path().join("moteur");
        extraire(&zip, &vers).unwrap();
        remonter(&vers).unwrap();
        assert!(vers.join(SERVEUR).is_file() && vers.join("ggml.dll").is_file());
    }

    #[test]
    fn un_nom_qui_sort_du_dossier_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let zip = archive(temp.path(), &["../dehors.dll"]);
        assert!(extraire(&zip, &temp.path().join("moteur")).is_err());
        assert!(!temp.path().join("dehors.dll").exists());
    }

    #[test]
    fn une_archive_sans_serveur_est_refusee() {
        let temp = tempfile::tempdir().unwrap();
        let zip = archive(temp.path(), &["ggml.dll"]);
        let vers = temp.path().join("moteur");
        extraire(&zip, &vers).unwrap();
        assert!(remonter(&vers).is_err());
    }

    #[test]
    fn seule_une_carte_cuda_compte() {
        assert!(voit_une_carte(
            "Available devices:\n  CUDA0: NVIDIA GeForce (16375 MiB)\n"
        ));
        assert!(!voit_une_carte("Available devices:\n"));
    }
}
