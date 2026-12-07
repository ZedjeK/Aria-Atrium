//! Les réglages de chargement d'un modèle. Rien de coché ou de rempli veut dire « automatique » : le moteur décide,
//! comme avant. Seuls ces champs deviennent des arguments : aucun texte libre ne part au moteur.

use serde::{Deserialize, Serialize};

/// La précision du cache K/V : plus petit, plus de contexte tient sur la carte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cache {
    #[serde(rename = "f16")]
    F16,
    #[serde(rename = "q8_0")]
    Q8,
    #[serde(rename = "q4_0")]
    Q4,
}

impl Cache {
    fn nom(self) -> &'static str {
        match self {
            Self::F16 => "f16",
            Self::Q8 => "q8_0",
            Self::Q4 => "q4_0",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chargement {
    /// Couches placées sur la carte graphique.
    pub couches_gpu: Option<u32>,
    /// Couches dont les experts (modèles MoE) restent en mémoire vive.
    pub experts_en_memoire: Option<u32>,
    pub flash_attention: Option<bool>,
    pub cache: Option<Cache>,
    /// Fils du processeur.
    pub fils: Option<u32>,
    /// Tokens traités d'un coup à la lecture de la demande.
    pub lot: Option<u32>,
}

impl Chargement {
    pub fn automatique(&self) -> bool {
        *self == Self::default()
    }

    /// Ramène chaque nombre dans des bornes que le moteur accepte.
    pub fn borne(mut self) -> Self {
        self.couches_gpu = self.couches_gpu.map(|v| v.min(999));
        self.experts_en_memoire = self.experts_en_memoire.map(|v| v.min(999));
        self.fils = self.fils.map(|v| v.clamp(1, 256));
        self.lot = self.lot.map(|v| v.clamp(32, 8192));
        self
    }

    /// Les arguments de `llama-server`, seulement pour ce qui est réglé.
    pub fn arguments(&self) -> Vec<String> {
        let reglage = self.borne();
        let mut a = Vec::new();
        let mut ajouter = |nom: &str, valeur: String| a.extend([nom.to_owned(), valeur]);
        if let Some(v) = reglage.couches_gpu {
            ajouter("--n-gpu-layers", v.to_string());
        }
        if let Some(v) = reglage.experts_en_memoire {
            ajouter("--n-cpu-moe", v.to_string());
        }
        if let Some(v) = reglage.flash_attention {
            ajouter("--flash-attn", if v { "on" } else { "off" }.to_owned());
        }
        if let Some(v) = reglage.cache {
            ajouter("--cache-type-k", v.nom().to_owned());
            ajouter("--cache-type-v", v.nom().to_owned());
        }
        if let Some(v) = reglage.fils {
            ajouter("--threads", v.to_string());
        }
        if let Some(v) = reglage.lot {
            ajouter("--batch-size", v.to_string());
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sans_reglage_aucun_argument_n_est_ajoute() {
        assert!(Chargement::default().automatique());
        assert!(Chargement::default().arguments().is_empty());
    }

    #[test]
    fn chaque_reglage_devient_son_argument_dans_ses_bornes() {
        let r = Chargement {
            couches_gpu: Some(40),
            experts_en_memoire: Some(12),
            flash_attention: Some(false),
            cache: Some(Cache::Q8),
            fils: Some(0),
            lot: Some(1_000_000),
        };
        assert_eq!(
            r.arguments().join(" "),
            "--n-gpu-layers 40 --n-cpu-moe 12 --flash-attn off --cache-type-k q8_0 --cache-type-v q8_0 \
             --threads 1 --batch-size 8192"
        );
    }

    #[test]
    fn un_fichier_ancien_ou_partiel_se_lit() {
        let r: Chargement = serde_json::from_str(r#"{"cache":"q4_0"}"#).unwrap();
        assert_eq!(r.cache, Some(Cache::Q4));
        assert!(r.fils.is_none());
    }
}
