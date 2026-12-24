//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.
//!
//! Aucun titre de conversation ne va au journal : le diagnostic à coller dans un signalement de bug le reprend.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aria_coeur::Dossier;
use aria_coeur::commun::Commun;
use aria_coeur::fenetre::{Etat, fichiers, taches};
use aria_coeur::journal;
use aria_coeur::moteurs as socle;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::agent::chemins::Travail;
use crate::agent::modifications::{self, Modification};
use crate::agent::non_relus;
use crate::agent::outils::{DemandeFond, DemandeNav, DemandeSouvenir, DemandeWeb, NouvelleCompetence};
use crate::agent::{self, Monde, OutilExterne, Verification, differences, powershell};
use crate::agents_perso::{self, Agent};
use crate::arriere_plan;
use crate::artefacts::{self, Artefact};
use crate::chargement;
use crate::competences::{self, Competence};
use crate::conversations::{self, Changement, ChangementSection, Conversation};
use crate::decouvrir::{self, Acces, Depot, Fiche};
use crate::discussion::{self, Morceau};
use crate::exporter;
use crate::fichier_reglages;
use crate::github::{self, Depot as DepotGit, Garde};
use crate::huggingface::{self, Compte};
use crate::linux;
use crate::linux::web::{self, Recherche};
use crate::mcp;
use crate::messages::{self, Message, Role};
use crate::modeles::fiche::{self, Reglage, Valeurs};
use crate::modeles::suppression;
use crate::modeles::{self, Modele, Source, deplacement};
use crate::moteurs::publication::{self, LLAMA, MOTEURS, Moteur, PRISM, Publication};
use crate::moteurs::{self, EtatMoteur};
use crate::navigateur;
use crate::pieces;
use crate::presets::{self, Preset};
use crate::reglages_agent::{self, ReglagesAgent};
use crate::reponses::{PLACES_D_OFFICE, Registre, prendre_un_tour};
use crate::souvenirs;
use crate::terminal;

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
    conversations::creer(&etat.dossier, maintenant())
}

