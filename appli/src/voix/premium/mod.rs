//! La voix premium de la lecture (docs\FICHE.md, « Souvenirs et voix ») : Ming 3.0 (0,5B, inclusionAI, licence MIT),
//! voix intégrée UK_Charlotte, sur la carte graphique NVIDIA. Elle remplace la voix de Windows quand elle est installée.
//!
//! Comme la dictée, trois pièces qui ne se parlent que par des tubes (aucun port réseau, jamais) :
//!
//! - l'**interface** envoie une phrase à la fois et joue le son qui revient (WebAudio), pendant que la suivante se
//!   prépare ;
//! - un **processus à part** ([`client`]), le Python embarqué lancé sur `worker.py`, charge le modèle sur la carte et
//!   rend le son de chaque phrase. L'arrêter rend les 3 Go de mémoire vidéo ;
//! - l'appli le démarre à la demande, le garde tant qu'on lit, et l'arrête après un temps d'inactivité.
//!
//! Rien n'est installé sans le clic de l'utilisateur, et rien ne passe par `pip` : l'installation ([`installation`])
//! télécharge à des adresses figées le Python embarqué officiel, 50 roues (wheels) et le modèle, vérifie leur taille et
//! leur SHA-256, puis extrait les roues elle-même, sans exécuter le moindre script d'installation. Le code de Ming et le
//! travailleur sont dans l'exe (`code.rs`), pas téléchargés.

pub mod client;
mod code;
pub mod commandes;
pub mod installation;

use std::sync::OnceLock;

use aria_coeur::mises_a_jour::Version;
use serde::Deserialize;

/// Le moteur dans `moteurs\` du dossier commun : le Python embarqué, ses bibliothèques et le code.
pub const MOTEUR_ID: &str = "ming-tts";
/// La version de cet ensemble : elle monte quand les fichiers figés ci-dessous ou `code.rs` changent.
pub const MOTEUR_VERSION: Version = (1, 0, 0);
/// Le dossier du modèle sous `modeles\voix\` du dossier commun.
pub const MODELE_NOM: &str = "ming-3.0-tts-0.5b";

/// Les voix intégrées de Ming que l'appli propose : le travailleur n'en accepte pas d'autre.
pub const VOIX: [&str; 3] = ["UK_Charlotte", "UK_George", "US_Emma"];
/// La voix d'office : celle que l'auteur a choisie à l'oreille le 2026-12-18.
pub const VOIX_D_OFFICE: &str = "UK_Charlotte";

/// Les seuls serveurs d'où l'installation télécharge : le Python officiel, les roues de PyPI et de PyTorch, le modèle.
const SERVEURS: [&str; 4] = [
    "https://www.python.org/",
    "https://files.pythonhosted.org/",
    "https://download.pytorch.org/",
    "https://huggingface.co/",
];

/// Un fichier téléchargé : son adresse, sa taille et son empreinte SHA-256, connues d'avance.
#[derive(Debug, Clone, Deserialize)]
pub struct Fichier {
    pub nom: String,
    pub adresse: String,
    pub taille: u64,
    pub sha256: String,
}

/// Le modèle : un dépôt Hugging Face à une révision figée.
#[derive(Debug, Deserialize)]
pub struct Modele {
    pub depot: String,
    pub revision: String,
    pub fichiers: Vec<Fichier>,
}

/// Tout ce que l'installation télécharge.
#[derive(Debug, Deserialize)]
pub struct Epingles {
    pub format: u32,
    pub python: Fichier,
    pub roues: Vec<Fichier>,
    pub modele: Modele,
}

/// Un nom de fichier simple : ni séparateur, ni `:` (flux de données de NTFS), ni nom vide.
fn nom_simple(nom: &str) -> bool {
    !nom.is_empty() && nom != "." && nom != ".." && !nom.contains(['/', '\\', ':'])
}

