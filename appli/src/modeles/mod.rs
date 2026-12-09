//! Les modèles GGUF présents sur le PC, lus là où ils sont : dossier commun des applis Aria, ancien dossier de la
//! 0.27, LM Studio, et les dossiers que l'utilisateur ajoute. Rien n'y est déplacé ni supprimé sans l'accord de
//! l'utilisateur.

pub mod deplacement;
pub mod fiche;
pub mod gguf;
pub mod suppression;

use self::fiche::{AncienChargement, Valeurs};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use serde::{Deserialize, Serialize};

const FORMAT: u32 = 1;
/// Un modèle est rangé à deux ou trois dossiers de profondeur : au-delà, on ne cherche plus.
const PROFONDEUR_MAX: usize = 5;

/// Un dossier où chercher des modèles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub nom: String,
    pub chemin: String,
    /// Ajouté par l'utilisateur : lui seul peut être retiré de la liste.
    pub ajoutee: bool,
    pub presente: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Modele {
    /// Le chemin du fichier (du premier morceau pour un modèle découpé).
    pub chemin: String,
    pub nom: String,
    pub source: String,
    /// Octets, tous les morceaux compris.
    pub taille: u64,
    pub contexte: Option<u64>,
    pub vision: bool,
    pub fork: bool,
    pub probleme: Option<String>,
    /// Le contexte retenu pour ce modèle, à la place de celui d'office.
    pub contexte_choisi: Option<u32>,
    pub defaut: bool,
}

/// Le contexte d'un modèle jamais réglé : choisi le 2026-12-08, borné à ce que le modèle accepte.
const CONTEXTE_D_OFFICE: u32 = 65_536;

/// `maximum` est le contexte que le fichier du modèle annonce.
pub fn contexte_d_office(maximum: Option<u64>) -> u32 {
    maximum
        .and_then(|m| u32::try_from(m).ok())
        .map_or(CONTEXTE_D_OFFICE, |m| CONTEXTE_D_OFFICE.min(m.max(512)))
}

/// Les choix de l'utilisateur sur ses modèles, dans `modeles.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Reglages {
    format: u32,
    dossiers: Vec<String>,
    /// Le contexte retenu pour un modèle, par son chemin.
    #[serde(default)]
    contextes: BTreeMap<String, u32>,
    #[serde(default)]
    defaut: Option<String>,
    /// La fiche d'un modèle, par son chemin ; absente : rien n'est réglé.
    #[serde(default)]
    fiches: BTreeMap<String, Valeurs>,
    /// Ce que les versions d'essai retenaient, repris tant que la fiche n'est pas enregistrée.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    chargements: BTreeMap<String, AncienChargement>,
}

impl Reglages {
    pub fn dossiers(&self) -> &[String] {
        &self.dossiers
    }

    pub fn contexte(&self, chemin: &str) -> Option<u32> {
        self.contextes.get(chemin).copied()
    }

    pub fn fiche(&self, chemin: &str) -> Valeurs {
        match self.fiches.get(chemin) {
            Some(valeurs) => valeurs.clone(),
            None => self
                .chargements
                .get(chemin)
                .map(AncienChargement::valeurs)
                .unwrap_or_default(),
        }
    }

    pub fn defaut(&self) -> Option<&str> {
        self.defaut.as_deref()
    }
}

fn fichier_reglages(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("modeles.json")
}

pub fn reglages(dossier: &Dossier) -> Result<Reglages, String> {
    let chemin = fichier_reglages(dossier);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Reglages {
                format: FORMAT,
                ..Reglages::default()
            });
        }
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    serde_json::from_str::<Reglages>(&texte)
        .ok()
        .filter(|r| r.format == FORMAT)
        .ok_or_else(|| format!("{} est illisible, rien n'a été modifié", chemin.display()))
}

fn modifier(dossier: &Dossier, changer: impl FnOnce(&mut Reglages)) -> Result<(), String> {
    let mut reglages = reglages(dossier)?;
    changer(&mut reglages);
    let texte = serde_json::to_vec_pretty(&reglages).map_err(|e| e.to_string())?;
    ecrire_entier(&fichier_reglages(dossier), &texte).map_err(|e| e.to_string())
}

pub fn ajouter_dossier(dossier: &Dossier, chemin: &str) -> Result<(), String> {
    if !Path::new(chemin).is_dir() {
        return Err(format!("{chemin} n'est pas un dossier"));
    }
    modifier(dossier, |r| {
        if !r.dossiers.iter().any(|d| d.eq_ignore_ascii_case(chemin)) {
            r.dossiers.push(chemin.to_owned());
        }
    })
}

/// Retire un dossier de la liste ; le dossier lui-même n'est pas touché.
pub fn retirer_dossier(dossier: &Dossier, chemin: &str) -> Result<(), String> {
    modifier(dossier, |r| r.dossiers.retain(|d| d != chemin))
}

pub fn retenir_contexte(dossier: &Dossier, chemin: &str, contexte: u32) -> Result<(), String> {
    modifier(dossier, |r| {
        r.contextes.insert(chemin.to_owned(), contexte);
    })
}