/// Millisecondes depuis 1970. Une horloge réglée avant donne 0 : seul l'ordre d'affichage en souffre.
fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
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
    moteurs::noter_echecs(&etat.dossier, &erreurs);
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
    let reglages = modeles::reglages(dossier)?;
    let sources = modeles::sources(&commun.modeles(), profil.as_ref(), reglages.dossiers());
    let mut trouves = modeles::inventorier(&sources);
    for modele in &mut trouves {
        modele.contexte_choisi = reglages.contexte(&modele.chemin);
        modele.defaut = reglages.defaut() == Some(modele.chemin.as_str());
    }
    Ok(Inventaire {
        modeles: trouves,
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

/// Un fichier que la suppression d'un modèle emporterait.
#[derive(Debug, Serialize)]
pub struct FichierModele {
    nom: String,
    taille: u64,
}

/// Un modèle de l'inventaire, qui n'est pas en service, et les fichiers qui partiraient avec lui.
fn a_supprimer(dossier: &Dossier, chemin: &str) -> Result<(Inventaire, Vec<PathBuf>), String> {
    let inventaire = inventaire(dossier)?;
    // Seul un fichier trouvé par l'inventaire se supprime : l'interface ne désigne pas un chemin libre.
    if !inventaire.modeles.iter().any(|m| m.chemin == chemin) {
        return Err("ce modèle n'est plus là : actualise la liste".to_owned());
    }
    if etat_modele().is_some_and(|m| m.chemin == chemin) {
        return Err("décharge d'abord ce modèle".to_owned());
    }
    let fichiers = suppression::fichiers(chemin.as_ref())?;
    Ok((inventaire, fichiers))
}

#[tauri::command(async)]
pub fn apercu_suppression_modele(
    etat: State<'_, Etat>,
    chemin: String,
) -> Result<Vec<FichierModele>, String> {
    let (_, fichiers) = a_supprimer(&etat.dossier, &chemin)?;
    Ok(fichiers
        .iter()
        .map(|f| FichierModele {
            nom: f
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            taille: f.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .collect())
}

/// Ce que rend une suppression : la liste à jour, et ce qui est resté, s'il y a lieu.
#[derive(Debug, Serialize)]
pub struct ModeleSupprime {
    inventaire: Inventaire,
    /// Ce qui n'est pas à la Corbeille et pourquoi ; `None` si tout y est.
    reste: Option<String>,
}

/// Met les fichiers d'un modèle à la Corbeille. Ses réglages sont gardés, pour le cas où il revient.
#[tauri::command(async)]
pub fn supprimer_modele(etat: State<'_, Etat>, chemin: String) -> Result<ModeleSupprime, String> {
    let (avant, fichiers) = a_supprimer(&etat.dossier, &chemin)?;
    let envoi = suppression::a_la_corbeille(&etat.dossier, chemin.as_ref(), fichiers)?;
    let ici = Path::new(&chemin).parent();
    let racine = avant
        .sources
        .iter()
        .map(|s| Path::new(&s.chemin))
        .filter(|racine| ici.is_some_and(|d| d.starts_with(racine)))
        .max_by_key(|racine| racine.as_os_str().len());
    if let (Some(ici), Some(racine)) = (ici, racine) {
        suppression::retirer_dossiers_vides(ici, racine);
    }
    let bilan = if envoi.reste.is_some() {
        format!(
            "un modèle mis en partie à la Corbeille ({} fichier(s))",
            envoi.partis
        )
    } else {
        format!("un modèle mis à la Corbeille ({} fichier(s))", envoi.partis)
    };
    journal::consigner(&etat.dossier, "modele", &bilan);
    Ok(ModeleSupprime {
        inventaire: inventaire(&etat.dossier)?,
        reste: envoi.reste,
    })
}

/// Le modèle chargé ou en train de l'être.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleCharge {
    chemin: String,
    nom: String,
    moteur: String,
    contexte: u32,
    pret: bool,
    /// Le modèle comprend les images.
    vision: bool,
}

struct Actif {
    /// Change à chaque chargement : une attente reconnaît ainsi qu'on l'a remplacée.
    numero: u64,
    enfant: Child,
    modele: ModeleCharge,
    /// La clé du serveur, qui ne sort jamais du Rust.
    cle: String,
}

/// Le moteur qui tourne. Le verrou n'est jamais gardé pendant l'attente : « Décharger » reste possible.
static ACTIF: Mutex<(u64, Option<Actif>)> = Mutex::new((0, None));

fn actif() -> MutexGuard<'static, (u64, Option<Actif>)> {
    ACTIF.lock().unwrap_or_else(PoisonError::into_inner)
}

fn vider(place: &mut Option<Actif>) {
    if let Some(mut ancien) = place.take() {
        chargement::arreter(&mut ancien.enfant);
    }
}

/// Le moteur chargé et prêt, pour la passerelle du serveur local : son port et sa clé. Rien si aucun modèle n'est chargé,
/// s'il charge encore, ou si le moteur s'est arrêté.
pub fn moteur_pret() -> Option<crate::passerelle::serveur::Amont> {
    let mut garde = actif();
    let a = garde.1.as_mut()?;
    if !a.modele.pret || !matches!(a.enfant.try_wait(), Ok(None)) {
        return None;
    }
    Some(crate::passerelle::serveur::Amont {
        port: chargement::PORT,
        cle: a.cle.clone(),
    })
}

/// Atrium répond en ce moment à l'utilisateur (une conversation au moins).
pub fn atrium_repond() -> bool {
    REPONSES.une_en_cours()
}

/// Ce qui tourne ; un moteur arrêté de lui-même est oublié.
#[tauri::command(async)]
pub fn etat_modele() -> Option<ModeleCharge> {
    let mut garde = actif();
    if let Some(a) = garde.1.as_mut()
        && !matches!(a.enfant.try_wait(), Ok(None))
    {
        garde.1 = None;
    }
    garde.1.as_ref().map(|a| a.modele.clone())
}

#[tauri::command(async)]
pub fn decharger_modele(etat: State<'_, Etat>) -> Result<(), String> {
    pas_pendant_une_reponse()?;
    let mut garde = actif();
    if garde.1.is_some() {
        vider(&mut garde.1);
        journal::consigner(&etat.dossier, "modele", "modèle déchargé");
    }
    Ok(())
}

/// Ce qui arrêterait le moteur ou effacerait ce qu'il utilise attend la fin de toutes les réponses.
fn pas_pendant_une_reponse() -> Result<(), String> {
    if REPONSES.une_en_cours() {
        return Err("attends la fin de la réponse en cours".to_owned());
    }
    Ok(())
}

/// Ce qui ne touche qu'une conversation attend seulement la fin de sa réponse à elle.
fn pas_pendant_la_reponse_de(conversation: u64) -> Result<(), String> {
    if REPONSES.repond(conversation) {
        return Err("attends la fin de la réponse de cette conversation".to_owned());
    }
    Ok(())
}

/// La version en service du moteur qu'il faut à un modèle, et son dossier.
fn moteur_de(dossier: &Dossier, fork: bool) -> Result<((u32, u32, u32), PathBuf), String> {
    let moteur = if fork { PRISM } else { LLAMA };
    let installees = socle::versions(&Commun::du_profil()?, moteur.id);
    let choix = moteurs::lire_choix(dossier)?;
    let version = moteurs::en_service(&installees, &choix.ecartees(moteur))
        .ok_or_else(|| format!("installe d'abord le moteur {} (onglet « Moteurs »)", moteur.nom))?;
    let (_, chemin) = socle::choisir(
        &Commun::du_profil()?,
        moteur.id,
        aria_coeur::moteurs::Plage {
            minimum: version,
            maximum: (version.0, version.1, version.2 + 1),
        },
    )
    .ok_or_else(|| "le moteur installé est introuvable".to_owned())?;
    Ok((version, chemin))
}

/// Charge un modèle de l'inventaire avec le moteur qu'il lui faut, et attend qu'il réponde.
#[tauri::command(async)]
pub fn charger_modele(app: AppHandle, etat: State<'_, Etat>, chemin: String) -> Result<ModeleCharge, String> {
    pas_pendant_une_reponse()?;
    // Seul un fichier trouvé par l'inventaire se lance : l'interface ne choisit pas un chemin libre.
    let modele = inventaire(&etat.dossier)?
        .modeles
        .into_iter()
        .find(|m| m.chemin == chemin)
        .ok_or_else(|| "ce modèle n'est plus là : actualise la liste".to_owned())?;
    if let Some(probleme) = &modele.probleme {
        return Err(probleme.clone());
    }
    let moteur = if modele.fork { PRISM } else { LLAMA };
    let (version, dossier_moteur) = moteur_de(&etat.dossier, modele.fork)?;
    // Le contexte retenu pour ce modèle, sinon celui d'office.
    let contexte = modele
        .contexte_choisi
        .unwrap_or_else(|| modeles::contexte_d_office(modele.contexte))
        .clamp(512, 1_048_576);
    let fiche = modeles::reglages(&etat.dossier)?.fiche(&modele.chemin);
    let (reglages, ignores) = fiche::arguments(&fiche, &chargement::options(&dossier_moteur));
    if !ignores.is_empty() {
        let bilan = format!(
            "réglages inconnus de ce moteur, non appliqués : {}",
            ignores.len()
        );
        journal::consigner(&etat.dossier, "modele", &bilan);
    }
    let devine_d_office = !fiche.contains_key("--spec-type") && reglages.iter().any(|a| a == "--spec-type");
    let mut demande = chargement::Demande {
        reglages,
        moteur: dossier_moteur,
        vision: chargement::vision_de(modele.chemin.as_ref()),
        modele: modele.chemin.clone().into(),
        contexte,
        journal: etat.dossier.cache().join("moteur.log"),
    };
    let en_cours = ModeleCharge {
        chemin: modele.chemin,
        nom: modele.nom,
        moteur: format!("{} {}", moteur.nom, publication::afficher(moteur, version)),
        contexte,
        pret: false,
        vision: demande.vision.is_some(),
    };
    let tache = taches::commencer(&app, "Chargement du modèle");
    tache.avancer(None, &en_cours.nom);
    let mut resultat = lancer_et_attendre(&demande, &en_cours, || tache.annulee());
    // La devinette n'est qu'un bonus : un modèle qui ne se charge pas avec elle se charge sans.
    let a_reprendre = matches!(&resultat, Err(e) if e != CHARGEMENT_INTERROMPU) && !tache.annulee();
    if devine_d_office && a_reprendre {
        journal::consigner(
            &etat.dossier,
            "modele",
            "chargement raté avec la devinette d'office : nouvel essai sans elle",
        );
        demande.reglages = fiche::sans_devinette(&demande.reglages);
        resultat = lancer_et_attendre(&demande, &en_cours, || tache.annulee());
    }
    let bilan = match &resultat {
        Ok(charge) => format!("modèle chargé avec {}", charge.moteur),
        Err(e) => format!("chargement raté : {e}"),
    };
    let pour_le_journal = match &resultat {
        Ok(_) => bilan.clone(),
        Err(e) => chargement::echec_pour_le_journal(e),
    };
    journal::consigner(&etat.dossier, "modele", &pour_le_journal);
    tache.finir(resultat.as_ref().map(|_| bilan.clone()).map_err(Clone::clone));
    resultat
}

const CHARGEMENT_INTERROMPU: &str = "chargement interrompu";

/// Lance le moteur, avec une clé neuve, et attend qu'il réponde.
fn lancer_et_attendre(
    demande: &chargement::Demande,
    en_cours: &ModeleCharge,
    annulee: impl Fn() -> bool,
) -> Result<ModeleCharge, String> {
    let cle = chargement::nouvelle_cle()?;
    let numero = {
        let mut garde = actif();
        vider(&mut garde.1);
        let enfant = chargement::lancer(demande, &cle)?;
        garde.0 += 1;
        let numero = garde.0;
        garde.1 = Some(Actif {
            numero,
            enfant,
            modele: en_cours.clone(),
            cle,
        });
        numero
    };
    attendre(numero, demande, annulee)
}

/// Attend que le moteur réponde, sans limite de temps : un gros modèle sur un disque lent prend des minutes.
/// L'utilisateur peut annuler à tout moment.
fn attendre(
    numero: u64,
    demande: &chargement::Demande,
    annulee: impl Fn() -> bool,
) -> Result<ModeleCharge, String> {
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let repond = chargement::pret();
        let mut garde = actif();
        let Some(a) = garde.1.as_mut().filter(|a| a.numero == numero) else {
            return Err(CHARGEMENT_INTERROMPU.to_owned());
        };
        if annulee() {
            vider(&mut garde.1);
            return Err("chargement annulé".to_owned());
        }
        let fin = a.enfant.try_wait();
        if !matches!(fin, Ok(None)) {
            garde.1 = None;
            let code = fin.ok().flatten().and_then(|statut| statut.code());
            return Err(chargement::raison_d_arret(code, &demande.journal));
        }
        if repond {
            a.modele.pret = true;
            return Ok(a.modele.clone());
        }
    }
}

/// Une seule réponse à la fois ; « Arrêter » lève le second drapeau.
/// Les réponses en cours, une par conversation au plus.
static REPONSES: Registre = Registre::new();

#[tauri::command(async)]
pub fn lire_messages(etat: State<'_, Etat>, id: u64) -> Result<Vec<Message>, String> {
    let _verrou = verrou();
    messages::lire(&etat.dossier, id)
}

/// Une image de la conversation (pièce jointe ou capture du modèle), en adresse `data:`.
#[tauri::command(async)]
pub fn lire_image(etat: State<'_, Etat>, id: u64, fichier: String) -> Result<String, String> {
    pieces::adresse_image(&etat.dossier, id, &fichier)
}

/// Ce qu'un retour en arrière a fait : le fil qui reste, les écritures défaites et les fichiers laissés tels quels.
#[derive(Serialize)]
pub struct Rembobinage {
    messages: Vec<Message>,
    defaites: usize,
    gardes: Vec<String>,
}

/// Retire une demande et tout ce qui la suit. Une copie du fil est gardée d'abord. Les fichiers écrits restent, sauf si
/// `defaire` : chaque écriture faite depuis cette demande est alors défaite, sans écraser ce qui a changé depuis.
#[tauri::command(async)]
pub fn rembobiner(
    etat: State<'_, Etat>,
    id: u64,
    index: usize,
    defaire: bool,
) -> Result<Rembobinage, String> {
    pas_pendant_la_reponse_de(id)?;
    let _verrou = verrou();
    let complet = messages::lire(&etat.dossier, id)?;
    let fil = messages::avant(complet.clone(), index)?;
    // Les écritures d'abord : si leur registre est illisible, rien ne change, ni les fichiers ni la conversation.
    let (defaites, gardes) = if defaire {
        let retires = complet.get(index..).unwrap_or_default();
        modifications::defaire(&etat.dossier, id, &modifications::numeros(retires))?
    } else {
        (0, Vec::new())
    };
    messages::reecrire(&etat.dossier, id, fil.clone())?;
    let bilan = if defaire {
        format!(
            "conversation rembobinée, une copie est gardée ; écritures défaites : {defaites}, fichiers laissés tels quels : {}",
            gardes.len()
        )
    } else {
        "conversation rembobinée, une copie est gardée".to_owned()
    };
    journal::consigner(&etat.dossier, "conversation", &bilan);
    Ok(Rembobinage {
        messages: fil,
        defaites,
        gardes,
    })
}

/// Résume la conversation maintenant, sans attendre les trois quarts du contexte. Le fil entier reste affiché et sur le
/// disque ; le résumé s'y ajoute, et le modèle ne recevra plus que lui et la suite.
#[tauri::command(async)]
pub fn resumer_maintenant(etat: State<'_, Etat>, id: u64) -> Result<Vec<Message>, String> {
    let en_service = etat_modele()
        .filter(|m| m.pret)
        .ok_or_else(|| "aucun modèle n'est chargé : charge-le d'abord".to_owned())?;
    let cle = actif()
        .1
        .as_ref()
        .map(|a| a.cle.clone())
        .ok_or_else(|| "aucun modèle n'est chargé : charge-le d'abord".to_owned())?;
    let preset = fiche::reponses(
        presets::base(&etat.dossier)?,
        &modeles::reglages(&etat.dossier)?.fiche(&en_service.chemin),
    );
    let reponse = REPONSES.commencer(id)?;
    if !REPONSES.attendre_une_place(&reponse, places(&etat.dossier, &en_service.chemin)?, || {}) {
        return Err("résumé arrêté avant de commencer".to_owned());
    }
    resumer_le_fil(
        &etat.dossier,
        id,
        &preset,
        &cle,
        en_service.vision,
        &reponse.arret,
    )
}

/// Le nombre de réponses que le moteur mène à la fois : celui de la fiche du modèle, sinon celui d'office.
fn places(dossier: &Dossier, modele: &str) -> Result<usize, String> {
    Ok(modeles::reglages(dossier)?
        .fiche(modele)
        .get("--parallel")
        .and_then(|v| v.parse().ok())
        .unwrap_or(PLACES_D_OFFICE))
}

/// Rien à résumer tant que la conversation n'a pas de demande, ni juste après un résumé.
fn fil_a_resumer(fil: &[Message]) -> Result<(), String> {
    if !fil.iter().any(|m| m.role == Role::User) {
        return Err("il n'y a encore rien à résumer".to_owned());
    }
    if fil.last().is_some_and(|m| m.role == Role::Resume) {
        return Err("la conversation vient d'être résumée".to_owned());
    }
    Ok(())
}

fn resumer_le_fil(
    dossier: &Dossier,
    id: u64,
    preset: &Preset,
    cle: &str,
    voit: bool,
    arret: &AtomicBool,
) -> Result<Vec<Message>, String> {
    let mut fil = {
        let _verrou = verrou();
        messages::lire(dossier, id)?
    };
    fil_a_resumer(&fil)?;
    pieces::charger(dossier, id, &mut fil, voit);
    let corps = agent::demande_de_resume(&fil, &competences::lister(dossier), preset);
    let mut texte = String::new();
    discussion::repondre(cle, &corps, |morceau| {
        if let Some(Morceau::Texte { texte: bout }) = morceau {
            texte.push_str(&bout);
        }
        !arret.load(Ordering::SeqCst)
    })
    .map_err(|e| {
        journal::consigner(
            dossier,
            "agent",
            "résumé demandé : raté, la conversation reste entière",
        );
        format!("le résumé a échoué, la conversation reste entière : {e}")
    })?;
    if texte.trim().is_empty() {
        journal::consigner(dossier, "agent", "résumé demandé : le modèle n'a rien rendu");
        return Err("le modèle n'a rien répondu : la conversation reste entière".to_owned());
    }
    let _verrou = verrou();
    let fil = messages::ajouter(dossier, id, agent::message_de_resume(&texte, maintenant()))?;
    journal::consigner(dossier, "agent", "conversation résumée à la demande");
    Ok(fil)
}

/// Écrit la conversation en Markdown dans le fichier que l'utilisateur a choisi dans la fenêtre « Enregistrer sous ».
/// Un fichier qui existe déjà est copié d'abord dans `sauvegardes\`.
#[tauri::command(async)]
pub fn exporter_conversation(
    app: AppHandle,
    etat: State<'_, Etat>,
    id: u64,
    chemin: String,
) -> Result<(), String> {
    if !fichiers::accorde(&app, chemin.as_ref()) {
        return Err("choisis le fichier dans la fenêtre « Enregistrer sous »".to_owned());
    }
    let (titre, fil) = {
        let _verrou = verrou();
        let titre = conversations::lister(&etat.dossier)?
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| c.titre)
            .unwrap_or_default();
        (titre, messages::lire(&etat.dossier, id)?)
    };
    let markdown = exporter::en_markdown(&titre, &fil).ok_or_else(|| {
        "cette conversation n'a encore aucune demande : il n'y a rien à exporter".to_owned()
    })?;
    exporter::ecrire(&etat.dossier, chemin.as_ref(), &markdown)?;
    journal::consigner(&etat.dossier, "conversation", "conversation exportée en Markdown");
    Ok(())
}

/// Les agents écrits par l'utilisateur, avec ce qui ne va pas pour ceux qui sont mal formés.
#[tauri::command(async)]
pub fn lister_agents(etat: State<'_, Etat>) -> Vec<Agent> {
    agents_perso::lister(&etat.dossier)
}

#[tauri::command(async)]
pub fn enregistrer_agent(etat: State<'_, Etat>, agent: Agent, neuf: bool) -> Result<Vec<Agent>, String> {
    let _verrou = verrou();
    agents_perso::enregistrer(&etat.dossier, &agent, neuf)?;
    // Ni son nom ni sa méthode : le Journal se recopie dans les signalements.
    let bilan = if neuf {
        "un agent créé"
    } else {
        "un agent modifié"
    };
    journal::consigner(&etat.dossier, "agent", bilan);
    Ok(agents_perso::lister(&etat.dossier))
}

#[tauri::command(async)]
pub fn supprimer_agent(etat: State<'_, Etat>, nom: String) -> Result<Vec<Agent>, String> {
    let _verrou = verrou();
    agents_perso::supprimer(&etat.dossier, &nom)?;
    journal::consigner(&etat.dossier, "agent", "un agent retiré, une copie est gardée");
    Ok(agents_perso::lister(&etat.dossier))
}

#[tauri::command(async)]
pub fn lire_souvenirs(etat: State<'_, Etat>) -> Result<souvenirs::Etat, String> {
    let _verrou = verrou();
    souvenirs::etat(&etat.dossier)
}

