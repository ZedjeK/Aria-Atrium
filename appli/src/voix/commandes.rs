//! Les commandes de la dictée, et le gestionnaire qui garde le travailleur tant qu'on dicte.
//!
//! Le son ne va nulle part ailleurs qu'au travailleur : il n'est écrit ni sur le disque, ni au journal, et le texte
//! non plus. Le journal ne dit que le nombre de secondes de parole et le temps que le calcul a pris.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use aria_coeur::Dossier;
use aria_coeur::commun::Commun;
use aria_coeur::fenetre::{Etat, taches};
use aria_coeur::journal;
use serde::{Deserialize, Serialize};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};

use super::client::Travailleur;
use super::decoupage;
use super::installation::{self, dossier_modele};
use super::modele;
use super::{FILS_PAR_DEFAUT, MODELE_NOM, TAUX};
use crate::fichier_reglages;

/// Une dictée dure au plus cinq minutes : au-delà, l'interface la coupe, et ceci le refuse.
const ECHANTILLONS_DICTEE_MAX: usize = 5 * 60 * TAUX as usize;

/// Les choix de l'utilisateur sur la voix, dans `voix.json` : la dictée et la lecture des réponses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reglages {
    /// Montrer le bouton de dictée dans la saisie (une fois la dictée installée).
    pub actif: bool,
    /// Décharger le modèle (0,7 Go de mémoire) après ce temps sans dicter.
    pub decharger_apres_minutes: u32,
    /// Montrer le bouton « Lire » sur les réponses du modèle.
    pub lecture_active: bool,
    /// La vitesse de lecture : 1 est la vitesse normale de la voix, de 0,5 à 2.
    pub vitesse_lecture: f32,
    /// Le nom de la voix de Windows choisie ; vide : la première voix française du poste.
    pub voix_lecture: String,
    /// Qui lit les réponses : `windows` (la voix du poste) ou `ming` (la voix premium, une fois installée).
    pub moteur_lecture: String,
    /// La voix intégrée de Ming choisie, parmi celles que la voix premium propose.
    pub voix_ming: String,
}

impl Default for Reglages {
    fn default() -> Self {
        Self {
            actif: true,
            decharger_apres_minutes: 5,
            lecture_active: true,
            vitesse_lecture: 1.0,
            voix_lecture: String::new(),
            moteur_lecture: "windows".to_owned(),
            voix_ming: super::premium::VOIX_D_OFFICE.to_owned(),
        }
    }
}

/// Le plus long nom de voix gardé : celui d'une voix de Windows tient en une centaine de caractères.
const VOIX_NOM_MAX: usize = 120;

/// Un nom de voix venu de l'interface : sans blanc autour, sans caractère de commande, pas plus long que
/// [`VOIX_NOM_MAX`] ; sinon il est ignoré, et la voix redevient celle d'office.
fn nom_de_voix(nom: &str) -> String {
    let nom = nom.trim();
    if nom.chars().count() > VOIX_NOM_MAX || nom.chars().any(char::is_control) {
        String::new()
    } else {
        nom.to_owned()
    }
}

impl Reglages {
    fn borne(mut self) -> Self {
        self.decharger_apres_minutes = self.decharger_apres_minutes.clamp(1, 60);
        self.vitesse_lecture = if self.vitesse_lecture.is_finite() {
            self.vitesse_lecture.clamp(0.5, 2.0)
        } else {
            1.0
        };
        self.voix_lecture = nom_de_voix(&self.voix_lecture);
        if !matches!(self.moteur_lecture.as_str(), "windows" | "ming") {
            self.moteur_lecture = "windows".to_owned();
        }
        self.voix_ming = super::premium::voix_permise(&self.voix_ming).to_owned();
        self
    }

    fn delai(&self) -> Duration {
        Duration::from_secs(u64::from(self.decharger_apres_minutes.clamp(1, 60)) * 60)
    }
}

const FICHIER: &str = "voix.json";

