//! Les chemins que l'agent a le droit de toucher : ceux du dossier de travail, et rien d'autre. Le nom vient du
//! modèle, donc d'une source non fiable : lui-même peut l'avoir lu dans un fichier piégé.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// Le dossier de travail d'une conversation, vérifié.
#[derive(Debug, Clone)]
pub struct Travail {
    racine: PathBuf,
}

impl Travail {
    /// Refuse ce qui n'est pas un dossier, la racine d'un disque, et les dossiers où l'agent ne doit jamais écrire.
    pub fn ouvrir(chemin: &Path, interdits: &[PathBuf]) -> Result<Self, String> {
        let racine = fs::canonicalize(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        if !racine.is_dir() {
            return Err(format!("{} n'est pas un dossier", chemin.display()));
        }
        if racine.parent().is_none() {
            return Err("choisis un dossier, pas un disque entier".to_owned());
        }
        for interdit in interdits.iter().filter_map(|i| fs::canonicalize(i).ok()) {
            // Ni un dossier protégé, ni un dossier qui le contient.
            if racine.starts_with(&interdit) || interdit.starts_with(&racine) {
                return Err(format!(
                    "{} contient des fichiers que l'agent ne doit pas toucher : choisis un dossier de travail",
                    chemin.display()
                ));
            }
        }
        Ok(Self { racine })
    }

    pub fn racine(&self) -> &Path {
        &self.racine
    }

    /// Le chemin complet d'un nom donné par le modèle, relatif au dossier de travail. Vide ou « . » : le dossier.
    pub fn resoudre(&self, nom: &str) -> Result<PathBuf, String> {
        let refus = || format!("chemin refusé : « {nom} » n'est pas dans le dossier de travail");
        let relatif = Path::new(nom.trim());
        let mut chemin = self.racine.clone();
        for partie in relatif.components() {
            match partie {
                Component::CurDir => {}
                // « : » désigne un flux secondaire sous Windows ; un point ou une espace finale y sont effacés.
                Component::Normal(p) => {
                    let texte = p.to_str().ok_or_else(refus)?;
                    if texte.contains(':') || texte.ends_with('.') || texte.ends_with(' ') {
                        return Err(refus());
                    }
                    chemin.push(p);
                }
                _ => return Err(refus()),
            }
        }
        if !self.contient(&chemin) {
            return Err(refus());
        }
        Ok(chemin)
    }

    /// Ce chemin mène-t-il dans le dossier de travail, à cet instant ? Un lien ou une jonction sur le trajet pourrait mener
    /// ailleurs : le plus proche ancêtre existant est résolu. À redemander juste avant d'écrire, si le temps a passé.
    pub fn contient(&self, chemin: &Path) -> bool {
        chemin
            .ancestors()
            .find(|a| fs::symlink_metadata(a).is_ok())
            .and_then(|existant| fs::canonicalize(existant).ok())
            .is_some_and(|resolu| resolu.starts_with(&self.racine))
    }

    /// Le chemin montré à l'utilisateur et au modèle, avec des « / ».
    /// Le chemin mène-t-il dans un dossier `.git` ? Ce qu'on y écrit peut s'exécuter tout seul.
    pub fn dans_git(&self, chemin: &Path) -> bool {
        let git = |p: &Path| p.components().any(|c| c.as_os_str().eq_ignore_ascii_case(".git"));
        // La partie existante est résolue : un nom court (« GIT~1 ») ou un lien ne trompent pas.
        let resolu = chemin.ancestors().find_map(|a| fs::canonicalize(a).ok());
        resolu.is_some_and(|r| git(&r)) || git(chemin.strip_prefix(&self.racine).unwrap_or(chemin))
    }

    pub fn relatif(&self, chemin: &Path) -> String {
        chemin
            .strip_prefix(&self.racine)
            .unwrap_or(chemin)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn travail() -> (tempfile::TempDir, Travail) {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join("projet");
        fs::create_dir_all(racine.join("src")).unwrap();
        let travail = Travail::ouvrir(&racine, &[]).unwrap();
        (temp, travail)
    }

    #[test]
    fn un_nom_relatif_reste_dans_le_dossier_meme_pour_un_fichier_neuf() {
        let (_t, travail) = travail();
        let chemin = travail.resoudre("./src/neuf/a.txt").unwrap();
        assert!(chemin.starts_with(travail.racine()));
        assert_eq!(travail.relatif(&chemin), "src/neuf/a.txt");
        assert_eq!(travail.resoudre("").unwrap(), travail.racine());
    }

    #[test]
    fn tout_ce_qui_sort_du_dossier_est_refuse() {
        let (_t, travail) = travail();
        for nom in [
            "../x",
            "src/../../x",
            "C:\\Windows\\x",
            "C:x",
            "/etc/passwd",
            "\\\\serveur\\partage\\x",
            "src/a.txt:flux",
            "src/..  ",
            "src/fin.",
        ] {
            assert!(travail.resoudre(nom).is_err(), "{nom}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn une_jonction_vers_l_exterieur_est_refusee() {
        let (temp, travail) = travail();
        let dehors = temp.path().join("dehors");
        fs::create_dir_all(&dehors).unwrap();
        let creee = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(
                travail
                    .racine()
                    .join("porte")
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\"),
            )
            .arg(&dehors)
            .output()
            .unwrap();
        assert!(creee.status.success());
        assert!(travail.resoudre("porte/x.txt").is_err());
    }

    #[test]
    fn un_dossier_protege_ou_qui_le_contient_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let donnees = temp.path().join("profil").join(".Aria-Atrium");
        fs::create_dir_all(&donnees).unwrap();
        let interdits = vec![donnees.clone()];
        assert!(Travail::ouvrir(&donnees, &interdits).is_err());
        assert!(Travail::ouvrir(&temp.path().join("profil"), &interdits).is_err());
    }
}