/// L'interrupteur : éteint, ni les souvenirs ni la fiche ne sont donnés au modèle.
#[tauri::command(async)]
pub fn regler_souvenirs(etat: State<'_, Etat>, actifs: bool) -> Result<souvenirs::Etat, String> {
    let _verrou = verrou();
    souvenirs::regler(&etat.dossier, actifs)?;
    souvenirs::etat(&etat.dossier)
}

#[tauri::command(async)]
pub fn enregistrer_toi(etat: State<'_, Etat>, fiche: souvenirs::Toi) -> Result<souvenirs::Toi, String> {
    let _verrou = verrou();
    souvenirs::enregistrer_toi(&etat.dossier, fiche)
}

/// Ajoute ou corrige un souvenir à la main.
#[tauri::command(async)]
pub fn enregistrer_souvenir(
    etat: State<'_, Etat>,
    numero: Option<u64>,
    sujet: String,
    texte: String,
    categorie: souvenirs::Categorie,
) -> Result<souvenirs::Etat, String> {
    let _verrou = verrou();
    let nouveau = souvenirs::Nouveau {
        sujet,
        texte,
        categorie,
        remplace: None,
    };
    souvenirs::modifier(&etat.dossier, numero, &nouveau, maintenant())?;
    souvenirs::etat(&etat.dossier)
}

#[tauri::command(async)]
pub fn supprimer_souvenir(etat: State<'_, Etat>, numero: u64) -> Result<souvenirs::Etat, String> {
    let _verrou = verrou();
    souvenirs::oublier(&etat.dossier, numero)?;
    journal::consigner(&etat.dossier, "souvenirs", "un souvenir supprimé");
    souvenirs::etat(&etat.dossier)
}

/// Défait ce qu'un « retenir » ou un « oublier » du fil a changé. Rend le fil à jour.
#[tauri::command(async)]
pub fn annuler_souvenir(etat: State<'_, Etat>, id: u64, appel: String) -> Result<Vec<Message>, String> {
    // Une réponse en cours réécrit le fil : la place de la conversation est prise le temps du geste.
    let _libre = REPONSES.commencer(id)?;
    let _verrou = verrou();
    let mut fil = messages::lire(&etat.dossier, id)?;
    let trace = fil
        .iter_mut()
        .rev()
        .flat_map(|m| m.appels.iter_mut())
        .filter(|a| a.id == appel)
        .find_map(|a| a.souvenir.as_mut().filter(|t| !t.annule))
        .ok_or_else(|| "il n'y a plus rien à annuler ici".to_owned())?;
    souvenirs::annuler(&etat.dossier, trace)?;
    trace.annule = true;
    messages::remplacer(&etat.dossier, id, fil.clone())?;
    journal::consigner(&etat.dossier, "souvenirs", "un changement de souvenir annulé");
    Ok(fil)
}

#[tauri::command]
pub fn arreter_reponse(id: u64) {
    REPONSES.arreter(id);
}

/// Ce qu'on demande au modèle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Envoi {
    /// Une nouvelle demande.
    Nouveau,
    /// La dernière demande, corrigée : elle et sa réponse sont remplacées.
    Corriger,
    /// Une autre réponse à la dernière demande : l'ancienne ne part qu'une fois la nouvelle arrivée.
    Regenerer,
}

/// Ce que la saisie envoie.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envoyee {
    id: u64,
    texte: String,
    envoi: Envoi,
    /// Les fichiers désignés par « Joindre » ou déposés sur la fenêtre.
    joints: Vec<PathBuf>,
    /// La demande à corriger ou à reprendre, par son rang dans le fil ; la dernière si rien n'est dit.
    #[serde(default)]
    index: Option<usize>,
}

/// Envoie le fil au modèle chargé, transmet la réponse au fil de l'eau et l'enregistre, même interrompue. Rend le fil
/// complet.
#[tauri::command(async)]
pub fn envoyer_message(
    app: AppHandle,
    etat: State<'_, Etat>,
    demande: Envoyee,
    canal: Channel<Morceau>,
) -> Result<Vec<Message>, String> {
    let Envoyee {
        id,
        texte,
        envoi,
        joints,
        index,
    } = demande;
    if joints.iter().any(|c| !fichiers::accorde(&app, c)) {
        return Err("joins tes fichiers par le bouton « Joindre » ou en les déposant".to_owned());
    }
    if envoi != Envoi::Regenerer && texte.trim().is_empty() && joints.is_empty() {
        return Err("écris ta demande d'abord".to_owned());
    }
    // Un moteur arrêté a rendu son port : un autre programme pourrait l'avoir pris, et recevrait la demande et la clé.
    let en_service = etat_modele().filter(|m| m.pret);
    let charge = en_service.is_some();
    let cle = actif()
        .1
        .as_ref()
        .filter(|_| charge)
        .map(|a| a.cle.clone())
        .ok_or_else(|| {
            "aucun modèle n'est chargé : charge-le (ou recharge-le s'il s'est arrêté)".to_owned()
        })?;
    // La façon de répondre du modèle chargé : sa fiche, par-dessus la base.
    let chemin = en_service.map(|m| m.chemin).unwrap_or_default();
    let preset = fiche::reponses(
        presets::base(&etat.dossier)?,
        &modeles::reglages(&etat.dossier)?.fiche(&chemin),
    );
    let reponse = REPONSES.commencer(id)?;
    let attente = || {
        let _ = canal.send(Morceau::Attente);
    };
    if !REPONSES.attendre_une_place(&reponse, places(&etat.dossier, &chemin)?, attente) {
        return Err("réponse arrêtée avant de commencer".to_owned());
    }
    repondre_et_garder(
        (&app, &etat.dossier),
        id,
        (texte, joints),
        (envoi, index),
        &preset,
        &cle,
        (&canal, reponse.arret.clone()),
    )
}

/// Le fil à envoyer au modèle, enregistré quand il porte une demande nouvelle ou corrigée.
fn preparer(
    dossier: &Dossier,
    id: u64,
    texte: String,
    (envoi, index): (Envoi, Option<usize>),
    mut joints: Vec<pieces::Piece>,
) -> Result<Vec<Message>, String> {
    let _verrou = verrou();
    if envoi == Envoi::Regenerer {
        let ancien = messages::lire(dossier, id)?;
        let fil = match index {
            Some(index) => {
                let demande = ancien.get(index).cloned();
                let mut debut = messages::avant(ancien, index)?;
                debut.extend(demande);
                debut
            }
            None => messages::sans_derniere_reponse(ancien),
        };
        if fil.is_empty() {
            return Err("il n'y a pas encore de demande à reprendre".to_owned());
        }
        return Ok(fil);
    }
    if envoi == Envoi::Corriger {
        let ancien = messages::lire(dossier, id)?;
        if let Some(index) = index.or_else(|| ancien.iter().rposition(|m| m.role == Role::User)) {
            // Corriger sans rien joindre de nouveau garde les pièces de la demande d'avant.
            if joints.is_empty()
                && let Some(m) = ancien.get(index)
            {
                joints = m.pieces.clone();
            }
            messages::reecrire(dossier, id, messages::avant(ancien, index)?)?;
        }
    }
    conversations::titrer_si_neuve(dossier, id, &texte)?;
    messages::ajouter(
        dossier,
        id,
        Message {
            role: Role::User,
            contenu: texte,
            reflexion: None,
            date: maintenant(),
            appels: Vec::new(),
            pieces: joints,
            coupee: false,
        },
    )
}

/// Une écriture qui attend l'accord de l'utilisateur.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Accord {
    numero: u64,
    conversation: u64,
    nom: String,
    nouveau: bool,
    lignes: Vec<differences::Ligne>,
    /// La commande à exécuter, quand ce n'est pas une écriture.
    commande: Option<String>,
    genre: Genre,
    /// Les réponses proposées d'une question.
    choix: Vec<String>,
}

/// Ce que l'accord autorise.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Genre {
    Ecriture,
    PowerShell,
    /// Une commande du Linux isolé, avec le réseau.
    Linux,
    /// Une recherche ou une page : ce qui sort du PC.
    Web,
    /// Une question de l'agent, avec ses réponses proposées.
    Question,
    /// Une compétence rédigée par le modèle, à relire avant de la garder.
    Competence,
    /// Retenir ou oublier quelque chose sur l'utilisateur, après avoir lu autre chose que lui.
    Souvenir,
    /// La commande de vérification, quand des écritures n'ont pas été relues.
    Verification,
    /// L'outil d'un serveur branché par l'utilisateur.
    Extension,
    /// Ouvrir un site ou y écrire.
    Site,
    /// Un geste qui engage : envoyer, payer, supprimer.
    Engagement,
    /// C'est à l'utilisateur d'agir dans le navigateur.
    Main,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choix {
    Oui,
    /// Oui, et sans redemander pour cette conversation tant que l'appli est ouverte.
    Toujours,
    Non,
}

/// Ce que l'utilisateur renvoie : un choix d'accord, ou la réponse à une question.
enum Retour {
    Choix(Choix),
    Texte(String),
}

static ACCORD: Mutex<Option<(Accord, Sender<Retour>)>> = Mutex::new(None);
static TOUJOURS: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());
/// Les conversations où « Toujours ici » a été donné pour le web, jusqu'à la fermeture.
static TOUJOURS_WEB: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());
/// Les outils d'extension acceptés pour toute une conversation, jusqu'à la fermeture.
static TOUJOURS_EXTENSIONS: Mutex<BTreeSet<(u64, String)>> = Mutex::new(BTreeSet::new());
/// Les sites du navigateur acceptés pour toute une conversation, jusqu'à la fermeture.
static TOUJOURS_SITES: Mutex<BTreeSet<(u64, String)>> = Mutex::new(BTreeSet::new());
static NUMERO_ACCORD: AtomicU64 = AtomicU64::new(1);

fn accord() -> MutexGuard<'static, Option<(Accord, Sender<Retour>)>> {
    ACCORD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn toujours() -> MutexGuard<'static, BTreeSet<u64>> {
    TOUJOURS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Une seule demande d'accord à l'écran, même quand plusieurs agents travaillent.
static TOUR: Mutex<()> = Mutex::new(());
/// Pour le web, « Toujours ici » donné à un agent vaut pour ceux qui attendent.
static TOUR_WEB: Mutex<()> = Mutex::new(());

/// Un outil d'une extension active, pour la demande en cours.
#[derive(Clone)]
struct Extension {
    /// Le nom donné au modèle.
    nom: String,
    serveur: String,
    resume: String,
    mode_d_emploi: String,
    /// Ses outils qui rendent une image dans un fichier, s'il vient du catalogue.
    rendus: Option<&'static mcp::catalogue::Rendus>,
    outil: mcp::connexion::Outil,
    mode: mcp::Mode,
}

/// Les outils des serveurs actifs, démarrés au besoin. Un serveur qui ne répond pas est noté au journal et laissé.
fn extensions_actives(dossier: &Dossier) -> Vec<Extension> {
    let serveurs = match mcp::lire(dossier) {
        Ok(serveurs) => serveurs,
        Err(e) => {
            journal::consigner(dossier, "extension", &e);
            return Vec::new();
        }
    };
    let mut outils: Vec<Extension> = Vec::new();
    for (nom, serveur) in serveurs.iter().filter(|(_, s)| s.actif) {
        let connexion = match mcp::connexion(dossier, nom) {
            Ok(connexion) => connexion,
            Err(_) => {
                // Le nom et l'erreur viennent de sa configuration : essayer l'extension les redit à l'écran.
                journal::consigner(
                    dossier,
                    "extension",
                    "une extension n'a pas répondu : essaie-la dans « Réglages »",
                );
                continue;
            }
        };
        let (proposes, instructions) = {
            let connexion = connexion.lock().unwrap_or_else(PoisonError::into_inner);
            (connexion.outils.clone(), connexion.instructions.clone())
        };
        let du_catalogue = mcp::du_catalogue(dossier, nom, serveur);
        let mode_d_emploi = mcp::mode_d_emploi(&instructions, du_catalogue.map_or("", |c| c.conseils));
        let rendus = du_catalogue.and_then(|c| c.rendus.as_ref());
        for outil in proposes {
            let mode = serveur.modes.get(&outil.nom).copied().unwrap_or_default();
            let au_modele = mcp::nom_modele(nom, &outil.nom);
            if mode != mcp::Mode::Non && !outils.iter().any(|o| o.nom == au_modele) {
                outils.push(Extension {
                    nom: au_modele,
                    serveur: nom.clone(),
                    resume: serveur.description.clone(),
                    mode_d_emploi: mode_d_emploi.clone(),
                    rendus,
                    outil,
                    mode,
                });
            }
        }
    }
    outils
}

