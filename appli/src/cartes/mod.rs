//! Les cartes d'agent : qui travaille, avec quels droits. L'en-tête est imposé par l'appli (autonomie, outils,
//! étapes) ; le texte est suivi par le modèle. Les tiennes sont dans `agents\<nom>\AGENT.md` du dossier de données ;
//! quatre sont livrées, et une des tiennes du même nom les remplace.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};

use crate::competences::{CORPS_MAX, decouper, lire_borne, nom_valide, valeur};

const LIVREES: [(&str, &str); 4] = [
    ("chercheur", include_str!("chercheur.md")),
    ("github", include_str!("github.md")),
    ("polyvalent", include_str!("polyvalent.md")),
    ("relecteur", include_str!("relecteur.md")),
];
/// Celle d'une conversation qui n'en a pas choisi.
pub const D_OFFICE: &str = "polyvalent";
const DESCRIPTION_MAX: usize = 300;
pub const ETAPES_MAX: u32 = 100;
const COPIES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(4);

/// Ce que l'agent peut faire sans te le demander.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Autonomie {
    /// Il lit et cherche : rien n'est écrit ni lancé sur Windows.
    Lecture,
    /// Chaque écriture et chaque commande attendent ton accord.
    #[default]
    Demander,
    /// Il écrit dans le dossier sans demander ; les commandes demandent toujours.
    Ecriture,
}

impl Autonomie {
    fn lire(texte: &str) -> Self {
        match texte.trim().to_ascii_lowercase().as_str() {
            "demander" => Self::Demander,
            "ecriture" | "écriture" => Self::Ecriture,
            // Un mot inconnu ne donne aucun droit.
            _ => Self::Lecture,
        }
    }

    fn nom(self) -> &'static str {
        match self {
            Self::Lecture => "lecture",
            Self::Demander => "demander",
            Self::Ecriture => "ecriture",
        }
    }
}

/// Une famille d'outils, cochée ou non dans la carte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Famille {
    Fichiers,
    Powershell,
    Linux,
    Web,
    Artefacts,
    Competences,
    Memoire,
    Github,
}

