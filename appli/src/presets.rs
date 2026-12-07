//! Les presets de chat, dans `presets.json` du dossier de données. Sans ce fichier, les trois livrés avec la 0.27.

use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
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
    #[serde(default = "sans_penalite")]
    pub repeat_penalty: f64,
    /// `None` : une graine tirée à chaque réponse.
    #[serde(default)]
    pub graine: Option<u32>,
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

const NOM_MAX: usize = 40;
const INSTRUCTIONS_MAX: usize = 4_000;
const PRESETS_MAX: usize = 30;
const COPIES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(4);

/// Ramène chaque valeur dans ce que le moteur accepte.
fn borne(mut p: Preset) -> Result<Preset, String> {
    p.nom = p.nom.split_whitespace().collect::<Vec<_>>().join(" ");
    if p.nom.is_empty() || p.nom.chars().count() > NOM_MAX {
        return Err(format!("donne au preset un nom de {NOM_MAX} caractères au plus"));
    }
    let entre = |v: f64, min: f64, max: f64| if v.is_finite() { v.clamp(min, max) } else { min };
    p.temperature = entre(p.temperature, 0.0, 2.0);
    p.top_p = entre(p.top_p, 0.0, 1.0);
    p.min_p = entre(p.min_p, 0.0, 1.0);
    p.presence_penalty = entre(p.presence_penalty, -2.0, 2.0);
    p.repeat_penalty = entre(p.repeat_penalty, 0.5, 2.0);
    p.top_k = p.top_k.min(1000);
    p.max_tokens = p.max_tokens.clamp(16, 131_072);
    Ok(p)
}

/// Modifie les presets, après une copie du fichier.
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

/// Remplace le preset du même identifiant, ou l'ajoute s'il est neuf (identifiant vide).
pub fn enregistrer(dossier: &Dossier, preset: Preset) -> Result<Presets, String> {
    let mut preset = borne(preset)?;
    modifier(dossier, |tous| {
        if preset.id.is_empty() {
            if tous.presets.len() >= PRESETS_MAX {
                return Err("trop de presets".to_owned());
            }
            let libre = (1..)
                .map(|n| format!("perso-{n}"))
                .find(|id| !tous.presets.iter().any(|p| &p.id == id));
            preset.id = libre.unwrap_or_default();
            tous.presets.push(preset);
            return Ok(());
        }
        let ancien = tous.presets.iter_mut().find(|p| p.id == preset.id);
        *ancien.ok_or_else(|| "ce preset n'existe plus".to_owned())? = preset;
        Ok(())
    })
}

pub fn supprimer(dossier: &Dossier, id: &str) -> Result<Presets, String> {
    modifier(dossier, |tous| {
        if tous.presets.len() == 1 {
            return Err("garde au moins un preset".to_owned());
        }
        tous.presets.retain(|p| p.id != id);
        if !tous.presets.iter().any(|p| p.id == tous.defaut) {
            tous.defaut = tous.presets.first().map(|p| p.id.clone()).unwrap_or_default();
        }
        Ok(())
    })
}

pub fn choisir_defaut(dossier: &Dossier, id: &str) -> Result<Presets, String> {
    modifier(dossier, |tous| {
        if !tous.presets.iter().any(|p| p.id == id) {
            return Err("ce preset n'existe plus".to_owned());
        }
        tous.defaut = id.to_owned();
        Ok(())
    })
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
    fn un_preset_neuf_est_borne_et_un_ancien_fichier_se_lit() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let mut neuf = Presets::default().presets.remove(0);
        neuf.id = String::new();
        neuf.nom = "  Mon   essai ".into();
        neuf.temperature = 9.0;
        neuf.max_tokens = 1;
        let tous = enregistrer(&dossier, neuf).unwrap();
        let p = tous.presets.last().unwrap();
        assert_eq!((p.id.as_str(), p.nom.as_str()), ("perso-1", "Mon essai"));
        assert_eq!((p.temperature, p.max_tokens), (2.0, 16));
        // Un fichier de la 0.27 n'a ni graine, ni pénalité de répétition, ni instructions.
        ecrire_entier(&chemin(&dossier), br#"{"format":1,"defaut":"a","presets":[{"id":"a","nom":"A","temperature":0.5,"topP":0.9,"topK":4,"minP":0.0,"presencePenalty":0.0,"maxTokens":100,"reflexion":null}]}"#).unwrap();
        let lu = lire(&dossier).unwrap();
        assert_eq!((lu.presets[0].repeat_penalty, lu.presets[0].graine), (1.0, None));
        assert!(lu.instructions.is_empty());
    }

    #[test]
    fn on_garde_un_preset_et_un_defaut_valable() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let tous = supprimer(&dossier, "defaut").unwrap();
        assert_eq!(tous.defaut, "reflexion");
        supprimer(&dossier, "reflexion").unwrap();
        assert!(supprimer(&dossier, "rapide").is_err());
        assert!(choisir_defaut(&dossier, "inconnu").is_err());
        assert_eq!(
            ecrire_instructions(&dossier, " Tutoie-moi. ")
                .unwrap()
                .instructions,
            "Tutoie-moi."
        );
        assert!(!sauvegardes::lister(&dossier).is_empty());
    }
}