impl Reel<'_> {
    /// L'accord pour un site, une fois ou pour la conversation. `quoi` est montré tel quel.
    fn accord_site(&self, titre: &str, site: &str, quoi: String) -> bool {
        let ici = (self.conversation, site.to_owned());
        let toujours = || TOUJOURS_SITES.lock().unwrap_or_else(PoisonError::into_inner);
        if toujours().contains(&ici) {
            return true;
        }
        match self.attendre_accord(titre, false, Vec::new(), Some(quoi), Genre::Site) {
            Choix::Toujours => {
                toujours().insert(ici);
                true
            }
            choix => choix == Choix::Oui,
        }
    }

    /// Un geste qui engage se demande à chaque fois.
    fn accord_engagement(&self, titre: &str, quoi: String) -> bool {
        self.attendre_accord(titre, false, Vec::new(), Some(quoi), Genre::Engagement) == Choix::Oui
    }

    /// Met la page devant l'utilisateur et attend qu'il rende la main ; `false` s'il abandonne.
    fn passer_la_main(&self, raison: &str) -> bool {
        navigateur::montrer(&self.app);
        let choix = self.attendre_accord("À toi", false, Vec::new(), Some(raison.to_owned()), Genre::Main);
        if choix == Choix::Oui {
            navigateur::prendre_la_main(false);
        }
        choix == Choix::Oui
    }

    /// La page après un geste. Si une vérification humaine la barre, c'est à l'utilisateur : l'appli n'attend pas que le
    /// modèle le demande.
    fn apres_le_geste(&self, page: String) -> Result<Option<String>, String> {
        if !navigateur::etat_page(&self.app)?.barrage {
            return Ok(Some(page));
        }
        journal::consigner(
            self.dossier,
            "navigateur",
            "vérification humaine : la main est à l'utilisateur",
        );
        if !self.passer_la_main("Cette page demande une vérification humaine : fais-la, puis « C'est fait ».")
        {
            return Ok(None);
        }
        navigateur::lire(&self.app).map(Some)
    }

    fn naviguer_vraiment(&mut self, demande: &DemandeNav) -> Result<Option<String>, String> {
        let app = self.app.clone();
        if let DemandeNav::Attendre(raison) = demande {
            if !self.passer_la_main(raison) {
                return Ok(None);
            }
            return navigateur::lire(&app).map(Some);
        }
        if navigateur::main_prise() {
            return Err(
                "l'utilisateur a pris la main dans le navigateur : appelle navigateur_attendre".to_owned(),
            );
        }
        match demande {
            DemandeNav::Ouvrir(adresse) => {
                let adresse = navigateur::adresse_demandee(adresse)?;
                let site = navigateur::site(adresse.as_str());
                if !self.accord_site(&format!("Ouvrir {site} ?"), &site, adresse.to_string()) {
                    return Ok(None);
                }
                journal::consigner(self.dossier, "navigateur", "page ouverte, avec accord");
                self.apres_le_geste(navigateur::ouvrir(&app, &adresse)?)
            }
            DemandeNav::Lire => self.apres_le_geste(navigateur::lire(&app)?),
            DemandeNav::Cliquer(element) => {
                let mut cible = navigateur::cible(&app, *element)?;
                let site = navigateur::site(&cible.adresse);
                if navigateur::engage(&cible.element) {
                    // La vérification se fait juste avant l'envoi : passée plus tôt, elle aurait expiré.
                    if navigateur::etat_page(&app)?.captcha {
                        if !self.passer_la_main(
                            "Fais la vérification de ce formulaire, sans l'envoyer, puis « C'est fait ».",
                        ) {
                            return Ok(None);
                        }
                        // Si l'utilisateur a envoyé lui-même, la page a changé : le modèle la découvre.
                        if navigateur::etat_page(&app)?.adresse != cible.adresse {
                            return navigateur::lire(&app).map(Some);
                        }
                        cible = navigateur::cible(&app, *element)?;
                    }
                    let titre = format!("Cliquer « {} » sur {site} ?", cible.element.nom);
                    if !self.accord_engagement(&titre, cible.adresse.clone()) {
                        return Ok(None);
                    }
                    journal::consigner(self.dossier, "navigateur", "un clic qui engage, accepté");
                }
                self.apres_le_geste(navigateur::cliquer(&app, &cible)?)
            }
            DemandeNav::Saisir {
                element,
                texte,
                valider,
            } => {
                let cible = navigateur::champ(&app, *element)?;
                if cible.element.secret {
                    return Err(
                        "champ secret : appelle navigateur_attendre pour que l'utilisateur le remplisse"
                            .to_owned(),
                    );
                }
                let site = navigateur::site(&cible.adresse);
                let montre = format!("{} : {texte}", cible.element.nom);
                let accepte = if *valider {
                    self.accord_engagement(&format!("Écrire puis envoyer sur {site} ?"), montre)
                } else {
                    self.accord_site(&format!("Écrire sur {site} ?"), &site, montre)
                };
                if !accepte {
                    return Ok(None);
                }
                // Avec une vérification en attente, le texte est écrit sans être envoyé : le clic d'envoi la demandera.
                let envoyer = *valider && !navigateur::etat_page(&app)?.captcha;
                let mut page = navigateur::saisir(&app, *element, texte, envoyer)?;
                if *valider && !envoyer {
                    page.push_str("\n\nÉcrit, mais pas envoyé : clique le bouton d'envoi.");
                }
                self.apres_le_geste(page)
            }
            DemandeNav::Choisir { element, option } => {
                let cible = navigateur::champ(&app, *element)?;
                let site = navigateur::site(&cible.adresse);
                let montre = format!("{} : {option}", cible.element.nom);
                if !self.accord_site(&format!("Choisir sur {site} ?"), &site, montre) {
                    return Ok(None);
                }
                self.apres_le_geste(navigateur::choisir(&app, *element, option)?)
            }
            DemandeNav::Attendre(_) => Ok(None),
        }
    }
}

/// La boucle de l'agent branchée sur le serveur, l'écran et le disque.
#[derive(Clone)]
struct Reel<'a> {
    app: AppHandle,
    dossier: &'a Dossier,
    conversation: u64,
    cle: &'a str,
    canal: &'a Channel<Morceau>,
    /// Passe à vrai quand l'utilisateur arrête cette réponse.
    arret: Arc<AtomicBool>,
    /// En régénérant, l'ancienne réponse ne part qu'à la première nouveauté, après une copie.
    remplace: bool,
    /// Le Linux isolé est installé : lu une fois par demande.
    avec_linux: bool,
    /// La recherche web est prête et proposée : lu une fois par demande.
    avec_web: bool,
    /// Les instructions permanentes, lues avec les presets.
    instructions: String,
    reglages: ReglagesAgent,
    contexte: u64,
    /// La commande de vérification de la conversation.
    verification: Option<String>,
    /// Le dépôt GitHub du dossier de travail, si « Livrer sur GitHub » est coché.
    depot: Option<DepotGit>,
    /// Le dossier est un dépôt GitHub, sans le droit de livrer.
    depot_a_cocher: bool,
    /// « Écrire sans demander » est coché.
    sans_demander: bool,
    /// « Plan d'abord » est allumé pour cette conversation.
    plan_d_abord: bool,
    /// Conversation privée : ni souvenirs, ni fiche « Toi ».
    privee: bool,
    extensions: Vec<Extension>,
    dossier_travail: Option<PathBuf>,
    /// Le modèle chargé comprend les images.
    voit: bool,
    /// Les images rendues par les outils pendant ce tour.
    images: Vec<pieces::Piece>,
}

impl Reel<'_> {
    /// Garde les images d'un outil, pour la personne et pour le modèle s'il voit ; sinon le dit dans le résultat.
    fn montrer_images(&mut self, outil: &str, images: &[Vec<u8>], mut texte: String) -> String {
        if images.is_empty() {
            return texte;
        }
        if !self.voit {
            texte.push_str("\n(Tu ne vois pas les images : elle est montrée à l'utilisateur, pas à toi.)");
        }
        for octets in images {
            match pieces::garder_image_d_outil(
                self.dossier,
                self.conversation,
                outil,
                octets,
                self.voit,
                maintenant(),
            ) {
                Ok(piece) => self.images.push(piece),
                Err(e) => journal::consigner(self.dossier, "extension", &format!("image non gardée : {e}")),
            }
        }
        texte
    }

    /// Un souvenir se demande à chaque fois.
    fn accord_souvenir(&self, titre: &str, quoi: String) -> bool {
        self.attendre_accord(titre, false, Vec::new(), Some(quoi), Genre::Souvenir) == Choix::Oui
    }

    /// Montre une demande d'accord et attend la réponse ; « Arrêter » vaut un refus.
    fn attendre_accord(
        &self,
        nom: &str,
        nouveau: bool,
        lignes: Vec<differences::Ligne>,
        commande: Option<String>,
        genre: Genre,
    ) -> Choix {
        match self.attendre(nom, nouveau, lignes, commande, genre, Vec::new()) {
            Some(Retour::Choix(choix)) => choix,
            _ => Choix::Non,
        }
    }

    /// Montre la demande et attend ; `None` si l'utilisateur arrête.
    fn attendre(
        &self,
        nom: &str,
        nouveau: bool,
        lignes: Vec<differences::Ligne>,
        commande: Option<String>,
        genre: Genre,
        choix: Vec<String>,
    ) -> Option<Retour> {
        let _tour = prendre_un_tour(&TOUR, &self.arret)?;
        let (envoyer, recevoir) = channel();
        let demande = Accord {
            numero: NUMERO_ACCORD.fetch_add(1, Ordering::SeqCst),
            conversation: self.conversation,
            nom: nom.to_owned(),
            nouveau,
            lignes,
            commande,
            genre,
            choix,
        };
        *accord() = Some((demande, envoyer));
        let _ = self.canal.send(Morceau::Accord);
        let retour = loop {
            match recevoir.recv_timeout(Duration::from_millis(200)) {
                Ok(retour) => break Some(retour),
                Err(RecvTimeoutError::Timeout) if !self.arret.load(Ordering::SeqCst) => {}
                Err(_) => break None,
            }
        };
        *accord() = None;
        retour
    }
}

impl Garde for Reel<'_> {
    fn accepter(&mut self, quoi: &str) -> bool {
        let commande = Some(quoi.to_owned());
        self.attendre_accord("GitHub", false, Vec::new(), commande, Genre::PowerShell) == Choix::Oui
    }

    fn arrete(&self) -> bool {
        self.arret.load(Ordering::SeqCst)
    }
}