pub fn lire_reglages(dossier: &Dossier) -> Reglages {
    fichier_reglages::lire::<Reglages>(dossier, FICHIER).borne()
}

fn ecrire_reglages(dossier: &Dossier, reglages: Reglages) -> Result<Reglages, String> {
    let reglages = reglages.borne();
    fichier_reglages::ecrire(dossier, FICHIER, &reglages)?;
    Ok(reglages)
}

/// Le travailleur en marche, s'il y en a un, et quand il a servi pour la dernière fois.
struct Gestionnaire {
    travailleur: Option<Travailleur>,
    dernier_usage: Option<Instant>,
}

fn gestionnaire() -> &'static Mutex<Gestionnaire> {
    static G: OnceLock<Mutex<Gestionnaire>> = OnceLock::new();
    G.get_or_init(|| {
        // Un fil surveille l'inactivité : il rend la mémoire du modèle quand on ne dicte plus.
        thread::spawn(surveiller);
        Mutex::new(Gestionnaire {
            travailleur: None,
            dernier_usage: None,
        })
    })
}

/// Le délai d'inactivité courant : mis à jour par `regler_voix`, lu par le fil de surveillance.
pub(in crate::voix) fn delai_d_inactivite() -> &'static Mutex<Duration> {
    static D: OnceLock<Mutex<Duration>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(Reglages::default().delai()))
}

fn surveiller() {
    loop {
        thread::sleep(Duration::from_secs(15));
        let delai = *delai_d_inactivite()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut g = gestionnaire().lock().unwrap_or_else(PoisonError::into_inner);
        let inactif = g.dernier_usage.is_some_and(|t| t.elapsed() >= delai);
        // Un travailleur mort (plantage du moteur) est retiré aussi : le prochain appui en démarre un autre.
        let mort = g.travailleur.as_mut().is_some_and(|t| !t.vivant());
        if (inactif || mort) && g.travailleur.is_some() {
            g.travailleur = None;
        }
    }
}

/// Démarre le travailleur s'il ne tourne pas, et rend le temps de chargement (0 s'il tournait déjà).
fn demarrer(g: &mut Gestionnaire) -> Result<u64, String> {
    if let Some(t) = g.travailleur.as_mut()
        && t.vivant()
    {
        g.dernier_usage = Some(Instant::now());
        return Ok(0);
    }
    g.travailleur = None;
    let travailleur = Travailleur::demarrer(FILS_PAR_DEFAUT)?;
    let ms = travailleur.chargement_ms;
    g.travailleur = Some(travailleur);
    g.dernier_usage = Some(Instant::now());
    Ok(ms)
}

/// La dictée est-elle utilisable ? (installée, et le bouton n'est pas coupé.)
fn verifier_utilisable(dossier: &Dossier) -> Result<(), String> {
    let commun = Commun::du_profil()?;
    if !installation::etat(&commun).installee {
        return Err("la dictée n'est pas installée : « Réglages », onglet « Voix »".to_owned());
    }
    if !lire_reglages(dossier).actif {
        return Err("la dictée est coupée dans « Réglages », onglet « Voix »".to_owned());
    }
    Ok(())
}

/// Ce que la page « Voix » et le bouton de la saisie ont besoin de savoir.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatVoix {
    pub installation: installation::Etat,
    pub actif: bool,
    pub decharger_apres_minutes: u32,
    /// Le modèle est chargé en mémoire en ce moment.
    pub chargee: bool,
    pub modele: &'static str,
    /// Montrer le bouton « Lire » sur les réponses.
    pub lecture_active: bool,
    pub vitesse_lecture: f32,
    /// Le nom de la voix de Windows choisie ; vide : celle d'office.
    pub voix_lecture: String,
    /// Qui lit les réponses : `windows` ou `ming`.
    pub moteur_lecture: String,
    /// La voix intégrée de Ming choisie.
    pub voix_ming: String,
}

