//! Les commandes de la voix premium, et le gestionnaire qui garde le travailleur tant qu'on lit.
//!
//! Le texte lu n'est écrit nulle part : ni sur le disque, ni au journal. Le journal ne dit que le nombre de caractères
//! d'une phrase et le temps que le calcul a pris.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use aria_coeur::carte_graphique::{self, Declaration};
use aria_coeur::commun::Commun;
use aria_coeur::fenetre::{Etat, taches};
use aria_coeur::journal;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::client::{TEXTE_MAX, Travailleur};
use super::installation::{self, dossier_modele, dossier_moteur, verifier_moteur};
use super::{VOIX, VOIX_D_OFFICE};
use crate::moteurs::APPLI;
use crate::voix::commandes::{delai_d_inactivite, regler_moteur_de_lecture};
use crate::voix::modele;

/// Le travailleur en marche, s'il y en a un, quand il a servi pour la dernière fois, et la mémoire vidéo déclarée.
struct Gestionnaire {
    travailleur: Option<Travailleur>,
    declaration: Option<Declaration>,
    dernier_usage: Option<Instant>,
}

impl Gestionnaire {
    /// Arrête le travailleur et rend la mémoire vidéo, déclarée au dossier commun, aux autres applis.
    fn lacher(&mut self) {
        self.travailleur = None;
        self.declaration = None;
    }
}

fn gestionnaire() -> &'static Mutex<Gestionnaire> {
    static G: OnceLock<Mutex<Gestionnaire>> = OnceLock::new();
    G.get_or_init(|| {
        // Un fil surveille l'inactivité : il rend la mémoire vidéo quand on ne lit plus.
        thread::spawn(surveiller);
        Mutex::new(Gestionnaire {
            travailleur: None,
            declaration: None,
            dernier_usage: None,
        })
    })
}

fn surveiller() {
    loop {
        thread::sleep(Duration::from_secs(15));
        let delai = *delai_d_inactivite()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut g = gestionnaire().lock().unwrap_or_else(PoisonError::into_inner);
        let inactif = g.dernier_usage.is_some_and(|t| t.elapsed() >= delai);
        // Un travailleur mort (plantage de Python, carte retirée) est retiré aussi : le prochain appui en démarre un autre.
        let mort = g.travailleur.as_mut().is_some_and(|t| !t.vivant());
        if (inactif || mort) && g.travailleur.is_some() {
            g.lacher();
        }
    }
}

/// Démarre le travailleur s'il ne tourne pas, et rend le temps de chargement (0 s'il tournait déjà).
fn demarrer(g: &mut Gestionnaire, commun: &Commun) -> Result<u64, String> {
    if let Some(t) = g.travailleur.as_mut()
        && t.vivant()
    {
        g.dernier_usage = Some(Instant::now());
        return Ok(0);
    }
    g.lacher();
    let moteur = dossier_moteur(commun).ok_or_else(|| "la voix premium n'est pas installée".to_owned())?;
    verifier_moteur(&moteur)
        .map_err(|e| format!("le moteur de la voix n'est plus celui qu'Atrium a posé ({e})"))?;
    let travailleur = Travailleur::demarrer(&moteur, &dossier_modele(commun))?;
    let ms = travailleur.chargement_ms;
    // La carte est partagée avec les autres applis Aria : on déclare ce que la voix y occupe.
    g.declaration = carte_graphique::declarer(commun, APPLI, travailleur.vram_mo.max(1)).ok();
    g.travailleur = Some(travailleur);
    g.dernier_usage = Some(Instant::now());
    Ok(ms)
}

/// Ce que la page « Voix » et le fil des réponses ont besoin de savoir.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatPremium {
    pub installation: installation::Etat,
    /// La voix est chargée sur la carte en ce moment.
    pub chargee: bool,
    /// Les voix que la voix premium propose, et celle d'office.
    pub voix: Vec<&'static str>,
    pub voix_d_office: &'static str,
}

fn etat_premium() -> Result<EtatPremium, String> {
    let commun = Commun::du_profil()?;
    // Pendant un chargement ou une phrase, le verrou est pris : la page ne l'attend pas, elle dit « chargée ».
    let chargee = match gestionnaire().try_lock() {
        Ok(g) => g.travailleur.is_some(),
        Err(std::sync::TryLockError::WouldBlock) => true,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().travailleur.is_some(),
    };
    Ok(EtatPremium {
        installation: installation::etat(&commun)?,
        chargee,
        voix: VOIX.to_vec(),
        voix_d_office: VOIX_D_OFFICE,
    })
}