impl Monde for Reel<'_> {
    fn produire(&mut self, corps: &Value, recevoir: &mut dyn FnMut(Morceau)) -> Result<(), String> {
        discussion::repondre(self.cle, corps, |morceau| {
            if let Some(morceau) = morceau {
                if !matches!(morceau, Morceau::Outil { .. }) {
                    // Une page fermée ne reçoit plus rien : la réponse continue et sera relue du disque.
                    let _ = self.canal.send(morceau.clone());
                }
                recevoir(morceau);
            }
            !self.arret.load(Ordering::SeqCst)
        })
    }

    fn accepter(&mut self, nom: &str, avant: Option<&str>, apres: &str) -> bool {
        if toujours().contains(&self.conversation) {
            self.ecrit_sans_regard();
            return true;
        }
        let choix = self.attendre_accord(
            nom,
            avant.is_none(),
            differences::lignes(avant.unwrap_or_default(), apres),
            None,
            Genre::Ecriture,
        );
        if choix == Choix::Toujours {
            toujours().insert(self.conversation);
        }
        choix != Choix::Non
    }

    fn accepter_commande(&mut self, commande: &str) -> bool {
        // « Toujours ici » ne vaut que pour les écritures : chaque commande se lit et s'accepte.
        let commande = Some(commande.to_owned());
        self.attendre_accord("PowerShell", false, Vec::new(), commande, Genre::PowerShell) == Choix::Oui
    }

    fn executer(&mut self, commande: &str, dossier: &Path) -> Result<String, String> {
        let _ = self.canal.send(Morceau::Etape);
        let canal = self.canal;
        let sortie = powershell::executer(
            commande,
            dossier,
            self.reglages.delai(),
            || self.arret.load(Ordering::SeqCst),
            &|texte| {
                // Une page fermée ne reçoit plus rien : la sortie complète sera dans le fil.
                let _ = canal.send(Morceau::Sortie {
                    texte: texte.to_owned(),
                });
            },
        )?;
        journal::consigner(self.dossier, "agent", "une commande exécutée, avec accord");
        Ok(sortie)
    }

    fn github(&self) -> bool {
        self.depot.is_some()
    }

    fn depot_a_cocher(&self) -> bool {
        self.depot_a_cocher
    }

    fn sans_demander(&self) -> bool {
        self.sans_demander
    }

    fn plan_d_abord(&self) -> bool {
        self.plan_d_abord
    }

    fn agents_personnels(&self) -> Vec<agent::equipe::Profil> {
        agents_perso::profils(self.dossier)
    }

    fn reflechir(&mut self, corps: &Value, recevoir: &mut dyn FnMut(Morceau)) -> Result<(), String> {
        discussion::repondre(self.cle, corps, |morceau| {
            if let Some(morceau) = morceau {
                recevoir(morceau);
            }
            !self.arret.load(Ordering::SeqCst)
        })
    }

    fn avancer(&mut self, agent: &str, outil: &str, sujet: &str) {
        let _ = self.canal.send(Morceau::Agent {
            agent: agent.to_owned(),
            outil: outil.to_owned(),
            sujet: sujet.to_owned(),
        });
    }

    fn jumeau(&self) -> Option<Self> {
        Some(self.clone())
    }

    fn navigateur(&self) -> bool {
        self.reglages.navigateur
    }

    fn creation_de_competences(&self) -> bool {
        true
    }

    fn creer_competence(&mut self, nouvelle: &NouvelleCompetence) -> Option<Result<(), String>> {
        let nom = nouvelle.nom.as_str();
        let (description, corps) =
            match competences::proposee(self.dossier, nom, &nouvelle.description, &nouvelle.instructions) {
                Ok(vue) => vue,
                Err(e) => return Some(Err(e)),
            };
        // Tout ce qui sera enregistré est montré : le modèle le suivra ensuite.
        let montre = format!("Quand l'utiliser : {description}\n\n{corps}");
        let titre = format!("Enregistrer la compétence « /{nom} » ?");
        if self.attendre_accord(&titre, true, Vec::new(), Some(montre), Genre::Competence) != Choix::Oui {
            return None;
        }
        let garde = competences::enregistrer(self.dossier, nom, &description, &corps, true);
        if garde.is_ok() {
            journal::consigner(
                self.dossier,
                "competence",
                "une compétence rédigée par le modèle et acceptée",
            );
        }
        Some(garde)
    }

    fn naviguer(&mut self, demande: &DemandeNav) -> Option<Result<String, String>> {
        let _ = self.canal.send(Morceau::Etape);
        self.naviguer_vraiment(demande).transpose()
    }

    fn fond(&mut self, demande: &DemandeFond, dossier: &Path) -> Result<String, String> {
        match demande {
            DemandeFond::Lancer(commande) => {
                let numero = arriere_plan::lancer(self.conversation, commande, dossier, self.maintenant())?;
                journal::consigner(
                    self.dossier,
                    "agent",
                    "une commande lancée en arrière-plan, avec accord",
                );
                // Deux secondes pour qu'une erreur de départ se voie tout de suite.
                std::thread::sleep(Duration::from_secs(2));
                arriere_plan::lire(self.conversation, numero)
            }
            DemandeFond::Lire(numero) => arriere_plan::lire(self.conversation, *numero),
            DemandeFond::Arreter(numero) => arriere_plan::arreter(self.conversation, *numero)
                .map(|()| format!("Tâche n° {numero} arrêtée.")),
        }
    }

    fn extensions(&self) -> Vec<OutilExterne> {
        self.extensions
            .iter()
            .map(|e| OutilExterne {
                nom: e.nom.clone(),
                description: e.outil.description.clone(),
                schema: e.outil.schema.clone(),
                connecteur: e.serveur.clone(),
                resume: e.resume.clone(),
                mode_d_emploi: e.mode_d_emploi.clone(),
            })
            .collect()
    }

    fn appeler_extension(&mut self, nom: &str, arguments: &str) -> Option<Result<String, String>> {
        let Some(extension) = self.extensions.iter().find(|e| e.nom == nom).cloned() else {
            return Some(Err("cet outil n'existe pas".to_owned()));
        };
        let arguments: Value = match serde_json::from_str::<serde_json::Map<String, Value>>(arguments) {
            Ok(objet) => Value::Object(objet),
            Err(e) => return Some(Err(format!("arguments illisibles : {e}"))),
        };
        let ici = (self.conversation, extension.nom.clone());
        let toujours = || TOUJOURS_EXTENSIONS.lock().unwrap_or_else(PoisonError::into_inner);
        if extension.mode == mcp::Mode::Demander && !toujours().contains(&ici) {
            let titre = format!("{} · {}", extension.serveur, extension.outil.nom);
            let envoi = serde_json::to_string_pretty(&arguments).unwrap_or_default();
            let choix = self.attendre_accord(&titre, false, Vec::new(), Some(envoi), Genre::Extension);
            match choix {
                Choix::Non => return None,
                Choix::Toujours => {
                    toujours().insert(ici);
                }
                Choix::Oui => {}
            }
        }
        let _ = self.canal.send(Morceau::Etape);
        let mut images = Vec::new();
        let resultat = mcp::connexion(self.dossier, &extension.serveur).and_then(|connexion| {
            let mut connexion = connexion.lock().unwrap_or_else(PoisonError::into_inner);
            let resultat = connexion.appeler(&extension.outil.nom, arguments, &|| {
                self.arret.load(Ordering::SeqCst)
            });
            images = std::mem::take(&mut connexion.images);
            resultat
        });
        // Un rendu n'arrive que par son chemin : l'image est lue sur le disque, comme si l'outil l'avait renvoyée.
        if let (Ok(texte), Some(rendus)) = (&resultat, extension.rendus)
            && images.is_empty()
            && rendus.outils.contains(&extension.outil.nom.as_str())
        {
            images.extend(mcp::catalogue::image_rendue(rendus, &std::env::temp_dir(), texte));
        }
        let resultat = resultat.map(|texte| self.montrer_images(&extension.nom, &images, texte));
        journal::consigner(self.dossier, "extension", "une extension appelée");
        Some(resultat)
    }

    fn images_recues(&mut self) -> Vec<pieces::Piece> {
        std::mem::take(&mut self.images)
    }

    fn appeler_github(&mut self, nom: &str, arguments: &str) -> Result<String, String> {
        let depot = self
            .depot
            .clone()
            .ok_or_else(|| "pas de dépôt GitHub ici".to_owned())?;
        let _ = self.canal.send(Morceau::Etape);
        let resultat = github::appeler(&depot, nom, arguments, self);
        if !matches!(nom, "git_etat" | "github_ci") {
            // Le geste seul : ni le dépôt, ni ce que GitHub en dit, que le fil montre.
            let issue = if resultat.is_ok() {
                "fait"
            } else {
                "refusé ou raté"
            };
            journal::consigner(self.dossier, "github", &format!("{geste} : {issue}", geste = nom));
        }
        resultat
    }

    fn instructions(&self) -> &str {
        &self.instructions
    }

    fn souvenirs(&self, demande: &str) -> Option<String> {
        if self.privee {
            return None;
        }
        souvenirs::consigne(self.dossier, demande)
    }

    fn se_souvenir(
        &mut self,
        demande: &DemandeSouvenir,
        a_confirmer: bool,
    ) -> Option<Result<(String, Option<souvenirs::Trace>), String>> {
        match demande {
            DemandeSouvenir::Chercher(recherche) => {
                Some(souvenirs::chercher(self.dossier, recherche).map(|dit| (dit, None)))
            }
            DemandeSouvenir::Retenir(nouveau) => {
                // Refusé d'office avant de déranger : un secret ne se propose même pas.
                let montre = match souvenirs::a_montrer(self.dossier, nouveau) {
                    Ok(montre) => montre,
                    Err(e) => return Some(Err(e)),
                };
                if a_confirmer && !self.accord_souvenir("Retenir ceci sur toi ?", montre) {
                    return None;
                }
                let _verrou = verrou();
                let fait = souvenirs::retenir(self.dossier, nouveau, maintenant());
                Some(fait.map(|trace| {
                    journal::consigner(self.dossier, "souvenirs", "un souvenir retenu");
                    let numero = trace.apres.as_ref().map_or(0, |s| s.id);
                    (format!("Retenu (souvenir n° {numero})."), Some(trace))
                }))
            }
            DemandeSouvenir::Oublier(numero) => {
                if a_confirmer {
                    let texte = match souvenirs::lire_un(self.dossier, *numero) {
                        Ok(texte) => texte,
                        Err(e) => return Some(Err(e)),
                    };
                    if !self.accord_souvenir("Oublier ceci ?", texte) {
                        return None;
                    }
                }
                let _verrou = verrou();
                let fait = souvenirs::oublier(self.dossier, *numero);
                Some(fait.map(|trace| {
                    journal::consigner(self.dossier, "souvenirs", "un souvenir oublié");
                    (format!("Oublié (souvenir n° {numero})."), Some(trace))
                }))
            }
        }
    }

    fn demander(&mut self, question: &str, choix: &[String]) -> Option<String> {
        let retour = self.attendre(question, false, Vec::new(), None, Genre::Question, choix.to_vec());
        match retour {
            Some(Retour::Texte(texte)) => Some(texte),
            _ => None,
        }
    }

    fn contexte_max(&self) -> u64 {
        self.contexte
    }

    fn resumer(&mut self, corps: &Value) -> Result<String, String> {
        let mut texte = String::new();
        discussion::repondre(self.cle, corps, |morceau| {
            if let Some(Morceau::Texte { texte: bout }) = morceau {
                texte.push_str(&bout);
            }
            !self.arret.load(Ordering::SeqCst)
        })?;
        journal::consigner(
            self.dossier,
            "agent",
            "conversation résumée : contexte presque plein",
        );
        Ok(texte)
    }

    fn ecrit_sans_regard(&mut self) {
        if let Some(travail) = &self.dossier_travail
            && let Err(e) = non_relus::marquer(self.dossier, travail)
        {
            journal::consigner(
                self.dossier,
                "agent",
                &format!("marque « non relu » perdue : {e}"),
            );
            // Sans la marque, on ne lancera plus rien automatiquement pour ce message.
            self.verification = None;
        }
    }

    fn verifier(&mut self) -> Option<Verification> {
        let commande = self.verification.clone()?;
        let dossier = self.dossier_travail.clone()?;
        // La commande est la tienne, mais elle exécute ce qui est dans le dossier : du code que tu n'as pas relu
        // ne se lance pas sans toi.
        if non_relus::a_relire(self.dossier, &dossier) {
            let choix = self.attendre_accord(
                "Vérification",
                false,
                Vec::new(),
                Some(commande.clone()),
                Genre::Verification,
            );
            if choix != Choix::Oui || non_relus::relu(self.dossier, &dossier).is_err() {
                return None;
            }
        }
        let sortie = powershell::executer(
            &commande,
            &dossier,
            self.reglages.delai(),
            || self.arret.load(Ordering::SeqCst),
            &|_| {},
        )
        .unwrap_or_else(|e| e);
        let reussie = sortie.ends_with("[code de sortie 0]");
        journal::consigner(
            self.dossier,
            "agent",
            if reussie {
                "vérification réussie"
            } else {
                "vérification en échec"
            },
        );
        Some(Verification {
            commande,
            reussie,
            sortie,
        })
    }

    fn artefacts(&self) -> bool {
        true
    }

    fn artefact(&mut self, titre: &str, contenu: &str, numero: Option<u64>) -> Result<u64, String> {
        let numero = artefacts::ecrire(
            self.dossier,
            self.conversation,
            titre,
            contenu,
            numero,
            self.maintenant(),
        )?;
        let _ = self.canal.send(Morceau::Artefact { numero });
        Ok(numero)
    }

    fn web(&self) -> bool {
        self.avec_web
    }

    fn accepter_web(&mut self, demande: &DemandeWeb) -> bool {
        let Some(_tour) = prendre_un_tour(&TOUR_WEB, &self.arret) else {
            return false;
        };
        let toujours = || TOUJOURS_WEB.lock().unwrap_or_else(PoisonError::into_inner);
        if toujours().contains(&self.conversation) {
            return true;
        }
        let (nom, texte) = match demande {
            DemandeWeb::Chercher(requete) => ("Recherche", requete),
            DemandeWeb::Lire { adresse, .. } => ("Page", adresse),
        };
        let choix = self.attendre_accord(nom, false, Vec::new(), Some(texte.clone()), Genre::Web);
        if choix == Choix::Toujours {
            toujours().insert(self.conversation);
        }
        choix != Choix::Non
    }

    fn executer_web(&mut self, demande: &DemandeWeb) -> Result<String, String> {
        let _ = self.canal.send(Morceau::Etape);
        let arreter = || self.arret.load(Ordering::SeqCst);
        match demande {
            DemandeWeb::Chercher(requete) => web::chercher(
                self.conversation,
                requete,
                &self.reglages.langue,
                self.reglages.resultats,
                arreter,
            ),
            DemandeWeb::Lire { adresse, debut } => {
                web::lire_page(self.conversation, adresse, *debut, arreter)
            }
        }
    }

    fn linux(&self) -> bool {
        self.avec_linux
    }

    fn accepter_reseau(&mut self, commande: &str) -> bool {
        let commande = Some(commande.to_owned());
        self.attendre_accord("Linux", false, Vec::new(), commande, Genre::Linux) == Choix::Oui
    }

    fn linux_executer(&mut self, commande: &str, reseau: bool) -> Result<String, String> {
        let _ = self.canal.send(Morceau::Etape);
        let sortie = linux::executer(self.conversation, commande, reseau, self.reglages.delai(), || {
            self.arret.load(Ordering::SeqCst)
        })?;
        if reseau {
            journal::consigner(
                self.dossier,
                "agent",
                "une commande Linux avec réseau, avec accord",
            );
        }
        Ok(sortie)
    }

    fn linux_deposer(&mut self, nom: &str, contenu: &[u8]) -> Result<(), String> {
        linux::deposer(self.conversation, nom, contenu)
    }

    fn linux_lire(&mut self, nom: &str) -> Result<String, String> {
        linux::lire(self.conversation, nom)
    }

    fn ecrire(&mut self, fichier: &Path, nom: &str, contenu: &str) -> Result<u32, String> {
        let _verrou = verrou();
        let numero = modifications::ecrire(self.dossier, self.conversation, fichier, nom, contenu)?;
        journal::consigner(self.dossier, "agent", "un fichier écrit");
        Ok(numero)
    }

    fn garder(&mut self, fil: &[Message]) -> Result<(), String> {
        {
            let _verrou = verrou();
            if std::mem::take(&mut self.remplace) {
                messages::reecrire(self.dossier, self.conversation, fil.to_vec())?;
            } else {
                messages::remplacer(self.dossier, self.conversation, fil.to_vec())?;
            }
        }
        let _ = self.canal.send(Morceau::Etape);
        Ok(())
    }

    fn arrete(&self) -> bool {
        self.arret.load(Ordering::SeqCst)
    }

    fn maintenant(&self) -> u64 {
        maintenant()
    }
}

