//! Les réglages de l'agent qui ne sont pas dans les cartes, dans `agent.json`.

use std::fs;
use std::time::Duration;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use serde::{Deserialize, Serialize};

const LANGUES: [&str; 3] = ["fr-FR", "en-US", "all"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReglagesAgent {
    /// Au-delà, une commande est arrêtée.
    pub delai_minutes: u32,
    /// La langue demandée aux moteurs de recherche.
    pub langue: String,
    pub resultats: u32,
}

impl Default for ReglagesAgent {
    fn default() -> Self {
        Self {
            delai_minutes: 5,
            langue: LANGUES[0].to_owned(),
            resultats: 8,
        }
    }
}

impl ReglagesAgent {
    pub fn delai(&self) -> Duration {
        Duration::from_secs(u64::from(self.delai_minutes.clamp(1, 30)) * 60)
    }

    fn borne(mut self) -> Self {
        self.delai_minutes = self.delai_minutes.clamp(1, 30);
        self.resultats = self.resultats.clamp(3, 20);
        if !LANGUES.contains(&self.langue.as_str()) {
            self.langue = LANGUES[0].to_owned();
        }
        self
    }
}

pub fn lire(dossier: &Dossier) -> ReglagesAgent {
    fs::read_to_string(dossier.racine().join("agent.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<ReglagesAgent>(&t).ok())
        .unwrap_or_default()
        .borne()
}

pub fn ecrire(dossier: &Dossier, reglages: ReglagesAgent) -> Result<ReglagesAgent, String> {
    let reglages = reglages.borne();
    let texte = serde_json::to_vec_pretty(&reglages).map_err(|e| e.to_string())?;
    ecrire_entier(&dossier.racine().join("agent.json"), &texte).map_err(|e| e.to_string())?;
    Ok(reglages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_valeurs_restent_dans_leurs_bornes() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert_eq!(lire(&dossier), ReglagesAgent::default());
        let demande = ReglagesAgent {
            delai_minutes: 999,
            langue: "xx".into(),
            resultats: 0,
        };
        let garde = ecrire(&dossier, demande).unwrap();
        assert_eq!(
            (garde.delai_minutes, garde.langue.as_str(), garde.resultats),
            (30, "fr-FR", 3)
        );
        assert_eq!(garde.delai(), Duration::from_secs(1800));
    }
}
