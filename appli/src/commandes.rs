//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.
//!
//! Aucun titre de conversation ne va au journal : le diagnostic à coller dans un signalement de bug le reprend.

use std::collections::BTreeMap;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aria_coeur::Dossier;
use aria_coeur::commun::Commun;
use aria_coeur::fenetre::{Etat, fichiers, taches};
use aria_coeur::journal;
use aria_coeur::moteurs as socle;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};

use crate::chargement;
use crate::conversations::{self, Changement, Conversation};
use crate::discussion::{self, Morceau};
use crate::messages::{self, Message, Role};
use crate::modeles::{self, Modele, Source, deplacement};
use crate::moteurs::publication::{self, LLAMA, MOTEURS, Moteur, PRISM, Publication};
use crate::moteurs::{self, EtatMoteur};
use crate::presets::{self, Preset};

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
    let sources = modeles::sources(dossier, &commun.modeles(), profil.as_ref(), reglages.dossiers());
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

/// Le modèle chargé ou en train de l'être.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleCharge {
    chemin: String,
    nom: String,
    moteur: String,
    contexte: u32,
    pret: bool,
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
pub fn decharger_modele(etat: State<'_, Etat>) {
    let mut garde = actif();
    if garde.1.is_some() {
        vider(&mut garde.1);
        journal::consigner(&etat.dossier, "modele", "modèle déchargé");
    }
}

/// Charge un modèle de l'inventaire avec le moteur qu'il lui faut, et attend qu'il réponde.
#[tauri::command(async)]
pub fn charger_modele(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: String,
    contexte: u32,
) -> Result<ModeleCharge, String> {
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
    let installees = socle::versions(&Commun::du_profil()?, moteur.id);
    let choix = moteurs::lire_choix(&etat.dossier)?;
    let version = moteurs::en_service(&installees, &choix.ecartees(moteur))
        .ok_or_else(|| format!("installe d'abord le moteur {} (onglet « Moteurs »)", moteur.nom))?;
    let (_, dossier_moteur) = socle::choisir(
        &Commun::du_profil()?,
        moteur.id,
        aria_coeur::moteurs::Plage {
            minimum: version,
            maximum: (version.0, version.1, version.2 + 1),
        },
    )
    .ok_or_else(|| "le moteur installé est introuvable".to_owned())?;
    // 0 : le contexte retenu pour ce modèle, sinon 8 192. Un choix explicite est retenu pour la prochaine fois.
    let contexte = if contexte == 0 {
        modele.contexte_choisi.unwrap_or(8192)
    } else {
        let _verrou = verrou();
        modeles::retenir_contexte(&etat.dossier, &modele.chemin, contexte)?;
        contexte
    }
    .clamp(512, 1_048_576);
    let demande = chargement::Demande {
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
    };
    let cle = chargement::nouvelle_cle()?;
    let numero = {
        let mut garde = actif();
        vider(&mut garde.1);
        let enfant = chargement::lancer(&demande, &cle)?;
        garde.0 += 1;
        let numero = garde.0;
        garde.1 = Some(Actif {
            numero,
            enfant,
            modele: en_cours.clone(),
            cle: cle.clone(),
        });
        numero
    };
    let tache = taches::commencer(&app, "Chargement du modèle");
    tache.avancer(None, &en_cours.nom);
    let resultat = attendre(numero, &demande, || tache.annulee());
    let bilan = match &resultat {
        Ok(charge) => format!("modèle chargé avec {}", charge.moteur),
        Err(e) => format!("chargement raté : {e}"),
    };
    journal::consigner(&etat.dossier, "modele", &bilan);
    tache.finir(resultat.as_ref().map(|_| bilan.clone()).map_err(Clone::clone));
    resultat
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
            return Err("chargement interrompu".to_owned());
        };
        if annulee() {
            vider(&mut garde.1);
            return Err("chargement annulé".to_owned());
        }
        if !matches!(a.enfant.try_wait(), Ok(None)) {
            garde.1 = None;
            return Err(chargement::raison(&demande.journal));
        }
        if repond {
            a.modele.pret = true;
            return Ok(a.modele.clone());
        }
    }
}

/// Une seule réponse à la fois ; « Arrêter » lève le second drapeau.
static REPOND: AtomicBool = AtomicBool::new(false);
static ARRET: AtomicBool = AtomicBool::new(false);

#[tauri::command(async)]
pub fn lire_messages(etat: State<'_, Etat>, id: u64) -> Result<Vec<Message>, String> {
    let _verrou = verrou();
    messages::lire(&etat.dossier, id)
}