/// Les endroits où l'agent ne travaille jamais.
fn dossiers_interdits(dossier: &Dossier) -> Result<Vec<PathBuf>, String> {
    let mut interdits = vec![
        dossier.racine().to_path_buf(),
        Commun::du_profil()?.racine().to_path_buf(),
    ];
    for variable in ["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramData"] {
        interdits.extend(std::env::var_os(variable).map(PathBuf::from));
    }
    Ok(interdits)
}

/// Le dossier de travail d'une conversation, revérifié à chaque fois.
fn travail_de(dossier: &Dossier, id: u64) -> Result<Option<Travail>, String> {
    let chemin = conversations::lister(dossier)?
        .into_iter()
        .find(|c| c.id == id)
        .and_then(|c| c.dossier);
    chemin
        .map(|c| Travail::ouvrir(c.as_ref(), &dossiers_interdits(dossier)?))
        .transpose()
}

fn repondre_et_garder(
    (app, dossier): (&AppHandle, &Dossier),
    id: u64,
    (texte, joints): (String, Vec<PathBuf>),
    (envoi, index): (Envoi, Option<usize>),
    preset: &Preset,
    cle: &str,
    (canal, arret): (&Channel<Morceau>, Arc<AtomicBool>),
) -> Result<Vec<Message>, String> {
    let travail = travail_de(dossier, id)?;
    let voit = etat_modele().is_some_and(|m| m.vision);
    // Les pièces sont vérifiées et copiées avant de toucher à la conversation.
    let nouvelles = if envoi == Envoi::Regenerer {
        Vec::new()
    } else {
        let contexte = etat_modele().map_or(0, |m| u64::from(m.contexte));
        pieces::ajouter(dossier, id, &joints, (voit, contexte), maintenant())?
    };
    let mut fil = preparer(dossier, id, texte, (envoi, index), nouvelles)?;
    pieces::charger(dossier, id, &mut fil, voit);
    navigateur::permettre(&reglages_agent::lire(dossier).exceptions);
    let mut monde = Reel {
        app: app.clone(),
        dossier,
        conversation: id,
        cle,
        canal,
        arret,
        remplace: envoi == Envoi::Regenerer,
        avec_linux: travail.is_some() && linux::installee(),
        avec_web: choix_linux(dossier).proposer_recherche && web::etat() == Recherche::Prete,
        instructions: presets::lire(dossier)?.instructions,
        reglages: reglages_agent::lire(dossier),
        contexte: etat_modele().map_or(0, |m| u64::from(m.contexte)),
        verification: None,
        depot: None,
        depot_a_cocher: false,
        sans_demander: false,
        plan_d_abord: false,
        privee: false,
        extensions: extensions_actives(dossier),
        dossier_travail: travail.as_ref().map(|t| t.racine().to_path_buf()),
        voit,
        images: Vec::new(),
    };
    let conversation = conversations::lister(dossier)?.into_iter().find(|c| c.id == id);
    monde.verification = conversation.as_ref().and_then(|c| c.verification.clone());
    monde.sans_demander = conversation.as_ref().is_some_and(|c| c.sans_demander);
    monde.plan_d_abord = conversation.as_ref().is_some_and(|c| c.plan_d_abord);
    // Une conversation introuvable est traitée comme privée : rien n'est lu ni retenu à son insu.
    monde.privee = conversation.as_ref().is_none_or(|c| c.privee);
    // Un dépôt sans le droit coché : le modèle le dit au lieu d'essayer.
    let depot = travail.as_ref().and_then(|t| DepotGit::ouvrir(t.racine()).ok());
    if conversation.is_some_and(|c| c.livrer) {
        monde.depot = depot;
    } else {
        monde.depot_a_cocher = depot.is_some();
    }
    agent::derouler(
        &mut monde,
        fil,
        preset,
        travail.as_ref(),
        &competences::lister(dossier),
    )?;
    // Le disque fait foi : une réponse vide en régénérant laisse l'ancienne.
    let _verrou = verrou();
    messages::lire(dossier, id)
}

/// Donne à une conversation un dossier de travail, désigné par l'utilisateur dans la fenêtre de Windows.
#[tauri::command(async)]
pub fn choisir_dossier_travail(
    app: AppHandle,
    etat: State<'_, Etat>,
    id: u64,
    chemin: String,
) -> Result<Vec<Conversation>, String> {
    if !fichiers::accorde(&app, chemin.as_ref()) {
        return Err("choisis ce dossier dans la fenêtre de Windows".to_owned());
    }
    Travail::ouvrir(chemin.as_ref(), &dossiers_interdits(&etat.dossier)?)?;
    let _verrou = verrou();
    // Un nouveau dossier : les accords donnés pour l'ancien ne valent plus.
    toujours().remove(&id);
    conversations::definir_dossier(&etat.dossier, id, Some(chemin))
}

#[tauri::command(async)]
pub fn retirer_dossier_travail(etat: State<'_, Etat>, id: u64) -> Result<Vec<Conversation>, String> {
    let _verrou = verrou();
    toujours().remove(&id);
    conversations::definir_dossier(&etat.dossier, id, None)
}

#[tauri::command]
pub fn lire_accord() -> Option<Accord> {
    accord().as_ref().map(|(a, _)| a.clone())
}

#[tauri::command]
pub fn repondre_accord(numero: u64, choix: Choix) {
    if let Some((demande, envoyer)) = accord().as_ref()
        && demande.numero == numero
    {
        // La boucle a pu s'arrêter entre-temps : il n'y a alors plus personne à prévenir.
        let _ = envoyer.send(Retour::Choix(choix));
    }
}

#[tauri::command(async)]
pub fn lister_modifications(etat: State<'_, Etat>, id: u64) -> Result<Vec<Modification>, String> {
    let _verrou = verrou();
    modifications::lister(&etat.dossier, id)
}

#[tauri::command(async)]
pub fn annuler_modification(
    etat: State<'_, Etat>,
    id: u64,
    numero: u32,
) -> Result<Vec<Modification>, String> {
    let _verrou = verrou();
    modifications::annuler(&etat.dossier, id, numero)?;
    journal::consigner(&etat.dossier, "agent", "une écriture annulée");
    modifications::lister(&etat.dossier, id)
}

#[tauri::command(async)]
pub fn lire_instructions(etat: State<'_, Etat>) -> Result<String, String> {
    Ok(presets::lire(&etat.dossier)?.instructions)
}

/// Le modèle proposé d'office dans la conversation.
#[tauri::command(async)]
pub fn definir_modele_defaut(etat: State<'_, Etat>, chemin: String) -> Result<Inventaire, String> {
    if !inventaire(&etat.dossier)?
        .modeles
        .iter()
        .any(|m| m.chemin == chemin)
    {
        return Err("ce modèle n'est plus là : actualise la liste".to_owned());
    }
    {
        let _verrou = verrou();
        modeles::definir_defaut(&etat.dossier, &chemin)?;
    }
    inventaire(&etat.dossier)
}

/// Retire les vieilles versions d'un moteur, sur demande. Une version qu'une autre appli utilise reste.
#[tauri::command(async)]
pub fn nettoyer_moteur(etat: State<'_, Etat>, moteur: String) -> Result<EtatMoteurs, String> {
    let moteur = moteur_nomme(&moteur)?;
    let commun = Commun::du_profil()?;
    let choix = moteurs::lire_choix(&etat.dossier)?;
    let installees = socle::versions(&commun, moteur.id);
    let mut restes = Vec::new();
    for version in moteurs::anciennes(&installees, &choix.ecartees(moteur)) {
        let version_dite = format!("{} {}", moteur.nom, publication::afficher(moteur, version));
        match socle::effacer(&commun, moteurs::APPLI, moteur.id, version, false) {
            Ok(()) => journal::consigner(&etat.dossier, "moteur", &format!("{version_dite} retiré")),
            Err(e) => restes.push(format!("{version_dite} : {e}")),
        }
    }
    etat_des_moteurs(&etat.dossier, restes)
}