fn etat_voix_de(dossier: &Dossier) -> Result<EtatVoix, String> {
    let commun = Commun::du_profil()?;
    let reglages = lire_reglages(dossier);
    // Pendant un chargement ou un calcul, le verrou est pris : la page ne l'attend pas, elle dit « chargé ».
    let chargee = match gestionnaire().try_lock() {
        Ok(g) => g.travailleur.is_some(),
        Err(std::sync::TryLockError::WouldBlock) => true,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().travailleur.is_some(),
    };
    Ok(EtatVoix {
        installation: installation::etat(&commun),
        actif: reglages.actif,
        decharger_apres_minutes: reglages.decharger_apres_minutes,
        chargee,
        modele: MODELE_NOM,
        lecture_active: reglages.lecture_active,
        vitesse_lecture: reglages.vitesse_lecture,
        voix_lecture: reglages.voix_lecture,
        moteur_lecture: reglages.moteur_lecture,
        voix_ming: reglages.voix_ming,
    })
}

#[tauri::command(async)]
pub fn etat_voix(etat: State<'_, Etat>) -> Result<EtatVoix, String> {
    *delai_d_inactivite()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = lire_reglages(&etat.dossier).delai();
    etat_voix_de(&etat.dossier)
}

/// Une installation ou un retrait de la dictée à la fois.
static OPERATION: Mutex<()> = Mutex::new(());

