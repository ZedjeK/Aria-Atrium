//! Le serveur local d'Atrium : une passerelle sur la boucle locale qui laisse les autres programmes du PC (Claude Code,
//! les kits d'OpenAI et d'Anthropic, un éditeur, un script) parler au modèle chargé dans Atrium.
//!
//! Elle est coupée d'office. Cochée dans les Réglages, elle écoute sur `127.0.0.1` seulement, derrière un jeton que
//! l'utilisateur copie. Elle ne garde rien de ce qui passe : le journal ne dit que la route, le code et la durée.
//! Le serveur lui-même est dans [`serveur`] ; ceci garde les réglages, le jeton et les commandes de l'interface.

pub mod serveur;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use aria_coeur::Dossier;
use aria_coeur::fenetre::Etat;
use aria_coeur::journal;
use aria_coeur::secrets::Coffre;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::chargement;
use crate::commandes;
use crate::fichier_reglages;
use crate::protection::Protection;
use serveur::{Amont, PORT_D_OFFICE, Passerelle, Source};

const SECRET: &str = "passerelle";
/// Au-dessous : les ports réservés de Windows, qu'une appli sans droits ne peut pas ouvrir.
const PORT_MIN: u16 = 1024;

/// Les choix de l'utilisateur sur le serveur local, dans `passerelle.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reglages {
    /// Le serveur écoute : coupé d'office.
    pub actif: bool,
    /// Le port d'écoute, sur `127.0.0.1`.
    pub port: u16,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            actif: false,
            port: PORT_D_OFFICE,
        }
    }
}

impl Reglages {
    /// Un port permis : ni réservé, ni celui du moteur de discussion.
    fn borne(mut self) -> Self {
        if self.port < PORT_MIN || self.port == chargement::PORT {
            self.port = PORT_D_OFFICE;
        }
        self
    }
}

const FICHIER: &str = "passerelle.json";

pub fn lire_reglages(dossier: &Dossier) -> Reglages {
    fichier_reglages::lire::<Reglages>(dossier, FICHIER).borne()
}

fn ecrire_reglages(dossier: &Dossier, reglages: Reglages) -> Result<Reglages, String> {
    let reglages = reglages.borne();
    fichier_reglages::ecrire(dossier, FICHIER, &reglages)?;
    Ok(reglages)
}

/// Le jeton du coffre, ou un jeton neuf qu'on y range : `atrium-` et 64 caractères hexadécimaux tirés au hasard.
fn jeton_ou_creer(dossier: &Dossier) -> Result<String, String> {
    let coffre = Coffre::du_dossier(dossier, &Protection);
    if let Ok(Some(jeton)) = coffre.lire(SECRET)
        && jeton.starts_with("atrium-")
    {
        return Ok(jeton);
    }
    nouveau_jeton(dossier)
}

fn nouveau_jeton(dossier: &Dossier) -> Result<String, String> {
    let jeton = format!("atrium-{}", chargement::nouvelle_cle()?);
    Coffre::du_dossier(dossier, &Protection)
        .enregistrer(SECRET, &jeton)
        .map_err(|e| e.to_string())?;
    Ok(jeton)
}

/// Ce que la passerelle demande à l'appli : le jeton, le moteur chargé, et si Atrium répond à l'utilisateur.
struct SourceAppli {
    dossier: Dossier,
    jeton: Mutex<Option<String>>,
}

impl Source for SourceAppli {
    fn jeton(&self) -> Option<String> {
        self.jeton.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn moteur(&self) -> Option<Amont> {
        commandes::moteur_pret()
    }

    fn atrium_repond(&self) -> bool {
        commandes::atrium_repond()
    }

    fn consigner(&self, ligne: &str) {
        journal::consigner(&self.dossier, "serveur", ligne);
    }
}

#[derive(Default)]
struct EtatInterne {
    passerelle: Option<Passerelle>,
    source: Option<Arc<SourceAppli>>,
    /// Pourquoi elle n'écoute pas alors qu'elle devrait : port pris, jeton illisible.
    erreur: Option<String>,
}

static PASSERELLE: Mutex<Option<EtatInterne>> = Mutex::new(None);

fn interne() -> MutexGuard<'static, Option<EtatInterne>> {
    PASSERELLE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ferme la passerelle, puis l'ouvre si les réglages le veulent.
fn appliquer(dossier: &Dossier, reglages: &Reglages) {
    let mut garde = interne();
    let etat = garde.get_or_insert_with(EtatInterne::default);
    etat.passerelle = None; // la lâcher la ferme
    etat.source = None;
    etat.erreur = None;
    if !reglages.actif {
        return;
    }
    let resultat = (|| -> Result<(Passerelle, Arc<SourceAppli>), String> {
        let jeton = jeton_ou_creer(dossier)?;
        let source = Arc::new(SourceAppli {
            dossier: Dossier::du_profil().map_err(|e| e.to_string())?,
            jeton: Mutex::new(Some(jeton)),
        });
        let passerelle = Passerelle::demarrer(reglages.port, source.clone())?;
        Ok((passerelle, source))
    })();
    match resultat {
        Ok((passerelle, source)) => {
            journal::consigner(
                dossier,
                "serveur",
                &format!("serveur local ouvert sur 127.0.0.1:{}", reglages.port),
            );
            etat.passerelle = Some(passerelle);
            etat.source = Some(source);
        }
        Err(e) => {
            journal::consigner(dossier, "serveur", &format!("serveur local : {e}"));
            etat.erreur = Some(e);
        }
    }
}

/// Au lancement de l'appli : ouvre la passerelle si elle était cochée.
pub fn demarrer_au_lancement() {
    let Ok(dossier) = Dossier::du_profil() else {
        return;
    };
    let reglages = lire_reglages(&dossier);
    if reglages.actif {
        appliquer(&dossier, &reglages);
    }
}

/// Ce que la page « Serveur local » montre.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatPasserelle {
    /// La case est cochée.
    pub actif: bool,
    pub port: u16,
    /// Le port écoute vraiment.
    pub ecoute: bool,
    /// L'adresse à donner aux programmes.
    pub adresse: String,
    /// Pourquoi elle n'écoute pas alors que la case est cochée.
    pub erreur: Option<String>,
    /// Un modèle est chargé et prêt : sans lui, la passerelle répond 503.
    pub modele_charge: bool,
}

