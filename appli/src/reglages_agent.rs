//! Les réglages de l'agent, dans `agent.json`.

use std::time::Duration;

use aria_coeur::Dossier;
use serde::{Deserialize, Serialize};

use crate::fichier_reglages;

const FICHIER: &str = "agent.json";
const LANGUES: [&str; 3] = ["fr-FR", "en-US", "all"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReglagesAgent {
    /// Au-delà, une commande est arrêtée.
    pub delai_minutes: u32,
    /// La langue demandée aux moteurs de recherche.
    pub langue: String,
    pub resultats: u32,
    /// Proposer le navigateur piloté au modèle. Éteint d'office.
    pub navigateur: bool,
    /// Les adresses du réseau local qu'il peut ouvrir, « hôte » ou « hôte:port ».
    pub exceptions: Vec<String>,
}

impl Default for ReglagesAgent {
    fn default() -> Self {
        Self {
            delai_minutes: 5,
            langue: LANGUES[0].to_owned(),
            resultats: 8,
            navigateur: false,
            exceptions: Vec::new(),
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
        // Un nom d'hôte et au besoin un port : ni adresse complète, ni caractère qui élargirait la règle.
        self.exceptions = self
            .exceptions
            .iter()
            .map(|e| e.trim().to_ascii_lowercase())
            .filter(|e| {
                (1..=100).contains(&e.len())
                    && e.chars()
                        .all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c))
            })
            .take(20)
            .collect();
        self
    }
}

pub fn lire(dossier: &Dossier) -> ReglagesAgent {
    fichier_reglages::lire::<ReglagesAgent>(dossier, FICHIER).borne()
}

pub fn ecrire(dossier: &Dossier, reglages: ReglagesAgent) -> Result<ReglagesAgent, String> {
    let reglages = reglages.borne();
    fichier_reglages::ecrire(dossier, FICHIER, &reglages)?;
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
            navigateur: true,
            exceptions: vec![
                " NAS.local:5000 ".into(),
                "http://x/".into(),
                "*".into(),
                "192.168.1.10".into(),
            ],
        };
        let garde = ecrire(&dossier, demande).unwrap();
        assert_eq!(
            (garde.delai_minutes, garde.langue.as_str(), garde.resultats),
            (30, "fr-FR", 3)
        );
        assert_eq!(garde.delai(), Duration::from_secs(1800));
        assert_eq!(garde.exceptions, ["nas.local:5000", "192.168.1.10"]);
    }

    #[test]
    fn une_valeur_illisible_ne_remet_pas_les_autres_a_zero() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        std::fs::write(
            temp.path().join(FICHIER),
            r#"{ "delaiMinutes": 12, "resultats": "dix", "navigateur": true, "exceptions": ["nas.local:5000"] }"#,
        )
        .unwrap();
        let lu = lire(&dossier);
        assert_eq!((lu.delai_minutes, lu.resultats, lu.navigateur), (12, 8, true));
        assert_eq!(lu.exceptions, ["nas.local:5000"]);
    }
}
