//! Les presets de chat, dans `presets.json` du dossier de données. Sans ce fichier, les trois livrés avec la 0.27.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use serde::{Deserialize, Serialize};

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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Presets {
    pub format: u32,
    /// Le preset choisi d'office.
    pub defaut: String,
    pub presets: Vec<Preset>,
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
