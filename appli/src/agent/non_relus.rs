//! Les dossiers où l'agent a écrit sans que l'utilisateur voie les différences. Tant qu'un dossier y est, la commande
//! de vérification demande l'accord : elle exécuterait du code que personne n'a relu. La marque reste d'un message et
//! d'une conversation à l'autre, et d'un lancement à l'autre.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;

fn fichier(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("non_relus.json")
}

fn cle(travail: &Path) -> String {
    travail.display().to_string().to_lowercase()
}

/// Un fichier illisible vaut « tout est à relire ».
fn lire(dossier: &Dossier) -> Option<BTreeSet<String>> {
    match fs::read_to_string(fichier(dossier)) {
        Ok(texte) => serde_json::from_str(&texte).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(BTreeSet::new()),
        Err(_) => None,
    }
}

fn changer(dossier: &Dossier, changer: impl FnOnce(&mut BTreeSet<String>)) -> Result<(), String> {
    let mut liste = lire(dossier).unwrap_or_default();
    changer(&mut liste);
    let texte = serde_json::to_vec_pretty(&liste).map_err(|e| e.to_string())?;
    ecrire_entier(&fichier(dossier), &texte).map_err(|e| e.to_string())
}

pub fn marquer(dossier: &Dossier, travail: &Path) -> Result<(), String> {
    changer(dossier, |l| {
        l.insert(cle(travail));
    })
}

/// L'utilisateur a accepté de lancer la vérification : ce dossier repart de zéro.
pub fn relu(dossier: &Dossier, travail: &Path) -> Result<(), String> {
    changer(dossier, |l| {
        l.remove(&cle(travail));
    })
}

pub fn a_relire(dossier: &Dossier, travail: &Path) -> bool {
    lire(dossier).is_none_or(|l| l.contains(&cle(travail)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_marque_reste_jusqu_a_l_accord() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let projet = Path::new(r"C:\Projet");
        assert!(!a_relire(&dossier, projet));
        marquer(&dossier, projet).unwrap();
        assert!(a_relire(&dossier, Path::new(r"c:\projet")));
        relu(&dossier, projet).unwrap();
        assert!(!a_relire(&dossier, projet));
        fs::write(fichier(&dossier), "pas du json").unwrap();
        assert!(a_relire(&dossier, projet));
    }
}
