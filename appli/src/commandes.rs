//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.
//!
//! Aucun titre de conversation ne va au journal : le diagnostic à coller dans un signalement de bug le reprend.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use aria_coeur::Dossier;
use aria_coeur::commun::Commun;
use aria_coeur::fenetre::{Etat, fichiers, taches};
use aria_coeur::journal;
use aria_coeur::moteurs as socle;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::conversations::{self, Changement, Conversation};
use crate::modeles::{self, Modele, Source};
use crate::moteurs::publication::{self, LLAMA, MOTEURS, Moteur, PRISM, Publication};
use crate::moteurs::{self, EtatMoteur};

/// Une seule lecture-écriture de l'index à la fois : deux gestes rapprochés ne s'écrasent pas.
static VERROU: Mutex<()> = Mutex::new(());

fn verrou() -> MutexGuard<'static, ()> {
    VERROU.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command(async)]
pub fn lister_conversations(etat: State<'_, Etat>) -> Result<Vec<Conversation>, String> {
    let _verrou = verrou();
    conversations::lister(&etat.dossier)
}

#[tauri::command(async)]
pub fn creer_conversation(etat: State<'_, Etat>) -> Result<Conversation, String> {
    let _verrou = verrou();
    // Une horloge réglée avant 1970 donne 0 : seul l'ordre de la liste en souffre.
    let maintenant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    conversations::creer(&etat.dossier, maintenant)
}

#[tauri::command(async)]
pub fn classer_conversation(
    etat: State<'_, Etat>,
    id: u64,
    changement: Changement,
) -> Result<Vec<Conversation>, String> {
    let _verrou = verrou();
    let archivage = match changement {
        Changement::Archiver { valeur: true } => Some("conversation archivée"),
        Changement::Archiver { valeur: false } => Some("conversation sortie des archives"),
        _ => None,
    };
    let liste = conversations::classer(&etat.dossier, id, changement)?;
    if let Some(bilan) = archivage {
        journal::consigner(&etat.dossier, "conversation", bilan);
    }
    Ok(liste)
}

/// Les publications trouvées par la dernière vérification. L'interface ne donne jamais d'adresse ni de version à
/// installer : seul ce qui est ici peut l'être.
static TROUVEES: Mutex<BTreeMap<&'static str, Publication>> = Mutex::new(BTreeMap::new());

fn trouvees() -> MutexGuard<'static, BTreeMap<&'static str, Publication>> {
    TROUVEES.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatMoteurs {
    maj_au_lancement: bool,
    moteurs: Vec<EtatMoteur>,
    /// Pourquoi une vérification n'a pas abouti.
    erreurs: Vec<String>,
}

fn etat_des_moteurs(dossier: &Dossier, erreurs: Vec<String>) -> Result<EtatMoteurs, String> {
    let commun = Commun::du_profil()?;
    let choix = moteurs::lire_choix(dossier)?;
    let publiees = trouvees();
    let etats = MOTEURS
        .iter()
        .map(|&m| {
            moteurs::etat(
                m,
                &socle::versions(&commun, m.id),
                &choix.ecartees(m),
                publiees.get(m.id),
            )
        })
        .collect();
    Ok(EtatMoteurs {
        maj_au_lancement: choix.maj_au_lancement,
        moteurs: etats,
        erreurs,
    })
}

fn moteur_nomme(id: &str) -> Result<Moteur, String> {
    MOTEURS
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| "moteur inconnu".to_owned())
}

/// Ce qui est sur le PC, sans rien demander au réseau.
#[tauri::command(async)]
pub fn etat_moteurs(etat: State<'_, Etat>) -> Result<EtatMoteurs, String> {
    etat_des_moteurs(&etat.dossier, Vec::new())
}

/// Demande à GitHub la dernière version stable des deux moteurs. Rien n'est téléchargé.
#[tauri::command(async)]
pub fn verifier_moteurs(etat: State<'_, Etat>) -> Result<EtatMoteurs, String> {
    let llama = publication::chercher_llama();
    let prism = match &llama {
        Ok(p) => publication::chercher_prism(p.version.0),
        Err(_) => Err("fork PrismML non vérifié, faute de réponse pour llama.cpp".to_owned()),
    };
    let mut erreurs = Vec::new();
    for (moteur, resultat) in [(LLAMA, llama), (PRISM, prism)] {
        match resultat {
            Ok(publiee) => {
                if publiee.fichiers.is_empty() {
                    let version = publication::afficher(moteur, publiee.version);
                    let bilan = format!("{} {version} : version majeure non validée, ignorée", moteur.nom);
                    journal::consigner(&etat.dossier, "moteur", &bilan);
                }
                trouvees().insert(moteur.id, publiee);
            }
            Err(e) => erreurs.push(e),
        }
    }
    etat_des_moteurs(&etat.dossier, erreurs)
}

