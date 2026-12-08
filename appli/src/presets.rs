//! La façon de répondre de base et les instructions permanentes, dans `presets.json` du dossier de données. Chaque
//! modèle la remplace par sa fiche ; la base est le preset « d'office » repris de la 0.27, sinon celui livré.

use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const FORMAT: u32 = 1;

/// Les réglages d'échantillonnage d'un preset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub nom: String,
    pub temperature: f64,
    pub top_p: f64,
    pub top_k: u32,
    pub min_p: f64,
    pub presence_penalty: f64,
    pub max_tokens: u32,
    /// `None` laisse le modèle décider de réfléchir ou non.
    pub reflexion: Option<bool>,
    #[serde(default = "sans_penalite")]
    pub repeat_penalty: f64,
    /// `None` : une graine tirée à chaque réponse.
    #[serde(default)]
    pub graine: Option<u32>,
    /// Les réglages d'échantillonnage avancés, tels que le moteur les nomme.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub extras: Map<String, Value>,
}

fn sans_penalite() -> f64 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Presets {
    pub format: u32,
    /// Le preset choisi d'office.
    pub defaut: String,
    pub presets: Vec<Preset>,
    /// Données au modèle au début de chaque conversation, quel que soit le preset.
    #[serde(default)]
    pub instructions: String,
}

fn livre(
    id: &str,
    nom: &str,
    (temperature, top_p, top_k, min_p): (f64, f64, u32, f64),
    presence_penalty: f64,
    max_tokens: u32,
    reflexion: Option<bool>,
) -> Preset {
    Preset {
        id: id.to_owned(),
        nom: nom.to_owned(),
        temperature,
        top_p,
        top_k,
        min_p,
        presence_penalty,
        max_tokens,
        reflexion,
        repeat_penalty: sans_penalite(),
        graine: None,
        extras: Map::new(),
    }
}

impl Default for Presets {
    fn default() -> Self {
        Self {
            format: FORMAT,
            defaut: "defaut".to_owned(),
            presets: vec![
                livre("defaut", "Par défaut", (0.7, 0.95, 40, 0.05), 0.0, 4096, None),
                livre(
                    "reflexion",
                    "Réflexion",
                    (1.0, 0.95, 20, 0.0),
                    1.0,
                    16384,
                    Some(true),
                ),
                livre("rapide", "Rapide", (0.7, 0.8, 20, 0.0), 1.5, 8192, Some(false)),
            ],
            instructions: String::new(),
        }
    }
}

fn chemin(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("presets.json")
}

pub fn lire(dossier: &Dossier) -> Result<Presets, String> {
    let chemin = chemin(dossier);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Presets::default()),
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    serde_json::from_str::<Presets>(&texte)
        .ok()
        .filter(|p| p.format == FORMAT && !p.presets.is_empty())
        .ok_or_else(|| format!("{} est illisible", chemin.display()))
}

pub fn ecrire(dossier: &Dossier, presets: &Presets) -> Result<(), String> {
    let texte = serde_json::to_vec_pretty(presets).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin(dossier), &texte).map_err(|e| e.to_string())
}

const INSTRUCTIONS_MAX: usize = 4_000;
const COPIES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(4);

/// La façon de répondre dont chaque fiche part.
pub fn base(dossier: &Dossier) -> Result<Preset, String> {
    let tous = lire(dossier)?;
    let choisi = tous.presets.iter().position(|p| p.id == tous.defaut).unwrap_or(0);
    tous.presets
        .into_iter()
        .nth(choisi)
        .ok_or_else(|| "aucune façon de répondre".to_owned())
}

/// Modifie le fichier, après une copie.
fn modifier(
    dossier: &Dossier,
    changer: impl FnOnce(&mut Presets) -> Result<(), String>,
) -> Result<Presets, String> {
    let mut presets = lire(dossier)?;
    changer(&mut presets)?;
    let fichier = chemin(dossier);
    if fichier.is_file() {
        sauvegardes::sauvegarder(dossier, &fichier).map_err(|e| e.to_string())?;
    }
    ecrire(dossier, &presets)?;
    sauvegardes::elaguer(dossier, &fichier, COPIES);
    Ok(presets)
}

pub fn ecrire_instructions(dossier: &Dossier, instructions: &str) -> Result<Presets, String> {
    if instructions.chars().count() > INSTRUCTIONS_MAX {
        return Err(format!("{INSTRUCTIONS_MAX} caractères au plus"));
    }
    modifier(dossier, |tous| {
        tous.instructions = instructions.replace("\r\n", "\n").trim().to_owned();
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_base_est_le_preset_d_office_et_un_ancien_fichier_se_lit() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert_eq!(base(&dossier).unwrap().id, "defaut");
        // Un fichier de la 0.27 n'a ni graine, ni pénalité de répétition, ni instructions.
        ecrire_entier(&chemin(&dossier), br#"{"format":1,"defaut":"b","presets":[{"id":"a","nom":"A","temperature":0.5,"topP":0.9,"topK":4,"minP":0.0,"presencePenalty":0.0,"maxTokens":100,"reflexion":null},{"id":"b","nom":"B","temperature":0.2,"topP":0.9,"topK":4,"minP":0.0,"presencePenalty":0.0,"maxTokens":100,"reflexion":null}]}"#).unwrap();
        let b = base(&dossier).unwrap();
        assert_eq!((b.id.as_str(), b.repeat_penalty, b.graine), ("b", 1.0, None));
        let lu = ecrire_instructions(&dossier, " Tutoie-moi. ").unwrap();
        assert_eq!(lu.instructions, "Tutoie-moi.");
        assert!(!sauvegardes::lister(&dossier).is_empty());
    }
}