/// Retient la fiche d'un modèle, déjà vérifiée.
pub fn retenir_fiche(dossier: &Dossier, chemin: &str, valeurs: Valeurs) -> Result<(), String> {
    modifier(dossier, |r| {
        r.chargements.remove(chemin);
        if valeurs.is_empty() {
            r.fiches.remove(chemin);
        } else {
            r.fiches.insert(chemin.to_owned(), valeurs);
        }
    })
}

pub fn definir_defaut(dossier: &Dossier, chemin: &str) -> Result<(), String> {
    modifier(dossier, |r| r.defaut = Some(chemin.to_owned()))
}

/// Les réglages suivent les fichiers déplacés : contexte, fiche et modèle par défaut.
pub fn suivre(dossier: &Dossier, deplaces: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    modifier(dossier, |r| {
        for (de, vers) in deplaces {
            let (de, vers) = (de.display().to_string(), vers.display().to_string());
            if let Some(contexte) = r.contextes.remove(&de) {
                r.contextes.insert(vers.clone(), contexte);
            }
            if let Some(valeurs) = r.fiches.remove(&de) {
                r.fiches.insert(vers.clone(), valeurs);
            }
            if let Some(reglage) = r.chargements.remove(&de) {
                r.chargements.insert(vers.clone(), reglage);
            }
            if r.defaut.as_deref() == Some(de.as_str()) {
                r.defaut = Some(vers);
            }
        }
    })
}

/// Les dossiers où chercher : les trois connus, puis ceux de l'utilisateur.
pub fn sources(commun: &Path, profil: &Path, ajoutes: &[String]) -> Vec<Source> {
    let connues = [
        ("Dossier commun", commun.to_path_buf()),
        (
            "Pilote 0.27",
            crate::reprise::ancien_dossier(profil).join("models"),
        ),
        ("LM Studio", profil.join(".lmstudio").join("models")),
    ];
    let connues = connues
        .into_iter()
        .map(|(nom, chemin)| (nom.to_owned(), chemin, false));
    let ajoutees = ajoutes.iter().map(|texte| {
        let chemin = PathBuf::from(texte);
        let nom = chemin
            .file_name()
            .map_or_else(|| texte.clone(), |n| n.to_string_lossy().into_owned());
        (nom, chemin, true)
    });
    connues
        .chain(ajoutees)
        .map(|(nom, chemin, ajoutee)| Source {
            nom,
            presente: chemin.is_dir(),
            chemin: chemin.display().to_string(),
            ajoutee,
        })
        .collect()
}

/// « nom-00001-of-00003 » → (« nom », 1, 3).
pub fn morceau(nom: &str) -> Option<(&str, u32, u32)> {
    let (debut, total) = nom.rsplit_once("-of-")?;
    let (base, numero) = debut.rsplit_once('-')?;
    let chiffres = |t: &str| (t.len() == 5).then(|| t.parse::<u32>().ok()).flatten();
    Some((base, chiffres(numero)?, chiffres(total)?))
}

/// Les modèles d'un dossier et de ses sous-dossiers. Un fichier vu par deux sources n'est compté qu'une fois.
fn parcourir(
    dossier: &Path,
    source: &str,
    profondeur: usize,
    vus: &mut BTreeSet<PathBuf>,
    trouves: &mut Vec<Modele>,
) {
    let mut sous_dossiers = Vec::new();
    let mut fichiers: Vec<(String, PathBuf, u64)> = Vec::new();
    for entree in fs::read_dir(dossier).into_iter().flatten().flatten() {
        // Les liens ne sont pas suivis : pas de boucle possible.
        let Ok(genre) = entree.file_type() else { continue };
        if genre.is_dir() {
            sous_dossiers.push(entree.path());
            continue;
        }
        let chemin = entree.path();
        let est_gguf = chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf"));
        if !genre.is_file() || !est_gguf {
            continue;
        }
        let Some(nom) = chemin.file_stem().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let taille = entree.metadata().map(|m| m.len()).unwrap_or(0);
        fichiers.push((nom, chemin, taille));
    }
    fichiers.sort();

    let vision = fichiers.iter().any(|(n, ..)| n.to_lowercase().contains("mmproj"));
    // Nom sans numéro de morceau → (premier fichier, taille totale, morceaux présents, morceaux attendus).
    let mut modeles: BTreeMap<String, (PathBuf, u64, u32, u32)> = BTreeMap::new();
    for (nom, chemin, taille) in fichiers {
        let minuscules = nom.to_lowercase();
        // La vision et les brouillons d'accélération accompagnent un modèle : ce n'en sont pas.
        if minuscules.contains("mmproj") || minuscules.starts_with("mtp-") {
            continue;
        }
        let (base, attendus) = match morceau(&nom) {
            Some((base, _, total)) => (base.to_owned(), total),
            None => (nom, 1),
        };
        let modele = modeles.entry(base).or_insert((chemin, 0, 0, attendus));
        modele.1 += taille;
        modele.2 += 1;
    }
    for (nom, (premier, taille, presents, attendus)) in modeles {
        let cle = fs::canonicalize(&premier).unwrap_or_else(|_| premier.clone());
        if !vus.insert(cle) {
            continue;
        }
        let (entete, mut probleme) = match gguf::lire(&premier) {
            Ok(entete) => (entete, None),
            Err(e) => (gguf::EnTete::default(), Some(e)),
        };
        if entete.genre.as_deref().is_some_and(|g| g != "model") {
            continue;
        }
        if presents < attendus {
            probleme = Some(format!("incomplet : {presents} morceau(x) sur {attendus}"));
        }
        trouves.push(Modele {
            chemin: premier.display().to_string(),
            nom,
            source: source.to_owned(),
            taille,
            contexte: entete.contexte,
            vision,
            fork: entete.propre_au_fork,
            probleme,
            contexte_choisi: None,
            defaut: false,
        });
    }
    if profondeur < PROFONDEUR_MAX {
        sous_dossiers.sort();
        for sous in sous_dossiers {
            parcourir(&sous, source, profondeur + 1, vus, trouves);
        }
    }
}