/// Télécharge le moteur puis le modèle, avec progression et annulation. Sur le clic « Installer » seulement.
#[tauri::command(async)]
pub fn installer_voix(app: AppHandle, etat: State<'_, Etat>) -> Result<String, String> {
    let _seule = modele::seul(&OPERATION)?;
    let commun = Commun::du_profil()?;
    let telechargements = etat.dossier.cache().join("telechargements");
    let tache = taches::commencer(&app, "Dictée");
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

/// Retire le modèle (sur demande) : le travailleur est arrêté d'abord, il tient les fichiers ouverts.
#[tauri::command(async)]
pub fn retirer_voix(etat: State<'_, Etat>) -> Result<EtatVoix, String> {
    let _seule = modele::seul(&OPERATION)?;
    gestionnaire()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .travailleur = None;
    let commun = Commun::du_profil()?;
    installation::desinstaller(&commun)?;
    journal::consigner(&etat.dossier, "voix", "modèle de dictée retiré");
    etat_voix_de(&etat.dossier)
}

#[tauri::command(async)]
pub fn regler_voix(
    etat: State<'_, Etat>,
    actif: bool,
    decharger_apres_minutes: u32,
) -> Result<EtatVoix, String> {
    let reglages = ecrire_reglages(
        &etat.dossier,
        Reglages {
            actif,
            decharger_apres_minutes,
            ..lire_reglages(&etat.dossier)
        },
    )?;
    *delai_d_inactivite()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = reglages.delai();
    if !reglages.actif {
        gestionnaire()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .travailleur = None;
    }
    etat_voix_de(&etat.dossier)
}

/// Règle la lecture à voix haute : le bouton « Lire », la vitesse, la voix de Windows, qui lit (`windows` ou `ming`) et
/// la voix de Ming. Rien n'est téléchargé ni lancé. Les valeurs hors bornes sont ramenées dans les bornes ; un moteur
/// inconnu redevient `windows`, une voix de Ming inconnue redevient celle d'office.
#[tauri::command(async)]
pub fn regler_lecture(
    etat: State<'_, Etat>,
    active: bool,
    vitesse: f32,
    voix: String,
    moteur: String,
    voix_ming: String,
) -> Result<EtatVoix, String> {
    ecrire_reglages(
        &etat.dossier,
        Reglages {
            lecture_active: active,
            vitesse_lecture: vitesse,
            voix_lecture: voix,
            moteur_lecture: moteur,
            voix_ming,
            ..lire_reglages(&etat.dossier)
        },
    )?;
    etat_voix_de(&etat.dossier)
}

/// Change qui lit les réponses, sans toucher au reste (la voix premium retirée remet `windows`).
pub(in crate::voix) fn regler_moteur_de_lecture(dossier: &Dossier, moteur: &str) -> Result<(), String> {
    ecrire_reglages(
        dossier,
        Reglages {
            moteur_lecture: moteur.to_owned(),
            ..lire_reglages(dossier)
        },
    )
    .map(|_| ())
}

/// Charge le modèle maintenant : l'interface l'appelle à l'appui sur le micro, pour que le chargement (3 à 5 s)
/// se fasse pendant que l'utilisateur parle. Rend le temps de chargement en millisecondes (0 s'il était chargé).
#[tauri::command(async)]
pub fn preparer_dictee(etat: State<'_, Etat>) -> Result<u64, String> {
    verifier_utilisable(&etat.dossier)?;
    let mut g = gestionnaire().lock().unwrap_or_else(PoisonError::into_inner);
    let ms = demarrer(&mut g)
        .inspect_err(|e| journal::consigner(&etat.dossier, "voix", &format!("échec : {e}")))?;
    if ms > 0 {
        journal::consigner(
            &etat.dossier,
            "voix",
            &format!("modèle de dictée chargé en {ms} ms"),
        );
        drop(g);
        // Une version d'avant l'a installé sans le dire au registre commun. La dictée marche sans : l'échec se note.
        if let Err(e) = Commun::du_profil().and_then(|c| modele::declarer_s_il_manque(&c, MODELE_NOM)) {
            journal::consigner(
                &etat.dossier,
                "voix",
                &format!("modèle de dictée non déclaré : {e}"),
            );
        }
    }
    Ok(ms)
}

/// Décharge le modèle tout de suite.
#[tauri::command(async)]
pub fn liberer_dictee() {
    gestionnaire()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .travailleur = None;
}

/// Le texte d'un enregistrement : le corps de la requête est le son brut, des `f32` petit-boutistes, 16 kHz, un canal
/// (ce que l'interface capte). On le découpe aux silences, on remonte un son très faible, et le travailleur rend le
/// texte de chaque morceau. Un son sans parole rend un texte vide.
#[tauri::command(async)]
pub fn transcrire_dictee(etat: State<'_, Etat>, requete: Request<'_>) -> Result<String, String> {
    verifier_utilisable(&etat.dossier)?;
    let InvokeBody::Raw(octets) = requete.body() else {
        return Err("le son doit arriver brut".to_owned());
    };
    let son = decoder(octets)?;
    let secondes = son.len() as f32 / TAUX as f32;
    let debut = Instant::now();
    let mut g = gestionnaire().lock().unwrap_or_else(PoisonError::into_inner);
    demarrer(&mut g)?;
    let travailleur = g
        .travailleur
        .as_mut()
        .ok_or_else(|| "le travailleur de dictée est arrêté".to_owned())?;
    let texte = texte_du_son(&son, |morceau| travailleur.transcrire(morceau));
    g.dernier_usage = Some(Instant::now());
    drop(g);
    // Le journal ne dit ni ce qui a été dit ni le texte : seulement la durée du son et celle du calcul.
    match &texte {
        Ok(_) => journal::consigner(
            &etat.dossier,
            "voix",
            &format!(
                "dictée de {secondes:.1} s transcrite en {} ms",
                debut.elapsed().as_millis()
            ),
        ),
        Err(e) => journal::consigner(&etat.dossier, "voix", &format!("échec : {e}")),
    }
    texte
}

/// Des `f32` petit-boutistes. Un nombre qui n'en est pas un, ou hors de -1 à 1, est ramené à un son valide.
fn decoder(octets: &[u8]) -> Result<Vec<f32>, String> {
    if !octets.len().is_multiple_of(4) {
        return Err("son illisible".to_owned());
    }
    if octets.len() / 4 > ECHANTILLONS_DICTEE_MAX {
        return Err("la dictée dépasse cinq minutes".to_owned());
    }
    Ok(super::echantillons_depuis(octets))
}

/// Découpe, normalise et transcrit : `transcrire` reçoit chaque morceau (au plus 18 s). Les textes se joignent par une
/// espace.
fn texte_du_son(
    son: &[f32],
    mut transcrire: impl FnMut(&[f32]) -> Result<String, String>,
) -> Result<String, String> {
    let mut textes = Vec::new();
    for morceau in decoupage::decouper(son) {
        let mut copie = son[morceau].to_vec();
        decoupage::normaliser(&mut copie);
        let texte = transcrire(&copie)?;
        if !texte.trim().is_empty() {
            textes.push(texte.trim().to_owned());
        }
    }
    Ok(textes.join(" "))
}

/// Pour les tests et le journal : où est rangé le modèle.
#[allow(dead_code)]
pub fn emplacement_du_modele() -> Result<std::path::PathBuf, String> {
    Ok(dossier_modele(&Commun::du_profil()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn son_de(secondes: f32, amplitude: f32) -> Vec<f32> {
        (0..(secondes * TAUX as f32) as usize)
            .map(|i| amplitude * (2.0 * std::f32::consts::PI * 200.0 * i as f32 / TAUX as f32).sin())
            .collect()
    }

    #[test]
    fn les_reglages_restent_dans_leurs_bornes() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert_eq!(lire_reglages(&dossier), Reglages::default());
        let garde = ecrire_reglages(
            &dossier,
            Reglages {
                actif: false,
                decharger_apres_minutes: 9999,
                ..Reglages::default()
            },
        )
        .unwrap();
        assert_eq!((garde.actif, garde.decharger_apres_minutes), (false, 60));
        assert_eq!(lire_reglages(&dossier), garde);
        assert_eq!(garde.delai(), Duration::from_secs(3600));
        let zero = Reglages {
            decharger_apres_minutes: 0,
            ..Reglages::default()
        };
        assert_eq!(zero.borne().decharger_apres_minutes, 1);
    }

    #[test]
    fn la_lecture_est_montree_d_office_a_vitesse_normale_avec_la_voix_d_office() {
        let defaut = Reglages::default();
        assert!(defaut.lecture_active);
        assert_eq!(defaut.vitesse_lecture, 1.0);
        assert_eq!(defaut.voix_lecture, "");
    }

    #[test]
    fn le_moteur_de_lecture_et_la_voix_de_ming_restent_parmi_ceux_qu_on_connait() {
        let lu = |moteur: &str, voix: &str| {
            Reglages {
                moteur_lecture: moteur.to_owned(),
                voix_ming: voix.to_owned(),
                ..Reglages::default()
            }
            .borne()
        };
        assert_eq!(Reglages::default().moteur_lecture, "windows");
        assert_eq!(Reglages::default().voix_ming, "UK_Charlotte");
        assert_eq!(lu("ming", "US_Emma").moteur_lecture, "ming");
        assert_eq!(lu("ming", "US_Emma").voix_ming, "US_Emma");
        assert_eq!(lu("pirate", "x").moteur_lecture, "windows");
        assert_eq!(lu("MING", "UK_Charlotte;calc").moteur_lecture, "windows");
        assert_eq!(lu("ming", "UK_Charlotte;calc").voix_ming, "UK_Charlotte");
        assert_eq!(lu("", "").voix_ming, "UK_Charlotte");
    }

    #[test]
    fn la_vitesse_de_lecture_reste_entre_une_demi_fois_et_deux_fois() {
        let vitesse = |v: f32| {
            Reglages {
                vitesse_lecture: v,
                ..Reglages::default()
            }
            .borne()
            .vitesse_lecture
        };
        assert_eq!(vitesse(1.25), 1.25);
        assert_eq!(vitesse(0.0), 0.5);
        assert_eq!(vitesse(-3.0), 0.5);
        assert_eq!(vitesse(50.0), 2.0);
        assert_eq!(vitesse(f32::NAN), 1.0);
        assert_eq!(vitesse(f32::INFINITY), 1.0);
    }

    #[test]
    fn un_nom_de_voix_trop_long_ou_avec_un_caractere_de_commande_est_ignore() {
        assert_eq!(
            nom_de_voix("  Microsoft Hortense - French (France) "),
            "Microsoft Hortense - French (France)"
        );
        assert_eq!(
            nom_de_voix(&"x".repeat(VOIX_NOM_MAX)).chars().count(),
            VOIX_NOM_MAX
        );
        assert_eq!(nom_de_voix(&"x".repeat(VOIX_NOM_MAX + 1)), "");
        assert_eq!(nom_de_voix("Voix\u{0}piégée"), "");
        assert_eq!(nom_de_voix("Voix\nsur deux lignes"), "");
        assert_eq!(nom_de_voix("Voix\u{1b}[31m"), "");
        // Les accents et les caractères non latins d'un nom de voix sont permis.
        assert_eq!(
            nom_de_voix("Microsoft Hélène – 日本語"),
            "Microsoft Hélène – 日本語"
        );
    }

    #[test]
    fn regler_la_lecture_garde_les_reglages_de_la_dictee_et_inversement() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        ecrire_reglages(
            &dossier,
            Reglages {
                actif: false,
                decharger_apres_minutes: 12,
                ..Reglages::default()
            },
        )
        .unwrap();
        // Ce que fait `regler_lecture`.
        let apres = ecrire_reglages(
            &dossier,
            Reglages {
                lecture_active: false,
                vitesse_lecture: 1.5,
                voix_lecture: "Microsoft Paul".to_owned(),
                ..lire_reglages(&dossier)
            },
        )
        .unwrap();
        assert!(!apres.actif);
        assert_eq!(apres.decharger_apres_minutes, 12);
        assert!(!apres.lecture_active);
        assert_eq!(
            (apres.vitesse_lecture, apres.voix_lecture.as_str()),
            (1.5, "Microsoft Paul")
        );
        // Ce que fait `regler_voix` : la lecture reste.
        let encore = ecrire_reglages(
            &dossier,
            Reglages {
                actif: true,
                decharger_apres_minutes: 3,
                ..lire_reglages(&dossier)
            },
        )
        .unwrap();
        assert!(encore.actif && !encore.lecture_active);
        assert_eq!(
            (encore.vitesse_lecture, encore.voix_lecture.as_str()),
            (1.5, "Microsoft Paul")
        );
    }

    #[test]
    fn un_voix_json_de_l_essai_13_sans_la_lecture_se_lit_avec_les_valeurs_d_office() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        std::fs::write(
            dossier.racine().join(FICHIER),
            r#"{ "actif": false, "dechargerApresMinutes": 7 }"#,
        )
        .unwrap();
        let lu = lire_reglages(&dossier);
        assert!(!lu.actif);
        assert_eq!(lu.decharger_apres_minutes, 7);
        assert!(lu.lecture_active);
        assert_eq!((lu.vitesse_lecture, lu.voix_lecture.as_str()), (1.0, ""));
    }

    #[test]
    fn un_champ_du_mauvais_type_reprend_sa_valeur_d_office_sans_effacer_les_autres() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        std::fs::write(
            dossier.racine().join(FICHIER),
            r#"{ "actif": false, "vitesseLecture": "vite", "voixLecture": "Microsoft Paul" }"#,
        )
        .unwrap();
        let lu = lire_reglages(&dossier);
        assert!(!lu.actif);
        assert_eq!(
            (lu.vitesse_lecture, lu.voix_lecture.as_str()),
            (1.0, "Microsoft Paul")
        );
    }

    #[test]
    fn un_fichier_de_reglages_abime_redonne_les_valeurs_d_office() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        std::fs::write(dossier.racine().join(FICHIER), "pas du json").unwrap();
        assert_eq!(lire_reglages(&dossier), Reglages::default());
    }

    #[test]
    fn le_son_brut_se_lit_et_se_borne() {
        let mut octets = Vec::new();
        for x in [0.5_f32, f32::NAN, 9.0, -9.0] {
            octets.extend_from_slice(&x.to_le_bytes());
        }
        assert_eq!(decoder(&octets).unwrap(), vec![0.5, 0.0, 1.0, -1.0]);
        assert!(decoder(&[1, 2, 3]).is_err());
        assert!(decoder(&vec![0u8; (ECHANTILLONS_DICTEE_MAX + 1) * 4]).is_err());
    }

    #[test]
    fn un_son_sans_parole_rend_un_texte_vide_sans_appeler_le_moteur() {
        let mut appels = 0;
        let texte = texte_du_son(&vec![0.0; 16_000 * 3], |_| {
            appels += 1;
            Ok("x".to_owned())
        })
        .unwrap();
        assert_eq!((texte.as_str(), appels), ("", 0));
    }

    #[test]
    fn les_morceaux_se_joignent_par_une_espace_et_chaque_morceau_est_borne() {
        // 3 phrases de 10 s séparées d'une seconde de silence : plusieurs morceaux, aucun de plus de 18 s.
        let mut son = son_de(10.0, 0.3);
        son.extend(vec![0.0; TAUX as usize]);
        son.extend(son_de(10.0, 0.3));
        son.extend(vec![0.0; TAUX as usize]);
        son.extend(son_de(10.0, 0.3));
        let mut numero = 0;
        let texte = texte_du_son(&son, |morceau| {
            assert!(morceau.len() <= 18 * TAUX as usize + 480);
            numero += 1;
            Ok(format!("  Phrase {numero}. "))
        })
        .unwrap();
        assert!(texte.starts_with("Phrase 1. Phrase 2."), "{texte}");
        assert!(!texte.contains("  "));
    }

    #[test]
    fn une_erreur_du_moteur_remonte_sans_rien_inventer() {
        let son = son_de(2.0, 0.3);
        let e = texte_du_son(&son, |_| Err("raté".to_owned())).unwrap_err();
        assert_eq!(e, "raté");
    }

    #[test]
    fn un_son_faible_est_remonte_avant_le_moteur() {
        let son = son_de(2.0, 0.05);
        let mut crete = 0.0_f32;
        texte_du_son(&son, |m| {
            crete = m.iter().fold(0.0_f32, |a, x| a.max(x.abs()));
            Ok(String::new())
        })
        .unwrap();
        assert!(crete > 0.4, "crête {crete}");
    }

    /// Le chemin complet de la parole au texte, avec le vrai travailleur : le client de l'appli, le découpage, le vrai
    /// modèle. À lancer à la main dans le bac (voir docs de l'essai) avec `ARIA_ESSAI_EXE` (l'exe à lancer en
    /// `--voix`) et `ARIA_ESSAI_WAV` (un wav 16 kHz, 16 bits, un canal, en-tête de 44 octets). Il ne tourne pas en CI.
    #[test]
    #[ignore = "demande le vrai exe, les vraies DLL, le modèle et un son : joué à la main dans le bac"]
    fn de_la_parole_au_texte_avec_le_vrai_travailleur() {
        let exe = std::env::var("ARIA_ESSAI_EXE").unwrap();
        let wav = std::env::var("ARIA_ESSAI_WAV").unwrap();
        let octets = std::fs::read(wav).unwrap();
        let son: Vec<f32> = octets[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
            .collect();
        let debut = Instant::now();
        let mut travailleur =
            Travailleur::demarrer_avec(std::path::Path::new(&exe), FILS_PAR_DEFAUT).unwrap();
        println!(
            "CHARGEMENT: {} ms (demandé) {} ms (attendu en tout)",
            travailleur.chargement_ms,
            debut.elapsed().as_millis()
        );
        for passage in 1..=2 {
            let calcul = Instant::now();
            let mut morceaux = 0;
            let texte = texte_du_son(&son, |m| {
                morceaux += 1;
                travailleur.transcrire(m)
            })
            .unwrap();
            println!(
                "PASSAGE {passage}: {:.1} s de son, {morceaux} morceau(x), {} ms\nTEXTE: {texte}",
                son.len() as f32 / TAUX as f32,
                calcul.elapsed().as_millis()
            );
            assert!(!texte.is_empty());
        }
        assert!(travailleur.vivant());
    }
}