const FAMILLES: [(Famille, &str); 8] = [
    (Famille::Fichiers, "fichiers"),
    (Famille::Powershell, "powershell"),
    (Famille::Linux, "linux"),
    (Famille::Web, "web"),
    (Famille::Artefacts, "artefacts"),
    (Famille::Competences, "competences"),
    (Famille::Memoire, "memoire"),
    (Famille::Github, "github"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Carte {
    pub nom: String,
    pub description: String,
    pub autonomie: Autonomie,
    pub outils: BTreeSet<Famille>,
    pub etapes: u32,
    pub corps: String,
    /// Livrée avec l'appli : la modifier en crée une à toi.
    #[serde(default)]
    pub livree: bool,
}

fn lue(nom: &str, texte: &str, livree: bool) -> Carte {
    let (entete, corps) = decouper(texte);
    let outils = valeur(&entete, "outils")
        .split(',')
        .filter_map(|mot| {
            FAMILLES
                .iter()
                .find(|(_, n)| mot.trim().eq_ignore_ascii_case(n))
                .map(|(f, _)| *f)
        })
        .collect();
    Carte {
        nom: nom.to_owned(),
        description: valeur(&entete, "description")
            .chars()
            .take(DESCRIPTION_MAX)
            .collect(),
        autonomie: Autonomie::lire(&valeur(&entete, "autonomie")),
        outils,
        etapes: valeur(&entete, "etapes")
            .parse()
            .unwrap_or(25)
            .clamp(1, ETAPES_MAX),
        corps,
        livree,
    }
}

/// La carte d'office, telle que livrée.
pub fn polyvalent() -> Carte {
    lue(D_OFFICE, include_str!("polyvalent.md"), true)
}

fn base(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("agents")
}

fn fichier(dossier: &Dossier, nom: &str) -> PathBuf {
    base(dossier).join(nom).join("AGENT.md")
}

/// Toutes les cartes, celle d'office en tête. Un fichier illisible est ignoré.
pub fn lister(dossier: &Dossier) -> Vec<Carte> {
    let mut toutes: BTreeMap<String, Carte> = LIVREES
        .iter()
        .map(|(nom, texte)| ((*nom).to_owned(), lue(nom, texte, true)))
        .collect();
    for entree in fs::read_dir(base(dossier)).into_iter().flatten().flatten() {
        let nom = entree.file_name().to_string_lossy().into_owned();
        if nom_valide(&nom)
            && let Ok(texte) = lire_borne(&fichier(dossier, &nom))
        {
            toutes.insert(nom.clone(), lue(&nom, &texte, false));
        }
    }
    let mut liste: Vec<Carte> = toutes.into_values().collect();
    liste.sort_by_key(|c| c.nom != D_OFFICE);
    liste
}

/// La carte `nom` ; si elle n'existe plus, celle d'office.
pub fn choisie(dossier: &Dossier, nom: Option<&str>) -> Carte {
    let toutes = lister(dossier);
    nom.and_then(|n| toutes.iter().find(|c| c.nom == n))
        .or_else(|| toutes.iter().find(|c| c.nom == D_OFFICE))
        .cloned()
        .unwrap_or_else(polyvalent)
}

/// Crée ou remplace une carte à toi, après une copie de l'ancienne. `neuve` refuse d'en écraser une.
pub fn enregistrer(dossier: &Dossier, carte: &Carte, neuve: bool) -> Result<(), String> {
    if !nom_valide(&carte.nom) {
        return Err(
            "le nom n'accepte que des minuscules, des chiffres et des tirets (40 au plus)".to_owned(),
        );
    }
    let description = carte.description.split_whitespace().collect::<Vec<_>>().join(" ");
    if description.is_empty() || description.chars().count() > DESCRIPTION_MAX {
        return Err("dis en une phrase à quoi sert la carte (300 caractères au plus)".to_owned());
    }
    let taille = carte.corps.chars().count();
    if taille > CORPS_MAX {
        return Err(format!(
            "instructions trop longues : {taille} caractères pour {CORPS_MAX} au plus"
        ));
    }
    let cible = fichier(dossier, &carte.nom);
    if cible.is_file() {
        if neuve {
            return Err(format!("tu as déjà une carte « {} »", carte.nom));
        }
        sauvegardes::sauvegarder(dossier, &cible).map_err(|e| e.to_string())?;
    }
    let outils: Vec<&str> = FAMILLES
        .iter()
        .filter(|(f, _)| carte.outils.contains(f))
        .map(|(_, n)| *n)
        .collect();
    let texte = format!(
        "---\nname: {}\ndescription: {description}\nautonomie: {}\noutils: {}\netapes: {}\n---\n{}\n",
        carte.nom,
        carte.autonomie.nom(),
        outils.join(", "),
        carte.etapes.clamp(1, ETAPES_MAX),
        carte.corps.replace("\r\n", "\n").trim()
    );
    ecrire_entier(&cible, texte.as_bytes()).map_err(|e| e.to_string())?;
    sauvegardes::elaguer(dossier, &cible, COPIES);
    Ok(())
}

pub fn supprimer(dossier: &Dossier, nom: &str) -> Result<(), String> {
    if !nom_valide(nom) {
        return Err("nom refusé".to_owned());
    }
    let cible = fichier(dossier, nom);
    sauvegardes::sauvegarder(dossier, &cible).map_err(|e| e.to_string())?;
    fs::remove_file(&cible).map_err(|e| format!("suppression impossible : {e}"))?;
    // Le dossier ne part que vide.
    let _ = fs::remove_dir(base(dossier).join(nom));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_cartes_livrees_ont_les_droits_annonces() {
        let temp = tempfile::tempdir().unwrap();
        let toutes = lister(&Dossier::a(temp.path()));
        assert_eq!(toutes[0].nom, D_OFFICE);
        let de = |nom: &str| toutes.iter().find(|c| c.nom == nom).unwrap();
        assert_eq!(de("polyvalent").autonomie, Autonomie::Demander);
        // GitHub, qui publie, ne vient pas avec la carte d'office.
        assert_eq!(de("polyvalent").outils.len(), FAMILLES.len() - 1);
        assert!(de("github").outils.contains(&Famille::Github));
        assert_eq!(de("relecteur").autonomie, Autonomie::Lecture);
        assert!(!de("relecteur").outils.contains(&Famille::Powershell));
        assert!(!de("chercheur").outils.contains(&Famille::Fichiers));
    }

    #[test]
    fn un_en_tete_douteux_ne_donne_aucun_droit() {
        let carte = lue(
            "x",
            "---\nautonomie: tout\noutils: web, root, shell\netapes: 9999\n---\nvas-y",
            false,
        );
        assert_eq!(carte.autonomie, Autonomie::Lecture);
        assert_eq!(carte.outils.into_iter().collect::<Vec<_>>(), [Famille::Web]);
        assert_eq!(carte.etapes, ETAPES_MAX);
        let sans_entete = lue("y", "fais tout", false);
        assert_eq!(sans_entete.autonomie, Autonomie::Lecture);
        assert!(sans_entete.outils.is_empty());
    }

    #[test]
    fn enregistrer_puis_relire_garde_les_droits() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let mut carte = polyvalent();
        carte.nom = "mienne".into();
        carte.autonomie = Autonomie::Ecriture;
        carte.outils = [Famille::Fichiers, Famille::Linux].into();
        carte.etapes = 60;
        enregistrer(&dossier, &carte, true).unwrap();
        assert!(enregistrer(&dossier, &carte, true).is_err());
        let relue = choisie(&dossier, Some("mienne"));
        assert_eq!(
            (relue.autonomie, relue.etapes, relue.outils),
            (carte.autonomie, 60, carte.outils)
        );
        supprimer(&dossier, "mienne").unwrap();
        assert_eq!(choisie(&dossier, Some("mienne")).nom, D_OFFICE);
    }
}