/// Tous les modèles des sources, par nom.
pub fn inventorier(sources: &[Source]) -> Vec<Modele> {
    let mut vus = BTreeSet::new();
    let mut trouves = Vec::new();
    for source in sources.iter().filter(|s| s.presente) {
        parcourir(Path::new(&source.chemin), &source.nom, 0, &mut vus, &mut trouves);
    }
    trouves.sort_by_key(|m| m.nom.to_lowercase());
    trouves
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poser(dossier: &Path, nom: &str, contenu: &[u8]) {
        fs::create_dir_all(dossier).unwrap();
        fs::write(dossier.join(nom), contenu).unwrap();
    }

    fn source(chemin: &Path) -> Source {
        Source {
            nom: "essai".into(),
            chemin: chemin.display().to_string(),
            ajoutee: true,
            presente: true,
        }
    }

    #[test]
    fn le_contexte_d_office_ne_depasse_pas_celui_du_modele() {
        assert_eq!(contexte_d_office(None), 65_536);
        assert_eq!(contexte_d_office(Some(8192)), 8192);
        assert_eq!(contexte_d_office(Some(1_000_000)), 65_536);
    }

    #[test]
    fn un_modele_decoupe_ne_compte_qu_une_fois_avec_sa_vision() {
        let temp = tempfile::tempdir().unwrap();
        let depot = temp.path().join("auteur").join("depot");
        let contenu = gguf::exemple::gguf(1);
        poser(&depot, "m-00001-of-00002.gguf", &contenu);
        poser(&depot, "m-00002-of-00002.gguf", &contenu);
        poser(&depot, "mmproj-m.gguf", &contenu);
        poser(&depot, "mtp-m.gguf", &contenu);
        poser(&depot, "note.txt", b"x");
        let modeles = inventorier(&[source(temp.path()), source(temp.path())]);
        assert_eq!(modeles.len(), 1);
        let m = &modeles[0];
        assert_eq!((m.nom.as_str(), m.vision, m.fork), ("m", true, false));
        assert_eq!(m.taille, 2 * contenu.len() as u64);
        assert_eq!(m.probleme, None);
    }

    #[test]
    fn un_modele_incomplet_ou_illisible_le_dit() {
        let temp = tempfile::tempdir().unwrap();
        poser(temp.path(), "a-00001-of-00002.gguf", &gguf::exemple::gguf(142));
        poser(temp.path(), "b.gguf", b"pas un gguf");
        let modeles = inventorier(&[source(temp.path())]);
        assert!(
            modeles[0].fork
                && modeles[0]
                    .probleme
                    .as_deref()
                    .is_some_and(|p| p.contains("1 morceau"))
        );
        assert!(modeles[1].probleme.is_some());
    }

    #[test]
    fn les_reglages_suivent_un_modele_deplace() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        retenir_contexte(&dossier, "ancien", 50176).unwrap();
        definir_defaut(&dossier, "ancien").unwrap();
        suivre(&dossier, &[("ancien".into(), "neuf".into())]).unwrap();
        let r = reglages(&dossier).unwrap();
        assert_eq!((r.contexte("neuf"), r.contexte("ancien")), (Some(50176), None));
        assert_eq!(r.defaut(), Some("neuf"));
    }

    #[test]
    fn un_dossier_ajoute_puis_retire_reste_intact_sur_le_disque() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let modeles = temp.path().join("mes-modeles");
        poser(&modeles, "x.gguf", b"x");
        let chemin = modeles.display().to_string();
        ajouter_dossier(&dossier, &chemin).unwrap();
        ajouter_dossier(&dossier, &chemin).unwrap();
        assert_eq!(
            reglages(&dossier).unwrap().dossiers(),
            std::slice::from_ref(&chemin)
        );
        retirer_dossier(&dossier, &chemin).unwrap();
        assert!(reglages(&dossier).unwrap().dossiers().is_empty());
        assert!(modeles.join("x.gguf").is_file());
        assert!(ajouter_dossier(&dossier, "Z:\\nulle part").is_err());
    }
}