/// Ce que le Journal garde d'un rangement : des comptes, sans les noms des fichiers.
fn rangement_pour_le_journal(deplaces: usize, restes: usize) -> String {
    let dit = format!("{deplaces} fichier(s) rangé(s) dans le dossier commun");
    if restes == 0 {
        dit
    } else {
        format!("{dit}, {restes} resté(s) en place")
    }
}

/// Range les modèles de la 0.27 dans le dossier commun, et le dit à la 0.27. Rend le bilan en une phrase.
#[tauri::command(async)]
pub fn ranger_modeles(etat: State<'_, Etat>) -> Result<String, String> {
    // Un modèle chargé tient son fichier ouvert.
    if actif().1.is_some() {
        return Err("décharge d'abord le modèle".to_owned());
    }
    let commun = Commun::du_profil()?;
    let profil = std::env::var_os("USERPROFILE")
        .ok_or_else(|| "le dossier de l'utilisateur est introuvable".to_owned())?;
    let _verrou = verrou();
    let _commun = commun.verrouiller(moteurs::APPLI)?;
    let ancien = crate::reprise::ancien_dossier(std::path::Path::new(&profil));
    let bilan = deplacement::deplacer(&ancien.join("models"), &commun.modeles());
    modeles::suivre(&etat.dossier, &bilan.deplaces)?;
    let ancienne = deplacement::dire_a_la_0_27(&etat.dossier, &commun.modeles(), profil.as_ref());
    let mut phrases = vec![format!(
        "{} fichier(s) rangé(s) dans le dossier commun",
        bilan.deplaces.len()
    )];
    match ancienne {
        Ok(true) => phrases.push("la 0.27 connaît le nouveau dossier".to_owned()),
        Ok(false) => {}
        Err(e) => phrases.push(format!("la 0.27 n'a pas pu être prévenue : {e}")),
    }
    if !bilan.restes.is_empty() {
        phrases.push(format!("restés en place : {}", bilan.restes.join(" · ")));
    }
    let pour_le_journal = rangement_pour_le_journal(bilan.deplaces.len(), bilan.restes.len());
    journal::consigner(&etat.dossier, "modele", &pour_le_journal);
    Ok(phrases.join(" ; "))
}

/// Ce que l'onglet « Linux isolé » montre.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatLinux {
    installee: bool,
    maj_au_lancement: bool,
    emplacement: String,
    recherche: Recherche,
    proposer_recherche: bool,
}

/// Les choix de l'utilisateur sur le Linux, dans `linux.json`. Tout est coché d'office.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ChoixLinux {
    maj_au_lancement: bool,
    proposer_recherche: bool,
}

impl Default for ChoixLinux {
    fn default() -> Self {
        Self {
            maj_au_lancement: true,
            proposer_recherche: true,
        }
    }
}

fn choix_linux(dossier: &Dossier) -> ChoixLinux {
    fichier_reglages::lire(dossier, "linux.json")
}

fn etat_du_linux(dossier: &Dossier) -> EtatLinux {
    let choix = choix_linux(dossier);
    EtatLinux {
        installee: linux::installee(),
        maj_au_lancement: choix.maj_au_lancement,
        emplacement: dossier.racine().join("linux").display().to_string(),
        recherche: web::etat(),
        proposer_recherche: choix.proposer_recherche,
    }
}

/// Une seule opération sur la distribution à la fois : installation, mise à jour ou retrait.
static LINUX: Mutex<()> = Mutex::new(());
const LINUX_OCCUPE: &str = "une opération sur le Linux est déjà en cours";

#[tauri::command(async)]
pub fn etat_linux(etat: State<'_, Etat>) -> EtatLinux {
    etat_du_linux(&etat.dossier)
}

fn garder_choix_linux(dossier: &Dossier, choix: &ChoixLinux) -> Result<EtatLinux, String> {
    fichier_reglages::ecrire(dossier, "linux.json", choix)?;
    Ok(etat_du_linux(dossier))
}

#[tauri::command(async)]
pub fn regler_maj_linux(etat: State<'_, Etat>, valeur: bool) -> Result<EtatLinux, String> {
    let mut choix = choix_linux(&etat.dossier);
    choix.maj_au_lancement = valeur;
    garder_choix_linux(&etat.dossier, &choix)
}

#[tauri::command(async)]
pub fn regler_recherche(etat: State<'_, Etat>, valeur: bool) -> Result<EtatLinux, String> {
    let mut choix = choix_linux(&etat.dossier);
    choix.proposer_recherche = valeur;
    garder_choix_linux(&etat.dossier, &choix)
}

#[tauri::command(async)]
pub fn installer_recherche(app: AppHandle, etat: State<'_, Etat>) -> Result<EtatLinux, String> {
    if !linux::installee() {
        return Err("installe d'abord le Linux isolé".to_owned());
    }
    let _seul = LINUX.try_lock().map_err(|_| LINUX_OCCUPE.to_owned())?;
    let tache = taches::commencer(&app, "Recherche web");
    tache.avancer(None, "SearXNG et ses paquets");
    let resultat = web::installer().map(|()| "Recherche web installée".to_owned());
    let bilan = resultat
        .clone()
        .unwrap_or_else(|e| format!("recherche web non installée : {e}"));
    journal::consigner(&etat.dossier, "linux", &bilan);
    tache.finir(resultat.clone());
    resultat.map(|_| etat_du_linux(&etat.dossier))
}

#[tauri::command(async)]
pub fn installer_linux(app: AppHandle, etat: State<'_, Etat>) -> Result<EtatLinux, String> {
    let _seul = LINUX.try_lock().map_err(|_| LINUX_OCCUPE.to_owned())?;
    let tache = taches::commencer(&app, "Linux isolé");
    let resultat = linux::installer(
        &etat.dossier.cache().join("telechargements"),
        &etat.dossier.racine().join("linux"),
        |part, quoi| tache.avancer(Some(part), quoi),
        || tache.annulee(),
    )
    .map(|()| "Linux isolé installé".to_owned());
    let bilan = resultat
        .clone()
        .unwrap_or_else(|e| format!("Linux isolé non installé : {e}"));
    journal::consigner(&etat.dossier, "linux", &bilan);
    tache.finir(resultat.clone());
    web::oublier();
    resultat.map(|_| etat_du_linux(&etat.dossier))
}

#[tauri::command(async)]
pub fn maj_linux(app: AppHandle, etat: State<'_, Etat>) -> Result<String, String> {
    if !linux::installee() {
        return Err("le Linux isolé n'est pas installé".to_owned());
    }
    let _seul = LINUX.try_lock().map_err(|_| LINUX_OCCUPE.to_owned())?;
    let tache = taches::commencer(&app, "Mise à jour du Linux");
    tache.avancer(None, "paquets Debian");
    let resultat = linux::mettre_a_jour();
    let bilan = match &resultat {
        Ok(texte) => texte.clone(),
        Err(e) => format!("mise à jour du Linux ratée : {e}"),
    };
    journal::consigner(&etat.dossier, "linux", &bilan);
    tache.finir(resultat.clone());
    resultat
}

#[tauri::command(async)]
pub fn retirer_linux(etat: State<'_, Etat>) -> Result<EtatLinux, String> {
    let _seul = LINUX.try_lock().map_err(|_| LINUX_OCCUPE.to_owned())?;
    linux::retirer()?;
    web::oublier();
    journal::consigner(&etat.dossier, "linux", "Linux isolé retiré");
    Ok(etat_du_linux(&etat.dossier))
}

#[tauri::command(async)]
pub fn lister_competences(etat: State<'_, Etat>) -> Vec<Competence> {
    competences::lister(&etat.dossier)
}

#[tauri::command(async)]
pub fn activer_competence(
    etat: State<'_, Etat>,
    nom: String,
    active: bool,
) -> Result<Vec<Competence>, String> {
    competences::activer(&etat.dossier, &nom, active)?;
    Ok(competences::lister(&etat.dossier))
}

#[tauri::command(async)]
pub fn enregistrer_competence(
    etat: State<'_, Etat>,
    nom: String,
    description: String,
    corps: String,
    neuve: bool,
) -> Result<Vec<Competence>, String> {
    competences::enregistrer(&etat.dossier, &nom, &description, &corps, neuve)?;
    journal::consigner(&etat.dossier, "competence", "une compétence enregistrée");
    Ok(competences::lister(&etat.dossier))
}

#[tauri::command(async)]
pub fn supprimer_competence(etat: State<'_, Etat>, nom: String) -> Result<Vec<Competence>, String> {
    competences::supprimer(&etat.dossier, &nom)?;
    journal::consigner(
        &etat.dossier,
        "competence",
        "une compétence supprimée, copie gardée",
    );
    Ok(competences::lister(&etat.dossier))
}

/// Lit le fichier désigné dans la fenêtre « Ouvrir », sans l'enregistrer.
#[tauri::command(async)]
pub fn importer_competence(app: AppHandle, chemin: PathBuf) -> Result<Competence, String> {
    if !fichiers::accorde(&app, &chemin) {
        return Err("choisis ce fichier dans la fenêtre « Ouvrir »".to_owned());
    }
    competences::importer(&chemin)
}

/// Un artefact et le fichier que son cadre doit charger.
#[derive(Debug, Serialize)]
pub struct ArtefactMontre {
    #[serde(flatten)]
    artefact: Artefact,
    chemin: String,
}

fn montres(app: &AppHandle, dossier: &Dossier) -> Result<Vec<ArtefactMontre>, String> {
    let liste = artefacts::lister(dossier)?;
    if !liste.is_empty() {
        // Le protocole de fichiers n'ouvre que ce dossier, et rien d'autre.
        app.asset_protocol_scope()
            .allow_directory(artefacts::base(dossier), false)
            .map_err(|e| e.to_string())?;
    }
    Ok(liste
        .into_iter()
        .map(|artefact| ArtefactMontre {
            chemin: artefacts::fichier(dossier, artefact.numero).display().to_string(),
            artefact,
        })
        .collect())
}

#[tauri::command(async)]
pub fn lister_artefacts(app: AppHandle, etat: State<'_, Etat>) -> Result<Vec<ArtefactMontre>, String> {
    montres(&app, &etat.dossier)
}

#[tauri::command(async)]
pub fn source_artefact(etat: State<'_, Etat>, numero: u64) -> Result<String, String> {
    artefacts::source(&etat.dossier, numero)
}

#[tauri::command(async)]
pub fn supprimer_artefact(
    app: AppHandle,
    etat: State<'_, Etat>,
    numero: u64,
) -> Result<Vec<ArtefactMontre>, String> {
    artefacts::supprimer(&etat.dossier, numero)?;
    journal::consigner(&etat.dossier, "artefact", "un artefact supprimé, copie gardée");
    montres(&app, &etat.dossier)
}

/// Un réglage tel que la fiche le montre.
#[derive(Debug, Serialize)]
pub struct ReglageMontre {
    #[serde(flatten)]
    reglage: Reglage,
    /// La valeur qui sert quand le champ reste vide, pour les réponses.
    origine: Option<String>,
}

/// La fiche d'un modèle : ce qui se règle, et ce qui l'est.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglageModele {
    /// Celui qui servira au prochain chargement.
    contexte: u32,
    /// Le plus grand que le fichier du modèle annonce.
    contexte_max: Option<u64>,
    valeurs: Valeurs,
    reglages: Vec<ReglageMontre>,
}