fn hexa_minuscule(texte: &str, longueur: usize) -> bool {
    texte.len() == longueur
        && texte
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

impl Fichier {
    fn valider(&self) -> Result<(), String> {
        if !nom_simple(&self.nom) {
            return Err(format!("nom de fichier refusé : {}", self.nom));
        }
        if !SERVEURS.iter().any(|s| self.adresse.starts_with(s)) {
            return Err(format!(
                "{} : serveur non annoncé dans la fiche ({})",
                self.nom, self.adresse
            ));
        }
        if !hexa_minuscule(&self.sha256, 64) {
            return Err(format!("{} : empreinte mal formée", self.nom));
        }
        if self.taille == 0 || self.taille > 4 * 1024 * 1024 * 1024 {
            return Err(format!("{} : taille invraisemblable", self.nom));
        }
        Ok(())
    }
}

impl Epingles {
    /// Ce qui est figé est cohérent : adresses HTTPS de serveurs annoncés, empreintes bien formées, noms simples et
    /// uniques, révision du modèle dans chaque adresse du modèle.
    ///
    /// # Errors
    /// Le premier défaut trouvé.
    pub fn valider(&self) -> Result<(), String> {
        if self.format != 1 {
            return Err("format des empreintes inconnu".to_owned());
        }
        if !self.python.nom.ends_with(".zip") {
            return Err("l'archive de Python n'est pas un zip".to_owned());
        }
        self.python.valider()?;
        let mut vus = std::collections::BTreeSet::new();
        for roue in &self.roues {
            roue.valider()?;
            if !roue.nom.ends_with(".whl") || !vus.insert(roue.nom.to_lowercase()) {
                return Err(format!("{} : pas une roue, ou en double", roue.nom));
            }
        }
        if !hexa_minuscule(&self.modele.revision, 40) {
            return Err("révision du modèle mal formée".to_owned());
        }
        let racine = format!(
            "https://huggingface.co/{}/resolve/{}/",
            self.modele.depot, self.modele.revision
        );
        let mut vus = std::collections::BTreeSet::new();
        for fichier in &self.modele.fichiers {
            fichier.valider()?;
            if fichier.adresse != format!("{racine}{}", fichier.nom) || !vus.insert(fichier.nom.clone()) {
                return Err(format!(
                    "{} : pas à l'adresse du dépôt figé à sa révision, ou en double",
                    fichier.nom
                ));
            }
        }
        for requis in [
            "model.safetensors",
            "config.json",
            "tokenizer.json",
            "campplus.onnx",
        ] {
            if !vus.contains(requis) {
                return Err(format!("le modèle n'a pas {requis}"));
            }
        }
        Ok(())
    }

    /// Ce que le moteur demande de télécharger : le Python et les roues.
    pub fn taille_moteur(&self) -> u64 {
        self.python.taille + self.roues.iter().map(|r| r.taille).sum::<u64>()
    }

    /// Ce que le modèle demande de télécharger.
    pub fn taille_modele(&self) -> u64 {
        self.modele.fichiers.iter().map(|f| f.taille).sum()
    }
}

/// Les empreintes figées, lues une fois et validées.
///
/// # Errors
/// Le fichier embarqué est illisible ou incohérent : un défaut de l'exe, que les tests attrapent.
pub fn epingles() -> Result<&'static Epingles, String> {
    static EPINGLES: OnceLock<Result<Epingles, String>> = OnceLock::new();
    EPINGLES
        .get_or_init(|| {
            let lues: Epingles = serde_json::from_str(include_str!("epingles.json"))
                .map_err(|e| format!("empreintes de la voix premium illisibles : {e}"))?;
            lues.valider()?;
            Ok(lues)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Une voix demandée par l'interface : l'une des voix proposées, sinon celle d'office.
pub fn voix_permise(demandee: &str) -> &'static str {
    VOIX.iter()
        .copied()
        .find(|v| *v == demandee)
        .unwrap_or(VOIX_D_OFFICE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_empreintes_embarquees_sont_coherentes() {
        let e = epingles().expect("les empreintes de l'exe sont valides");
        assert_eq!(e.roues.len(), 50);
        assert_eq!(e.modele.fichiers.len(), 11);
        assert!(e.taille_moteur() > 2_000_000_000 && e.taille_moteur() < 3_000_000_000);
        assert!(e.taille_modele() > 2_900_000_000 && e.taille_modele() < 3_100_000_000);
    }

    fn lues() -> Epingles {
        serde_json::from_str(include_str!("epingles.json")).unwrap()
    }

    #[test]
    fn une_adresse_hors_https_ou_d_un_serveur_non_annonce_est_refusee() {
        let mut e = lues();
        e.roues[0].adresse = e.roues[0].adresse.replacen("https://", "http://", 1);
        assert!(e.valider().is_err());
        let mut e = lues();
        e.roues[1].adresse = "https://exemple.invalid/x.whl".to_owned();
        assert!(e.valider().unwrap_err().contains("serveur non annoncé"));
    }

    #[test]
    fn une_empreinte_mal_formee_ou_en_majuscules_est_refusee() {
        let mut e = lues();
        e.roues[2].sha256 = e.roues[2].sha256.to_uppercase();
        assert!(e.valider().is_err());
        let mut e = lues();
        e.python.sha256 = "abc".to_owned();
        assert!(e.valider().is_err());
    }

    #[test]
    fn un_nom_avec_un_separateur_ou_en_double_est_refuse() {
        let mut e = lues();
        e.roues[3].nom = "..\\evil.whl".to_owned();
        assert!(e.valider().is_err());
        let mut e = lues();
        e.roues[4].nom = e.roues[5].nom.clone();
        assert!(e.valider().is_err());
        let mut e = lues();
        e.modele.fichiers[0].nom = "a:b".to_owned();
        assert!(e.valider().is_err());
    }

    #[test]
    fn le_modele_est_a_la_revision_figee() {
        let mut e = lues();
        e.modele.fichiers[1].adresse = e.modele.fichiers[1].adresse.replace(&e.modele.revision, "main");
        assert!(e.valider().unwrap_err().contains("révision"));
        let mut e = lues();
        e.modele.revision = "main".to_owned();
        assert!(e.valider().is_err());
        // Un autre dépôt, même à la bonne révision, n'est pas celui qu'on a relevé.
        let mut e = lues();
        e.modele.depot = "autre/depot".to_owned();
        assert!(e.valider().is_err());
    }

    #[test]
    fn un_fichier_requis_du_modele_ne_peut_pas_manquer() {
        let mut e = lues();
        e.modele.fichiers.retain(|f| f.nom != "model.safetensors");
        assert!(e.valider().unwrap_err().contains("model.safetensors"));
    }

    #[test]
    fn seules_les_voix_proposees_passent() {
        assert_eq!(voix_permise("US_Emma"), "US_Emma");
        assert_eq!(voix_permise("UK_George"), "UK_George");
        assert_eq!(voix_permise("n'importe quoi"), VOIX_D_OFFICE);
        assert_eq!(voix_permise(""), VOIX_D_OFFICE);
        assert_eq!(voix_permise("UK_Charlotte; rm -rf"), VOIX_D_OFFICE);
    }
}