fn etat_de(dossier: &Dossier) -> EtatPasserelle {
    let reglages = lire_reglages(dossier);
    let garde = interne();
    let (ecoute, erreur) = garde
        .as_ref()
        .map_or((false, None), |e| (e.passerelle.is_some(), e.erreur.clone()));
    EtatPasserelle {
        actif: reglages.actif,
        port: reglages.port,
        ecoute,
        adresse: format!("http://127.0.0.1:{}", reglages.port),
        erreur,
        modele_charge: commandes::moteur_pret().is_some(),
    }
}

#[tauri::command(async)]
pub fn etat_passerelle(etat: State<'_, Etat>) -> EtatPasserelle {
    etat_de(&etat.dossier)
}

/// Coche ou décoche le serveur local, et change son port. Le changement s'applique tout de suite.
#[tauri::command(async)]
pub fn regler_passerelle(etat: State<'_, Etat>, active: bool, port: u16) -> Result<EtatPasserelle, String> {
    let reglages = ecrire_reglages(&etat.dossier, Reglages { actif: active, port })?;
    appliquer(&etat.dossier, &reglages);
    Ok(etat_de(&etat.dossier))
}

/// Le jeton, pour que l'utilisateur le copie. Il n'est montré que sur demande.
#[tauri::command(async)]
pub fn lire_jeton_passerelle(etat: State<'_, Etat>) -> Result<String, String> {
    jeton_ou_creer(&etat.dossier)
}

/// Remplace le jeton : les programmes qui avaient l'ancien sont refusés tout de suite.
#[tauri::command(async)]
pub fn renouveler_jeton_passerelle(etat: State<'_, Etat>) -> Result<String, String> {
    let jeton = nouveau_jeton(&etat.dossier)?;
    if let Some(source) = interne().as_ref().and_then(|e| e.source.clone()) {
        *source.jeton.lock().unwrap_or_else(PoisonError::into_inner) = Some(jeton.clone());
    }
    journal::consigner(&etat.dossier, "serveur", "jeton du serveur local renouvelé");
    Ok(jeton)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_serveur_est_coupe_d_office_sur_le_port_8720() {
        let r = Reglages::default();
        assert!(!r.actif);
        assert_eq!(r.port, 8720);
    }

    #[test]
    fn un_port_reserve_ou_celui_du_moteur_est_ramene_au_port_d_office() {
        for port in [0, 80, 1023, chargement::PORT] {
            let r = Reglages { actif: true, port }.borne();
            assert_eq!(r.port, PORT_D_OFFICE, "{port}");
            assert!(r.actif);
        }
        assert_eq!(
            Reglages {
                actif: false,
                port: 8800
            }
            .borne()
            .port,
            8800
        );
        assert_eq!(
            Reglages {
                actif: false,
                port: 65535
            }
            .borne()
            .port,
            65535
        );
    }

    #[test]
    fn un_passerelle_json_abime_ou_partiel_se_lit_avec_les_valeurs_d_office() {
        let partiel: Reglages = serde_json::from_str("{\"actif\":true}").unwrap();
        assert!(partiel.actif);
        assert_eq!(partiel.port, PORT_D_OFFICE);
        assert!(serde_json::from_str::<Reglages>("pas du json").is_err());
    }

    #[test]
    fn un_port_illisible_reprend_celui_d_office_sans_couper_le_serveur() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        for port in ["99999", "\"8800\"", "null"] {
            std::fs::write(
                dossier.racine().join(FICHIER),
                format!("{{\"actif\":true,\"port\":{port}}}"),
            )
            .unwrap();
            let lu = lire_reglages(&dossier);
            assert!(lu.actif, "{port}");
            assert_eq!(lu.port, PORT_D_OFFICE, "{port}");
        }
    }
}