fn origine(base: &Preset, cle: &str) -> Option<String> {
    let valeur = match cle {
        "temperature" => base.temperature.to_string(),
        "top_p" => base.top_p.to_string(),
        "top_k" => base.top_k.to_string(),
        "min_p" => base.min_p.to_string(),
        "presence_penalty" => base.presence_penalty.to_string(),
        "repeat_penalty" => base.repeat_penalty.to_string(),
        "max_tokens" => base.max_tokens.to_string(),
        "reflexion" => if base.reflexion? { "oui" } else { "non" }.to_owned(),
        "seed" => base.graine?.to_string(),
        _ => return None,
    };
    Some(valeur)
}

#[tauri::command(async)]
pub fn lire_reglage_modele(etat: State<'_, Etat>, chemin: String) -> Result<ReglageModele, String> {
    let reglages = modeles::reglages(&etat.dossier)?;
    let modele = inventaire(&etat.dossier)?
        .modeles
        .into_iter()
        .find(|m| m.chemin == chemin)
        .ok_or_else(|| "ce modèle n'est plus là : actualise la liste".to_owned())?;
    // Sans moteur installé, tout le catalogue est montré.
    let connues = moteur_de(&etat.dossier, modele.fork)
        .map(|(_, d)| chargement::options(&d))
        .unwrap_or_default();
    let base = presets::base(&etat.dossier)?;
    let montres = fiche::CATALOGUE
        .iter()
        .filter(|r| !r.au_chargement() || connues.is_empty() || connues.contains(r.cle))
        .filter(|r| modele.vision || r.groupe != "Vision")
        .map(|r| ReglageMontre {
            reglage: *r,
            origine: origine(&base, r.cle),
        })
        .collect();
    Ok(ReglageModele {
        contexte: reglages
            .contexte(&chemin)
            .unwrap_or_else(|| modeles::contexte_d_office(modele.contexte)),
        contexte_max: modele.contexte,
        valeurs: reglages.fiche(&chemin),
        reglages: montres,
    })
}

/// La fiche de ce modèle : les réponses la suivent aussitôt, le chargement au prochain chargement.
#[tauri::command(async)]
pub fn enregistrer_reglage_modele(
    etat: State<'_, Etat>,
    chemin: String,
    contexte: u32,
    valeurs: Valeurs,
) -> Result<(), String> {
    let valeurs = fiche::verifier(&valeurs)?;
    let _verrou = verrou();
    modeles::retenir_contexte(&etat.dossier, &chemin, contexte.clamp(512, 1_048_576))?;
    modeles::retenir_fiche(&etat.dossier, &chemin, valeurs)
}

#[tauri::command(async)]
pub fn enregistrer_instructions(etat: State<'_, Etat>, instructions: String) -> Result<String, String> {
    let _verrou = verrou();
    Ok(presets::ecrire_instructions(&etat.dossier, &instructions)?.instructions)
}

#[tauri::command(async)]
pub fn chercher_modeles(etat: State<'_, Etat>, texte: String) -> Result<Vec<Depot>, String> {
    huggingface::noter_echec(
        &etat.dossier,
        "recherche de modèles ratée",
        decouvrir::chercher(&texte),
    )
}

/// La fiche d'un dépôt, avec la mémoire de la carte pour dire ce qui y tient.
#[derive(Debug, Serialize)]
pub struct FicheMontree {
    #[serde(flatten)]
    fiche: Fiche,
    carte: Option<u64>,
}

#[tauri::command(async)]
pub fn fiche_modele(etat: State<'_, Etat>, depot: String) -> Result<FicheMontree, String> {
    let fiche = decouvrir::fiche(&depot, None);
    Ok(FicheMontree {
        fiche: huggingface::noter_echec(&etat.dossier, "fiche d'un modèle non lue", fiche)?,
        carte: decouvrir::memoire_carte(),
    })
}

/// Un seul téléchargement de modèle à la fois.
static TELECHARGEMENT: Mutex<()> = Mutex::new(());

/// Les tailles et empreintes sont relues chez Hugging Face au même commit : l'interface ne choisit qu'une version.
#[tauri::command(async)]
pub fn telecharger_modele(
    app: AppHandle,
    etat: State<'_, Etat>,
    depot: String,
    commit: String,
    version: String,
    vision: bool,
) -> Result<String, String> {
    let _seul = TELECHARGEMENT
        .try_lock()
        .map_err(|_| "un modèle est déjà en cours de téléchargement".to_owned())?;
    let fiche = decouvrir::fiche(&depot, Some(&commit))?;
    let modeles = Commun::du_profil()?.modeles();
    let jeton = huggingface::jeton(&etat.dossier);
    let tache = taches::commencer(&app, "Téléchargement du modèle");
    let resultat = decouvrir::telecharger_version(
        &modeles,
        &fiche,
        &version,
        vision,
        jeton.as_deref(),
        |part, quoi| tache.avancer(Some(part), quoi),
        || tache.annulee(),
    )
    .map(|dossier| format!("{version} téléchargé dans {}", dossier.display()));
    // Ni le modèle choisi ni son dossier : l'écran les dit.
    let bilan = if resultat.is_ok() {
        "un modèle téléchargé"
    } else {
        "téléchargement d'un modèle raté ou annulé"
    };
    journal::consigner(&etat.dossier, "modele", bilan);
    tache.finir(resultat.clone());
    resultat
}

/// Le compte Hugging Face enregistré : son nom seulement.
#[tauri::command(async)]
pub fn compte_huggingface(etat: State<'_, Etat>) -> Compte {
    huggingface::compte(&etat.dossier)
}

#[tauri::command(async)]
pub fn enregistrer_jeton_huggingface(etat: State<'_, Etat>, jeton: String) -> Result<Compte, String> {
    let compte = huggingface::enregistrer(&etat.dossier, &jeton);
    let compte = huggingface::noter_echec(&etat.dossier, "jeton Hugging Face non enregistré", compte)?;
    journal::consigner(&etat.dossier, "modele", "jeton Hugging Face enregistré");
    Ok(compte)
}

#[tauri::command(async)]
pub fn oublier_jeton_huggingface(etat: State<'_, Etat>) -> Result<(), String> {
    huggingface::oublier(&etat.dossier)?;
    journal::consigner(&etat.dossier, "modele", "jeton Hugging Face retiré");
    Ok(())
}

/// Ouvre dans le navigateur la page d'un dépôt (pour accepter ses conditions), ou sans dépôt la page des jetons.
#[tauri::command(async)]
pub fn ouvrir_huggingface(depot: Option<String>) -> Result<(), String> {
    match depot {
        Some(depot) if decouvrir::depot_valide(&depot) => {
            huggingface::ouvrir_page(&format!("https://huggingface.co/{depot}"))
        }
        Some(_) => Err("dépôt refusé".to_owned()),
        None => huggingface::ouvrir_page(huggingface::PAGE_JETONS),
    }
}

#[tauri::command(async)]
pub fn acces_modele(etat: State<'_, Etat>, depot: String, commit: String) -> Result<Acces, String> {
    let acces = decouvrir::fiche(&depot, Some(&commit))
        .and_then(|fiche| decouvrir::acces(&fiche, huggingface::jeton(&etat.dossier).as_deref()));
    huggingface::noter_echec(&etat.dossier, "accès à un modèle non vérifié", acces)
}

#[tauri::command(async)]
pub fn lire_reglages_agent(etat: State<'_, Etat>) -> ReglagesAgent {
    reglages_agent::lire(&etat.dossier)
}

#[tauri::command(async)]
pub fn enregistrer_reglages_agent(
    etat: State<'_, Etat>,
    reglages: ReglagesAgent,
) -> Result<ReglagesAgent, String> {
    let gardes = reglages_agent::ecrire(&etat.dossier, reglages)?;
    navigateur::permettre(&gardes.exceptions);
    Ok(gardes)
}

/// Le navigateur tel que le panneau le montre.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatNavigateur {
    propose: bool,
    ouvert: bool,
    main_prise: bool,
}

fn etat_du_navigateur(app: &AppHandle, dossier: &Dossier) -> EtatNavigateur {
    EtatNavigateur {
        propose: reglages_agent::lire(dossier).navigateur,
        ouvert: app.get_webview_window(navigateur::FENETRE).is_some(),
        main_prise: navigateur::main_prise(),
    }
}

#[tauri::command(async)]
pub fn etat_navigateur(app: AppHandle, etat: State<'_, Etat>) -> EtatNavigateur {
    etat_du_navigateur(&app, &etat.dossier)
}

/// « Je prends la main » et « Je la rends ».
#[tauri::command(async)]
pub fn main_navigateur(app: AppHandle, etat: State<'_, Etat>, prise: bool) -> EtatNavigateur {
    navigateur::prendre_la_main(prise);
    if prise {
        navigateur::montrer(&app);
    }
    etat_du_navigateur(&app, &etat.dossier)
}

/// Ferme le navigateur et efface son profil : cookies, connexions et historique.
#[tauri::command(async)]
pub fn vider_navigateur(app: AppHandle, etat: State<'_, Etat>) -> Result<(), String> {
    pas_pendant_une_reponse()?;
    navigateur::fermer(&app);
    let profil = etat.dossier.racine().join("navigateur");
    // Le moteur met un instant à lâcher ses fichiers après la fermeture de sa fenêtre.
    for essai in 0..20 {
        match std::fs::remove_dir_all(&profil) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) if essai == 19 => return Err(format!("profil encore utilisé : {e}")),
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    journal::consigner(&etat.dossier, "navigateur", "profil effacé");
    Ok(())
}

/// Retire les « Toujours ici » donnés depuis le lancement.
#[tauri::command]
pub fn oublier_accords() {
    toujours().clear();
    TOUJOURS_SITES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    TOUJOURS_EXTENSIONS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    TOUJOURS_WEB
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

#[tauri::command]
pub fn repondre_question(numero: u64, reponse: String) {
    if let Some((demande, envoyer)) = accord().as_ref()
        && demande.numero == numero
    {
        let reponse: String = reponse.trim().chars().take(2_000).collect();
        // La boucle a pu s'arrêter entre-temps : il n'y a alors plus personne à prévenir.
        let _ = envoyer.send(Retour::Texte(reponse));
    }
}

#[tauri::command(async)]
pub fn supprimer_conversation(etat: State<'_, Etat>, id: u64) -> Result<Vec<Conversation>, String> {
    pas_pendant_la_reponse_de(id)?;
    let liste = {
        let _verrou = verrou();
        conversations::supprimer(&etat.dossier, id)?
    };
    toujours().remove(&id);
    terminal::fermer(id);
    arriere_plan::fermer(id);
    journal::consigner(
        &etat.dossier,
        "conversation",
        "conversation supprimée, copie gardée",
    );
    std::thread::spawn(move || linux::effacer(id));
    Ok(liste)
}

#[tauri::command(async)]
pub fn lister_sections(etat: State<'_, Etat>) -> Result<Vec<String>, String> {
    let _verrou = verrou();
    conversations::sections(&etat.dossier)
}

/// Rend la liste des sections à jour ; les conversations sont à relire.
#[tauri::command(async)]
pub fn changer_section(etat: State<'_, Etat>, changement: ChangementSection) -> Result<Vec<String>, String> {
    let _verrou = verrou();
    conversations::changer_section(&etat.dossier, changement)?;
    conversations::sections(&etat.dossier)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: Role) -> Message {
        Message {
            role,
            contenu: "x".to_owned(),
            reflexion: None,
            date: 1,
            appels: Vec::new(),
            pieces: Vec::new(),
            coupee: false,
        }
    }

    #[test]
    fn une_conversation_vide_ou_deja_resumee_ne_se_resume_pas() {
        assert!(fil_a_resumer(&[]).is_err());
        assert!(fil_a_resumer(&[message(Role::Assistant)]).is_err());
        assert!(fil_a_resumer(&[message(Role::User), message(Role::Resume)]).is_err());
    }

    #[test]
    fn une_conversation_avec_une_demande_se_resume() {
        assert!(fil_a_resumer(&[message(Role::User)]).is_ok());
        assert!(fil_a_resumer(&[message(Role::User), message(Role::Assistant)]).is_ok());
    }
}