#[tauri::command(async)]
pub fn etat_voix_premium() -> Result<EtatPremium, String> {
    etat_premium()
}

/// Une installation ou un retrait de la voix premium à la fois.
static OPERATION: Mutex<()> = Mutex::new(());

/// Télécharge Python, ses bibliothèques et le modèle, puis les pose. Sur le clic « Installer » seulement.
#[tauri::command(async)]
pub fn installer_voix_premium(app: AppHandle, etat: State<'_, Etat>) -> Result<String, String> {
    let _seule = modele::seul(&OPERATION)?;
    let commun = Commun::du_profil()?;
    let telechargements = etat.dossier.cache().join("telechargements").join("voix-premium");
    let tache = taches::commencer(&app, "Voix premium");
    // Un envoi par centième suffit à la barre de progression.
    let dernier = Mutex::new((u64::MAX, String::new()));
    let resultat = installation::installer(
        &commun,
        &telechargements,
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
    journal::consigner(&etat.dossier, "voix", &bilan);
    tache.finir(resultat.clone());
    resultat
}

/// Retire la voix premium (le moteur et le modèle) : la lecture redevient celle de Windows.
#[tauri::command(async)]
pub fn retirer_voix_premium(etat: State<'_, Etat>) -> Result<EtatPremium, String> {
    let _seule = modele::seul(&OPERATION)?;
    gestionnaire()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .lacher();
    let commun = Commun::du_profil()?;
    installation::desinstaller(&commun)?;
    regler_moteur_de_lecture(&etat.dossier, "windows")?;
    journal::consigner(&etat.dossier, "voix", "voix premium retirée");
    etat_premium()
}

/// Charge la voix sur la carte maintenant : l'interface l'appelle à l'appui sur « Lire », pour que le chargement (de 3
/// à 10 s) se fasse avant la première phrase. Rend le temps de chargement en millisecondes (0 s'il était chargée).
#[tauri::command(async)]
pub fn preparer_voix_premium(etat: State<'_, Etat>) -> Result<u64, String> {
    let commun = Commun::du_profil()?;
    let mut g = gestionnaire().lock().unwrap_or_else(PoisonError::into_inner);
    let ms = demarrer(&mut g, &commun).inspect_err(|e| {
        journal::consigner(&etat.dossier, "voix", &format!("échec de la voix premium : {e}"))
    })?;
    if ms > 0 {
        let vram = g.travailleur.as_ref().map_or(0, |t| t.vram_mo);
        journal::consigner(
            &etat.dossier,
            "voix",
            &format!("voix premium chargée en {ms} ms ({vram} Mo de mémoire vidéo)"),
        );
    }
    Ok(ms)
}

/// Décharge la voix tout de suite : la mémoire vidéo revient.
#[tauri::command(async)]
pub fn liberer_voix_premium() {
    gestionnaire()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .lacher();
}

/// Le son d'une phrase : le corps de la réponse est la fréquence (4 octets, petit-boutiste) puis les échantillons 16 bits
/// petit-boutistes, un canal. La phrase n'est ni gardée ni journalisée.
#[tauri::command(async)]
pub fn dire_premium(
    etat: State<'_, Etat>,
    texte: String,
    voix: String,
) -> Result<tauri::ipc::Response, String> {
    if texte.trim().is_empty() || texte.chars().count() > TEXTE_MAX {
        return Err("phrase vide ou trop longue".to_owned());
    }
    let commun = Commun::du_profil()?;
    if !installation::etat(&commun)?.installee {
        return Err("la voix premium n'est pas installée : « Réglages », onglet « Voix »".to_owned());
    }
    let debut = Instant::now();
    let mut g = gestionnaire().lock().unwrap_or_else(PoisonError::into_inner);
    demarrer(&mut g, &commun)?;
    let travailleur = g
        .travailleur
        .as_mut()
        .ok_or_else(|| "le travailleur de la voix est arrêté".to_owned())?;
    let son = travailleur.dire(&texte, &voix);
    g.dernier_usage = Some(Instant::now());
    drop(g);
    match &son {
        Ok(_) => journal::consigner(
            &etat.dossier,
            "voix",
            &format!(
                "phrase de {} caractères dite en {} ms",
                texte.chars().count(),
                debut.elapsed().as_millis()
            ),
        ),
        Err(e) => journal::consigner(&etat.dossier, "voix", &format!("échec de la voix premium : {e}")),
    }
    let son = son?;
    let mut corps = Vec::with_capacity(4 + son.pcm.len());
    corps.extend_from_slice(&son.taux.to_le_bytes());
    corps.extend_from_slice(&son.pcm);
    Ok(tauri::ipc::Response::new(corps))
}