#[tauri::command]
pub fn arreter_reponse() {
    ARRET.store(true, Ordering::SeqCst);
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

/// Envoie le fil au modèle chargé, transmet la réponse au fil de l'eau et l'enregistre, même interrompue. Rend le fil
/// complet.
#[tauri::command(async)]
pub fn envoyer_message(
    etat: State<'_, Etat>,
    id: u64,
    texte: String,
    preset: String,
    envoi: Envoi,
    canal: Channel<Morceau>,
) -> Result<Vec<Message>, String> {
    let preset = presets::lire(&etat.dossier)?
        .presets
        .into_iter()
        .find(|p| p.id == preset)
        .ok_or_else(|| "preset inconnu".to_owned())?;
    if envoi != Envoi::Regenerer && texte.trim().is_empty() {
        return Err("écris ta demande d'abord".to_owned());
    }
    // Un moteur arrêté a rendu son port : un autre programme pourrait l'avoir pris, et recevrait la demande et la clé.
    let charge = etat_modele().is_some_and(|m| m.pret);
    let cle = actif()
        .1
        .as_ref()
        .filter(|_| charge)
        .map(|a| a.cle.clone())
        .ok_or_else(|| {
            "aucun modèle n'est chargé : charge-le (ou recharge-le s'il s'est arrêté)".to_owned()
        })?;
    if REPOND.swap(true, Ordering::SeqCst) {
        return Err("une réponse est déjà en cours".to_owned());
    }
    ARRET.store(false, Ordering::SeqCst);
    let resultat = repondre_et_garder(&etat.dossier, id, texte, envoi, &preset, &cle, &canal);
    REPOND.store(false, Ordering::SeqCst);
    resultat
}

/// Le fil à envoyer au modèle, enregistré quand il porte une demande nouvelle ou corrigée.
fn preparer(dossier: &Dossier, id: u64, texte: String, envoi: Envoi) -> Result<Vec<Message>, String> {
    let _verrou = verrou();
    if envoi == Envoi::Regenerer {
        let fil = messages::sans_derniere_reponse(messages::lire(dossier, id)?);
        if fil.is_empty() {
            return Err("il n'y a pas encore de demande à reprendre".to_owned());
        }
        return Ok(fil);
    }
    if envoi == Envoi::Corriger {
        let fil = messages::sans_dernier_echange(messages::lire(dossier, id)?);
        messages::reecrire(dossier, id, fil)?;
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
        },
    )
}

fn repondre_et_garder(
    dossier: &Dossier,
    id: u64,
    texte: String,
    envoi: Envoi,
    preset: &Preset,
    cle: &str,
    canal: &Channel<Morceau>,
) -> Result<Vec<Message>, String> {
    let mut fil = preparer(dossier, id, texte, envoi)?;
    let (mut contenu, mut reflexion) = (String::new(), String::new());
    let resultat = discussion::repondre(cle, &discussion::demande(&fil, preset), |morceau| {
        if let Some(morceau) = morceau {
            match &morceau {
                Morceau::Texte { texte } => contenu.push_str(texte),
                Morceau::Reflexion { texte } => reflexion.push_str(texte),
                Morceau::Contexte { .. } => {}
            }
            // Une page fermée ne reçoit plus rien : la réponse continue et sera relue du disque.
            let _ = canal.send(morceau);
        }
        !ARRET.load(Ordering::SeqCst)
    });
    let _verrou = verrou();
    if contenu.is_empty() && reflexion.is_empty() {
        // Rien n'est arrivé : en régénérant, l'ancienne réponse reste.
        let garde = messages::lire(dossier, id)?;
        return resultat.map(|()| garde);
    }
    fil.push(Message {
        role: Role::Assistant,
        contenu,
        reflexion: (!reflexion.is_empty()).then_some(reflexion),
        date: maintenant(),
    });
    if envoi == Envoi::Regenerer {
        messages::reecrire(dossier, id, fil.clone())?;
    } else {
        messages::remplacer(dossier, id, fil.clone())?;
    }
    resultat.map(|()| fil)
}

#[tauri::command(async)]
pub fn lire_presets(etat: State<'_, Etat>) -> Result<presets::Presets, String> {
    presets::lire(&etat.dossier)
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
        let nom = format!("{} {}", moteur.nom, publication::afficher(moteur, version));
        match socle::effacer(&commun, "Aria-Pilote", moteur.id, version, false) {
            Ok(()) => journal::consigner(&etat.dossier, "moteur", &format!("{nom} retiré")),
            Err(e) => restes.push(format!("{nom} : {e}")),
        }
    }
    etat_des_moteurs(&etat.dossier, restes)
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
    let _commun = commun.verrouiller("Aria-Pilote")?;
    let bilan = deplacement::deplacer(&etat.dossier.racine().join("models"), &commun.modeles());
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
    let texte = phrases.join(" ; ");
    journal::consigner(&etat.dossier, "modele", &texte);
    Ok(texte)
}