/// Installe la version trouvée par la dernière vérification, avec progression et annulation.
#[tauri::command(async)]
pub fn installer_moteur(app: AppHandle, etat: State<'_, Etat>, moteur: String) -> Result<String, String> {
    let moteur = moteur_nomme(&moteur)?;
    let publiee = trouvees()
        .get(moteur.id)
        .cloned()
        .ok_or_else(|| "vérifie d'abord la dernière version".to_owned())?;
    let commun = Commun::du_profil()?;
    let telechargements = etat.dossier.cache().join("telechargements");
    let tache = taches::commencer(&app, &format!("Moteur {}", moteur.nom));
    // Un envoi par centième suffit à la barre de progression.
    let dernier = Mutex::new((u64::MAX, String::new()));
    let resultat = moteurs::installer(
        &commun,
        &telechargements,
        moteur,
        &publiee,
        |part, quoi| {
            let point = ((part * 100.0) as u64, quoi.to_owned());
            let mut dernier = dernier.lock().unwrap_or_else(PoisonError::into_inner);
            if *dernier != point {
                tache.avancer(Some(part), quoi);
                *dernier = point;
            }
        },
        || tache.annulee(),
    );
    let bilan = match &resultat {
        Ok(texte) | Err(texte) => texte.clone(),
    };
    journal::consigner(&etat.dossier, "moteur", &bilan);
    tache.finir(resultat.clone());
    resultat
}

/// « Revenir » écarte la version en service ; « Remettre » reprend les versions écartées.
#[tauri::command(async)]
pub fn basculer_moteur(etat: State<'_, Etat>, moteur: String, revenir: bool) -> Result<EtatMoteurs, String> {
    let moteur = moteur_nomme(&moteur)?;
    {
        let _verrou = verrou();
        let mut choix = moteurs::lire_choix(&etat.dossier)?;
        if revenir {
            let installees = socle::versions(&Commun::du_profil()?, moteur.id);
            let actuelle = moteurs::en_service(&installees, &choix.ecartees(moteur))
                .ok_or_else(|| "aucune version en service".to_owned())?;
            choix.ecarter(moteur, actuelle);
            if moteurs::en_service(&installees, &choix.ecartees(moteur)).is_none() {
                return Err("aucune version précédente à reprendre".to_owned());
            }
            let version = publication::afficher(moteur, actuelle);
            journal::consigner(
                &etat.dossier,
                "moteur",
                &format!("{} {version} écarté", moteur.nom),
            );
        } else {
            choix.reprendre(moteur);
            journal::consigner(
                &etat.dossier,
                "moteur",
                &format!("{} : dernière version remise", moteur.nom),
            );
        }
        moteurs::ecrire_choix(&etat.dossier, &choix)?;
    }
    etat_des_moteurs(&etat.dossier, Vec::new())
}

#[tauri::command(async)]
pub fn regler_maj_moteurs(etat: State<'_, Etat>, valeur: bool) -> Result<EtatMoteurs, String> {
    {
        let _verrou = verrou();
        let mut choix = moteurs::lire_choix(&etat.dossier)?;
        choix.maj_au_lancement = valeur;
        moteurs::ecrire_choix(&etat.dossier, &choix)?;
    }
    etat_des_moteurs(&etat.dossier, Vec::new())
}

#[derive(Debug, Serialize)]
pub struct Inventaire {
    modeles: Vec<Modele>,
    sources: Vec<Source>,
}

fn inventaire(dossier: &Dossier) -> Result<Inventaire, String> {
    let commun = Commun::du_profil()?;
    let profil = std::env::var_os("USERPROFILE")
        .ok_or_else(|| "le dossier de l'utilisateur est introuvable".to_owned())?;
    let ajoutes = modeles::dossiers_ajoutes(dossier)?;
    let sources = modeles::sources(dossier, &commun.modeles(), profil.as_ref(), &ajoutes);
    Ok(Inventaire {
        modeles: modeles::inventorier(&sources),
        sources,
    })
}

/// Les modèles présents sur le PC. Lecture seule.
#[tauri::command(async)]
pub fn lister_modeles(etat: State<'_, Etat>) -> Result<Inventaire, String> {
    inventaire(&etat.dossier)
}

/// Ajoute un dossier de modèles, que l'utilisateur doit avoir désigné dans la fenêtre de Windows.
#[tauri::command(async)]
pub fn ajouter_dossier_modeles(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: String,
) -> Result<Inventaire, String> {
    if !fichiers::accorde(&app, chemin.as_ref()) {
        return Err("choisis ce dossier dans la fenêtre de Windows".to_owned());
    }
    {
        let _verrou = verrou();
        modeles::ajouter_dossier(&etat.dossier, &chemin)?;
    }
    inventaire(&etat.dossier)
}

#[tauri::command(async)]
pub fn retirer_dossier_modeles(etat: State<'_, Etat>, chemin: String) -> Result<Inventaire, String> {
    {
        let _verrou = verrou();
        modeles::retirer_dossier(&etat.dossier, &chemin)?;
    }
    inventaire(&etat.dossier)
}
