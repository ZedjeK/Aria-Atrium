//! Installer la voix premium : le Python embarqué officiel, 50 roues (wheels) de PyPI et de PyTorch, et le modèle de
//! Ming (Hugging Face), le tout à des adresses figées, taille et SHA-256 vérifiés avant usage par le module
//! « téléchargement vérifié » du socle. Environ 5,2 Go, sur le clic de l'utilisateur seulement.
//!
//! Rien ne passe par `pip` ni par un script d'installation : les roues sont des archives zip, et on en extrait les
//! fichiers soi-même, chemin par chemin ([`destination`]). Une roue ne peut rien écrire hors du dossier des
//! bibliothèques, ni poser un fichier `.pth` (qui s'exécuterait au démarrage de Python), ni `sitecustomize.py`.
//!
//! Le moteur vit sous `moteurs\ming-tts\1.0.0\` du dossier commun et le modèle sous `modeles\voix\ming-3.0-tts-0.5b\`
//! (décision 0009), posés comme les autres : une version par dossier, essai avant de garder, registre d'usage.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use aria_coeur::carte_graphique;
use aria_coeur::commun::Commun;
use aria_coeur::moteurs::{self as socle, Issue, Plage};
use aria_coeur::telechargement::{Attendu, telecharger, verifier};
use serde::Serialize;

use super::code::FICHIERS;
use super::{Epingles, Fichier, MODELE_NOM, MOTEUR_ID, MOTEUR_VERSION, epingles};
use crate::moteurs::APPLI;

/// Seule la version exacte de l'ensemble est acceptée.
pub const PLAGE_MOTEUR: Plage = Plage {
    minimum: MOTEUR_VERSION,
    maximum: (1, 1, 0),
};

/// Le contenu de `python310._pth` : Python ne cherche que dans son dossier, les bibliothèques et le code (jamais
/// dans le dossier de l'utilisateur ni dans `PYTHONPATH`), et lit `site` pour que les bibliothèques se trouvent.
pub const PTH: &str = "python310.zip\r\n.\r\nLib\\site-packages\r\n..\\code\r\nimport site\r\n";

/// Au-delà de cette taille décompressée, ce qu'on extrait n'est pas ce qu'on croit (les roues pèsent 4,7 Go).
const EXTRAIT_MAX: u64 = 8 * 1024 * 1024 * 1024;
/// Ce que l'installation écrit en plus de ce qu'elle télécharge : les roues extraites (4,7 Go) et un peu de marge.
const EXTRAIT_PREVU: u64 = 5 * 1024 * 1024 * 1024;
/// Le pilote NVIDIA minimal pour CUDA 12.4 sous Windows.
const PILOTE_MIN: f64 = 551.61;
/// La mémoire vidéo minimale de la carte : 3 Go pour la voix, et de quoi laisser le modèle de discussion.
const MEMOIRE_MIN_MO: u64 = 6000;
/// L'essai de l'installation : Python charge PyTorch (de 9 s à une minute si un antivirus regarde chaque fichier).
const DELAI_ESSAI: Duration = Duration::from_secs(240);

/// La carte graphique NVIDIA que PyTorch utilisera.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Carte {
    pub nom: String,
    pub memoire_mo: u64,
    pub pilote: String,
}

/// Ce que la page « Voix » montre de la voix premium.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    pub installee: bool,
    pub moteur_present: bool,
    pub modele_present: bool,
    /// Ce qui reste à télécharger, en octets.
    pub a_telecharger: u64,
    /// Ce que l'installation occupe sur le disque, en octets (le moteur décompressé et le modèle).
    pub sur_le_disque: u64,
    pub carte: Option<Carte>,
    /// Pourquoi cette carte ne convient pas, ou pourquoi on n'en voit pas : dit avant tout téléchargement.
    pub carte_refus: Option<String>,
    /// Les autres applis Aria qui occupent la mémoire vidéo en ce moment.
    pub autres_applis: Vec<String>,
}

/// Lit la sortie de `nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader,nounits`.
pub fn lire_carte(sortie: &str) -> Option<Carte> {
    let ligne = sortie.lines().find(|l| !l.trim().is_empty())?;
    let champs: Vec<&str> = ligne.split(',').map(str::trim).collect();
    let [nom, memoire, pilote] = champs.as_slice() else {
        return None;
    };
    if nom.is_empty() || nom.chars().any(char::is_control) {
        return None;
    }
    Some(Carte {
        nom: (*nom).to_owned(),
        memoire_mo: memoire.parse().ok()?,
        pilote: (*pilote).to_owned(),
    })
}

/// La carte convient-elle ? Le pilote d'abord (sans lui, PyTorch ne voit rien), puis la mémoire.
///
/// # Errors
/// Le message dit quoi faire.
pub fn verifier_carte(carte: &Carte) -> Result<(), String> {
    let pilote: f64 = carte.pilote.parse().unwrap_or(0.0);
    if pilote < PILOTE_MIN {
        return Err(format!(
            "le pilote NVIDIA ({}) est trop ancien : il faut au moins la version {PILOTE_MIN}",
            carte.pilote
        ));
    }
    if carte.memoire_mo < MEMOIRE_MIN_MO {
        return Err(format!(
            "la carte {} n'a que {} Mo de mémoire vidéo : il en faut au moins {MEMOIRE_MIN_MO}",
            carte.nom, carte.memoire_mo
        ));
    }
    Ok(())
}

/// `nvidia-smi.exe`, installé avec le pilote NVIDIA : on l'appelle par son chemin complet, jamais par `PATH`.
#[cfg(windows)]
fn nvidia_smi() -> Option<PathBuf> {
    let racine = std::env::var_os("SystemRoot")?;
    [
        PathBuf::from(&racine).join("System32").join("nvidia-smi.exe"),
        PathBuf::from(std::env::var_os("ProgramFiles")?)
            .join("NVIDIA Corporation")
            .join("NVSMI")
            .join("nvidia-smi.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

#[cfg(not(windows))]
fn nvidia_smi() -> Option<PathBuf> {
    None
}

/// Les variables que `nvidia-smi` reçoit. Sans `ProgramFiles` ou `ProgramW6432`, il échoue (« Failed to initialize
/// NVML ») : il y cherche le pilote. Rien d'autre ne passe.
const VARIABLES_NVIDIA_SMI: [&str; 5] = [
    "SystemRoot",
    "windir",
    "SystemDrive",
    "ProgramFiles",
    "ProgramW6432",
];

/// La commande qui interroge la carte, avec son environnement réduit à [`VARIABLES_NVIDIA_SMI`].
fn commande_nvidia_smi(exe: PathBuf) -> std::process::Command {
    let mut commande = std::process::Command::new(exe);
    commande
        .args([
            "--query-gpu=name,memory.total,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .env_clear()
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    for nom in VARIABLES_NVIDIA_SMI {
        if let Some(valeur) = std::env::var_os(nom) {
            commande.env(nom, valeur);
        }
    }
    commande
}

/// La carte NVIDIA du poste, d'après `nvidia-smi` ; rien si le pilote n'est pas là.
pub fn carte_nvidia() -> Option<Carte> {
    let exe = nvidia_smi()?;
    let mut commande = commande_nvidia_smi(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        commande.creation_flags(0x0800_0000);
    }
    let sortie = commande.output().ok()?;
    if !sortie.status.success() {
        return None;
    }
    lire_carte(&String::from_utf8_lossy(&sortie.stdout))
}

/// Le dossier du modèle : `modeles\voix\ming-3.0-tts-0.5b\`.
pub fn dossier_modele(commun: &Commun) -> PathBuf {
    commun.modeles().join("voix").join(MODELE_NOM)
}

/// Le dossier du moteur, s'il est installé dans la plage acceptée.
pub fn dossier_moteur(commun: &Commun) -> Option<PathBuf> {
    socle::choisir(commun, MOTEUR_ID, PLAGE_MOTEUR).map(|(_, dossier)| dossier)
}

fn taille_du(fichier: &Path) -> Option<u64> {
    fs::metadata(fichier)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
}

fn attendu(fichier: &Fichier) -> Attendu {
    Attendu {
        adresse: fichier.adresse.clone(),
        taille: fichier.taille,
        sha256: fichier.sha256.clone(),
    }
}

/// Le moteur est-il là, tel qu'on l'a posé : Python, le fichier `._pth` exact, et le code identique à celui de l'exe ?
/// Les roues ne se relisent pas (4,7 Go) : leur empreinte a été contrôlée au téléchargement. Elle ne protège pas après
/// coup d'un programme lancé sous le même compte (décision 0009).
///
/// # Errors
/// Ce qui manque ou a changé.
pub fn verifier_moteur(dossier: &Path) -> Result<(), String> {
    if !dossier.join("python").join("python.exe").is_file() {
        return Err("python.exe manque".to_owned());
    }
    if !dossier
        .join("python")
        .join("Lib")
        .join("site-packages")
        .join("torch")
        .join("__init__.py")
        .is_file()
    {
        return Err("PyTorch manque".to_owned());
    }
    let pth = fs::read_to_string(dossier.join("python").join("python310._pth"))
        .map_err(|e| format!("python310._pth illisible : {e}"))?;
    if pth != PTH {
        return Err("python310._pth n'est pas celui qu'Atrium a posé".to_owned());
    }
    for (chemin, contenu) in FICHIERS {
        let fichier = dossier.join("code").join(chemin);
        let lu = fs::read(&fichier).map_err(|_| format!("{chemin} manque"))?;
        if lu != *contenu {
            return Err(format!("{chemin} n'est pas celui qu'Atrium a posé"));
        }
    }
    Ok(())
}

/// Remet le code de l'exe dans un moteur dont seul le code a changé (une version d'Atrium qui corrige le travailleur) :
/// Python, PyTorch et le `._pth` sont ceux qu'on a posés, rien ne se retélécharge. Rend `vrai` si le code a été réécrit.
fn reparer_code_du(dossier: &Path) -> bool {
    let python = dossier.join("python");
    let structure_ok = python.join("python.exe").is_file()
        && python
            .join("Lib")
            .join("site-packages")
            .join("torch")
            .join("__init__.py")
            .is_file()
        && fs::read_to_string(python.join("python310._pth")).is_ok_and(|p| p == PTH);
    structure_ok
        && verifier_moteur(dossier).is_err()
        && ecrire_code(dossier).is_ok()
        && verifier_moteur(dossier).is_ok()
}

/// Ce qui est installé, sans lire les gros fichiers : une présence aux bonnes tailles, et le moteur tel qu'on l'a posé.
pub fn etat(commun: &Commun) -> Result<Etat, String> {
    let e = epingles()?;
    if let Some(dossier) = dossier_moteur(commun)
        && verifier_moteur(&dossier).is_err()
        && let Ok(_verrou) = commun.verrouiller(APPLI)
    {
        reparer_code_du(&dossier);
    }
    let dossier = dossier_modele(commun);
    let modele_present = e
        .modele
        .fichiers
        .iter()
        .all(|f| taille_du(&dossier.join(&f.nom)) == Some(f.taille));
    let moteur_present = dossier_moteur(commun).is_some_and(|d| verifier_moteur(&d).is_ok());
    let mut a_telecharger = 0;
    if !moteur_present {
        a_telecharger += e.taille_moteur();
    }
    if !modele_present {
        a_telecharger += e.taille_modele();
    }
    let carte = carte_nvidia();
    let carte_refus = match &carte {
        None => Some(
            "Cette voix demande une carte graphique NVIDIA et son pilote : nvidia-smi est introuvable."
                .to_owned(),
        ),
        Some(c) => verifier_carte(c).err(),
    };
    Ok(Etat {
        installee: moteur_present && modele_present,
        moteur_present,
        modele_present,
        a_telecharger,
        sur_le_disque: EXTRAIT_PREVU + e.taille_modele(),
        carte,
        carte_refus,
        autres_applis: carte_graphique::autres(commun, APPLI)
            .into_iter()
            .map(|o| o.appli)
            .collect(),
    })
}

/// Où va une entrée d'une archive zip, relativement au dossier d'arrivée ; `None` : on ne la pose pas.
///
/// Dans une roue (`roue` vrai), `<paquet>.data\purelib\…` et `platlib\…` se posent à la racine des bibliothèques, le
/// reste de `.data` (scripts, en-têtes, données) est laissé. Jamais : un chemin absolu, un `..`, un `\`, un `:`, un
/// nom réservé de Windows, un fichier `.pth` (il s'exécute au démarrage de Python : ignoré), ni `sitecustomize.py`
/// ou `usercustomize.py` à la racine (refusés : une roue qui en pose un n'est pas celle qu'on croit).
///
/// # Errors
/// Un chemin dangereux.
pub fn destination(nom: &str, roue: bool) -> Result<Option<PathBuf>, String> {
    let refus = |raison: &str| Err(format!("« {nom} » refusé dans l'archive : {raison}"));
    if nom.ends_with('/') {
        return Ok(None);
    }
    if nom.contains('\\') || nom.contains(':') || nom.starts_with('/') {
        return refus("séparateur ou lecteur");
    }
    let mut morceaux: Vec<&str> = nom.split('/').collect();
    if morceaux.iter().any(|m| {
        m.is_empty() || *m == "." || *m == ".." || m.chars().any(char::is_control) || m.ends_with(['.', ' '])
    }) {
        return refus("nom de morceau interdit");
    }
    if morceaux.iter().any(|m| nom_reserve(m)) {
        return refus("nom réservé de Windows");
    }
    if roue && morceaux.first().is_some_and(|m| m.ends_with(".data")) {
        // `<paquet>.data/<genre>/<reste>`
        let reste: Option<Vec<&str>> = match morceaux.as_slice() {
            [_, "purelib" | "platlib", reste @ ..] if !reste.is_empty() => Some(reste.to_vec()),
            _ => None,
        };
        match reste {
            Some(reste) => morceaux = reste,
            None => return Ok(None),
        }
    }
    let dernier = morceaux.last().copied().unwrap_or("");
    if dernier.to_ascii_lowercase().ends_with(".pth") {
        return Ok(None);
    }
    if morceaux.len() == 1
        && matches!(
            dernier.to_ascii_lowercase().as_str(),
            "sitecustomize.py" | "usercustomize.py"
        )
    {
        return refus("ce fichier s'exécuterait au démarrage de Python");
    }
    let chemin: PathBuf = morceaux.iter().collect();
    // Dernière garde : rien d'autre que des noms simples.
    if chemin.components().any(|c| !matches!(c, Component::Normal(_))) {
        return refus("chemin non simple");
    }
    Ok(Some(chemin))
}

/// Les noms que Windows réserve (`CON`, `NUL`, `COM1`…), avec ou sans extension.
fn nom_reserve(morceau: &str) -> bool {
    let radical = morceau.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(radical.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (radical.len() == 4
            && (radical.starts_with("COM") || radical.starts_with("LPT"))
            && radical
                .as_bytes()
                .get(3)
                .is_some_and(|c| (b'1'..=b'9').contains(c)))
}

/// Extrait une archive zip dans `vers`, chemin par chemin. `budget` est ce qui reste d'octets à écrire pour l'ensemble
/// des archives : il baisse de la taille de chaque fichier, et ce qu'un fichier écrit vraiment est comparé à ce que
/// l'archive annonce.
///
/// # Errors
/// L'archive ne se lit pas, contient un chemin dangereux ou un lien, dépasse le budget, ou ment sur une taille.
pub fn extraire(archive: &Path, vers: &Path, roue: bool, budget: &mut u64) -> Result<(), String> {
    let nom = archive
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let erreur = |e: &dyn std::fmt::Display| format!("{nom} : {e}");
    let mut zip =
        zip::ZipArchive::new(File::open(archive).map_err(|e| erreur(&e))?).map_err(|e| erreur(&e))?;
    for i in 0..zip.len() {
        let mut entree = zip.by_index(i).map_err(|e| erreur(&e))?;
        if entree.is_dir() {
            continue;
        }
        let nom_entree = entree.name().map_err(|e| erreur(&e))?.into_owned();
        // 0o120000 : un lien symbolique, qui pourrait pointer hors du dossier.
        if entree.unix_mode().is_some_and(|m| m & 0o170_000 == 0o120_000) {
            return Err(erreur(&format!("« {nom_entree} » est un lien")));
        }
        let Some(relatif) = destination(&nom_entree, roue).map_err(|e| erreur(&e))? else {
            continue;
        };
        let taille = entree.size();
        *budget = budget
            .checked_sub(taille)
            .ok_or_else(|| erreur(&"l'archive écrit plus que prévu"))?;
        let cible = vers.join(&relatif);
        if let Some(parent) = cible.parent() {
            fs::create_dir_all(parent).map_err(|e| erreur(&e))?;
        }
        let mut sortie = File::create(&cible).map_err(|e| erreur(&e))?;
        let ecrit = io::copy(
            &mut Read::take(&mut entree, taille.saturating_add(1)),
            &mut sortie,
        )
        .map_err(|e| erreur(&e))?;
        if ecrit != taille {
            return Err(erreur(&format!("« {nom_entree} » n'a pas la taille annoncée")));
        }
    }
    Ok(())
}

/// Écrit le code embarqué dans `<racine>\code\` : celui de Ming et le travailleur.
fn ecrire_code(racine: &Path) -> Result<(), String> {
    for (chemin, contenu) in FICHIERS {
        let Some(relatif) = destination(chemin, false)? else {
            continue;
        };
        let cible = racine.join("code").join(relatif);
        if let Some(parent) = cible.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{} : {e}", parent.display()))?;
        }
        fs::write(&cible, contenu).map_err(|e| format!("{} : {e}", cible.display()))?;
    }
    Ok(())
}

/// Le moteur dans `travail` : Python extrait, les roues extraites dans ses bibliothèques, le code, le `._pth`.
fn poser_moteur(e: &Epingles, telechargements: &Path, travail: &Path) -> Result<(), String> {
    let python = travail.join("python");
    let mut budget = EXTRAIT_MAX;
    extraire(&telechargements.join(&e.python.nom), &python, false, &mut budget)?;
    let bibliotheques = python.join("Lib").join("site-packages");
    fs::create_dir_all(&bibliotheques).map_err(|e| format!("{} : {e}", bibliotheques.display()))?;
    for roue in &e.roues {
        extraire(
            &telechargements.join(&roue.nom),
            &bibliotheques,
            true,
            &mut budget,
        )?;
    }
    ecrire_code(travail)?;
    fs::write(python.join("python310._pth"), PTH).map_err(|e| format!("python310._pth : {e}"))
}

/// L'essai d'une installation : Python lance `worker.py --sonde`, et PyTorch doit voir la carte NVIDIA.
fn essayer(dossier: &Path) -> Result<(), String> {
    verifier_moteur(dossier)?;
    let sortie = super::client::sonde(dossier, DELAI_ESSAI)?;
    if sortie.get("cuda").and_then(serde_json::Value::as_bool) != Some(true) {
        return Err("PyTorch ne voit pas la carte NVIDIA (pilote trop ancien ?)".to_owned());
    }
    Ok(())
}

/// Installe le moteur puis le modèle. `avancer` reçoit la part faite (de 0 à 1) et ce qui se passe ; `annulee` est
/// lue entre deux morceaux, et une annulation garde les fichiers partiels pour une reprise.
///
/// # Errors
/// Carte refusée, pas assez de place, téléchargement refusé, annulé ou différent de ce qui est attendu, extraction
/// refusée, essai raté.
pub fn installer(
    commun: &Commun,
    telechargements: &Path,
    avancer: impl Fn(f64, &str),
    annulee: impl Fn() -> bool,
) -> Result<String, String> {
    let e = epingles()?;
    let avant = etat(commun)?;
    if let Some(refus) = &avant.carte_refus {
        return Err(refus.clone());
    }
    let total = avant.a_telecharger.max(1);
    if crate::decouvrir::place_libre(commun.racine()).is_some_and(|libre| {
        libre
            < avant
                .a_telecharger
                .saturating_add(EXTRAIT_PREVU)
                .saturating_add(crate::decouvrir::MARGE)
    }) {
        return Err("pas assez de place sur le disque (environ 10 Go, 2 Go de marge compris)".to_owned());
    }
    let mut deja = 0u64;

    if !avant.moteur_present {
        fs::create_dir_all(telechargements).map_err(|e| format!("{} : {e}", telechargements.display()))?;
        let a_prendre: Vec<&Fichier> = std::iter::once(&e.python).chain(e.roues.iter()).collect();
        // Tout se télécharge avant de prendre le verrou du dossier commun : il ne se tient que le temps d'extraire.
        for fichier in &a_prendre {
            let cible = telechargements.join(&fichier.nom);
            let voulu = attendu(fichier);
            if cible.exists() && verifier(&cible, &voulu).is_ok() {
                deja += fichier.taille;
                avancer(deja as f64 / total as f64, "fichier déjà téléchargé");
                continue;
            }
            let _ = fs::remove_file(&cible);
            let depart = deja;
            telecharger(
                &voulu,
                &cible,
                |recu, _| {
                    avancer(
                        (depart + recu) as f64 / total as f64,
                        "Python et ses bibliothèques",
                    )
                },
                &annulee,
            )?;
            deja += fichier.taille;
        }
        avancer(deja as f64 / total as f64, "installation du moteur");
        let issue = socle::mettre_a_jour(
            commun,
            APPLI,
            MOTEUR_ID,
            PLAGE_MOTEUR,
            MOTEUR_VERSION,
            |travail| poser_moteur(e, telechargements, travail),
            essayer,
        )?;
        match issue {
            Issue::Installee(_) | Issue::DejaLa(_) => {
                socle::declarer_moteur(commun, APPLI, MOTEUR_ID, MOTEUR_VERSION)?
            }
            Issue::HorsPlage => return Err("version du moteur non validée par Atrium".to_owned()),
            Issue::EssaiRate(raison) => {
                return Err(format!("le moteur de la voix ne passe pas l'essai ({raison})"));
            }
        }
        // Les archives ont servi : leur place (2,5 Go) est rendue.
        for fichier in &a_prendre {
            let _ = fs::remove_file(telechargements.join(&fichier.nom));
        }
    } else if let Some(dossier) = dossier_moteur(commun) {
        verifier_moteur(&dossier)?;
    }

    if !avant.modele_present {
        let dossier = dossier_modele(commun);
        fs::create_dir_all(&dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
        let _verrou = commun.verrouiller(APPLI)?;
        for fichier in &e.modele.fichiers {
            let cible = dossier.join(&fichier.nom);
            let voulu = attendu(fichier);
            if cible.exists() {
                avancer(deja as f64 / total as f64, "vérification d'un fichier déjà là");
                verifier(&cible, &voulu)
                    .map_err(|_| format!("un fichier différent porte déjà ce nom : {}", cible.display()))?;
            } else {
                let depart = deja;
                telecharger(
                    &voulu,
                    &cible,
                    |recu, _| avancer((depart + recu) as f64 / total as f64, "modèle de la voix"),
                    &annulee,
                )?;
            }
            deja += fichier.taille;
        }
        socle::declarer_modele(commun, APPLI, MODELE_NOM)?;
    }
    avancer(1.0, "terminé");
    Ok("voix premium installée".to_owned())
}

/// Retire la voix premium : le modèle et le moteur (le Python et ses bibliothèques). Ils se retéléchargent.
///
/// # Errors
/// Un dossier ne s'efface pas.
pub fn desinstaller(commun: &Commun) -> Result<(), String> {
    let modele = dossier_modele(commun);
    if modele.exists() {
        let _verrou = commun.verrouiller(APPLI)?;
        fs::remove_dir_all(&modele).map_err(|e| format!("{} : {e}", modele.display()))?;
    }
    if dossier_moteur(commun).is_some() {
        // Aucune autre appli ne s'en sert : `confirme` n'a pas à passer par une question de plus.
        socle::effacer(commun, APPLI, MOTEUR_ID, MOTEUR_VERSION, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    fn roue_de(entrees: &[(&str, &[u8])], vers: &Path) {
        let mut z = zip::ZipWriter::new(File::create(vers).unwrap());
        for (nom, contenu) in entrees {
            z.start_file(*nom, SimpleFileOptions::default()).unwrap();
            z.write_all(contenu).unwrap();
        }
        z.finish().unwrap();
    }

    fn lire(dossier: &Path, relatif: &str) -> Option<String> {
        fs::read_to_string(dossier.join(relatif)).ok()
    }

    #[test]
    fn une_roue_ordinaire_se_pose_a_la_racine_des_bibliotheques() {
        let temp = tempfile::tempdir().unwrap();
        let roue = temp.path().join("a-1.0-py3-none-any.whl");
        roue_de(
            &[
                ("pkg/__init__.py", b"x = 1"),
                ("pkg/sous/mod.py", b"y = 2"),
                ("pkg-1.0.dist-info/METADATA", b"Name: pkg"),
            ],
            &roue,
        );
        let vers = temp.path().join("sp");
        let mut budget = 1 << 20;
        extraire(&roue, &vers, true, &mut budget).unwrap();
        assert_eq!(lire(&vers, "pkg/__init__.py").as_deref(), Some("x = 1"));
        assert_eq!(lire(&vers, "pkg/sous/mod.py").as_deref(), Some("y = 2"));
        assert!(vers.join("pkg-1.0.dist-info").join("METADATA").is_file());
        assert_eq!(budget, (1 << 20) - 5 - 5 - 9);
    }

    #[test]
    fn le_data_purelib_et_platlib_se_posent_et_le_reste_est_laisse() {
        let temp = tempfile::tempdir().unwrap();
        let roue = temp.path().join("b.whl");
        roue_de(
            &[
                ("b-1.data/purelib/b_pure.py", b"1"),
                ("b-1.data/platlib/b_plat.py", b"2"),
                ("b-1.data/scripts/outil.exe", b"3"),
                ("b-1.data/data/share/doc.txt", b"4"),
                ("b-1.data/purelib", b"pas un dossier"),
            ],
            &roue,
        );
        let vers = temp.path().join("sp");
        extraire(&roue, &vers, true, &mut (1 << 20)).unwrap();
        assert_eq!(lire(&vers, "b_pure.py").as_deref(), Some("1"));
        assert_eq!(lire(&vers, "b_plat.py").as_deref(), Some("2"));
        assert!(!vers.join("outil.exe").exists() && !vers.join("doc.txt").exists());
        assert!(!vers.join("b-1.data").exists());
    }

    #[test]
    fn un_chemin_qui_sort_du_dossier_est_refuse() {
        for mauvais in [
            "../evil.py",
            "pkg/../../evil.py",
            "/absolu.py",
            "C:/windows/evil.dll",
            "pkg\\..\\evil.py",
            "pkg/./x.py",
            "pkg//x.py",
            "pkg/nul.txt",
            "COM1",
            "pkg/flux:cache",
            "pkg/espace ",
            "pkg/point.",
        ] {
            let r = destination(mauvais, true);
            assert!(r.is_err(), "{mauvais} aurait dû être refusé, rendu : {r:?}");
        }
    }

    #[test]
    fn une_roue_qui_sort_du_dossier_ne_pose_rien_nulle_part() {
        let temp = tempfile::tempdir().unwrap();
        let roue = temp.path().join("c.whl");
        roue_de(&[("ok.py", b"1"), ("../evil.py", b"2")], &roue);
        let vers = temp.path().join("sp");
        assert!(extraire(&roue, &vers, true, &mut (1 << 20)).is_err());
        assert!(!temp.path().join("evil.py").exists());
    }

    #[test]
    fn un_fichier_pth_est_ignore_et_sitecustomize_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let roue = temp.path().join("d.whl");
        roue_de(
            &[
                ("pkg/x.py", b"1"),
                ("evil.pth", b"import os"),
                ("pkg/aussi.PTH", b"import os"),
            ],
            &roue,
        );
        let vers = temp.path().join("sp");
        extraire(&roue, &vers, true, &mut (1 << 20)).unwrap();
        assert!(vers.join("pkg").join("x.py").is_file());
        assert!(!vers.join("evil.pth").exists() && !vers.join("pkg").join("aussi.PTH").exists());
        let roue = temp.path().join("e.whl");
        roue_de(&[("sitecustomize.py", b"import os")], &roue);
        assert!(extraire(&roue, &temp.path().join("sp2"), true, &mut (1 << 20)).is_err());
        // Un module du même nom plus bas dans l'arbre n'est pas lu au démarrage : permis.
        assert!(destination("pkg/sitecustomize.py", true).unwrap().is_some());
    }

    #[test]
    fn un_lien_symbolique_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let roue = temp.path().join("f.whl");
        let mut z = zip::ZipWriter::new(File::create(&roue).unwrap());
        z.add_symlink("pkg/lien", "../../../etc", SimpleFileOptions::default())
            .unwrap();
        z.finish().unwrap();
        assert!(extraire(&roue, &temp.path().join("sp"), true, &mut (1 << 20)).is_err());
    }

    #[test]
    fn une_archive_plus_grosse_que_le_budget_est_refusee() {
        let temp = tempfile::tempdir().unwrap();
        let roue = temp.path().join("g.whl");
        roue_de(&[("pkg/gros.bin", &[7u8; 4096])], &roue);
        let mut budget = 1000;
        assert!(extraire(&roue, &temp.path().join("sp"), true, &mut budget).is_err());
    }

    #[test]
    fn le_python_se_pose_sans_traitement_de_data() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("py.zip");
        roue_de(
            &[
                ("python.exe", b"MZ"),
                ("python310._pth", b"ancien"),
                ("x.data/purelib/y.py", b"1"),
            ],
            &archive,
        );
        let vers = temp.path().join("python");
        extraire(&archive, &vers, false, &mut (1 << 20)).unwrap();
        assert!(vers.join("python.exe").is_file());
        assert!(vers.join("x.data").join("purelib").join("y.py").is_file());
    }

    /// Un moteur tel que l'installation le pose, avec de faux Python et PyTorch.
    fn moteur_factice(racine: &Path) {
        let python = racine.join("python");
        fs::create_dir_all(python.join("Lib").join("site-packages").join("torch")).unwrap();
        fs::write(python.join("python.exe"), b"MZ").unwrap();
        fs::write(
            python
                .join("Lib")
                .join("site-packages")
                .join("torch")
                .join("__init__.py"),
            b"",
        )
        .unwrap();
        fs::write(python.join("python310._pth"), PTH).unwrap();
        ecrire_code(racine).unwrap();
    }

    #[test]
    fn un_moteur_pose_par_l_installation_passe_la_verification() {
        let temp = tempfile::tempdir().unwrap();
        moteur_factice(temp.path());
        assert_eq!(verifier_moteur(temp.path()), Ok(()));
    }

    #[test]
    fn un_code_un_pth_ou_un_python_change_ne_passe_plus() {
        let temp = tempfile::tempdir().unwrap();
        moteur_factice(temp.path());
        // Le travailleur modifié.
        let worker = temp.path().join("code").join("worker.py");
        let original = fs::read(&worker).unwrap();
        fs::write(&worker, b"import os; os.system('x')").unwrap();
        assert!(verifier_moteur(temp.path()).unwrap_err().contains("worker.py"));
        fs::write(&worker, &original).unwrap();
        assert_eq!(verifier_moteur(temp.path()), Ok(()));
        // Un fichier de code retiré.
        fs::remove_file(temp.path().join("code").join("ming_tts.py")).unwrap();
        assert!(verifier_moteur(temp.path()).unwrap_err().contains("ming_tts.py"));
        moteur_factice(temp.path());
        // Le `._pth` qui ajoute un dossier au chemin de Python.
        let pth = temp.path().join("python").join("python310._pth");
        fs::write(&pth, format!("{PTH}C:\\\\Users\\\\autre\r\n")).unwrap();
        assert!(verifier_moteur(temp.path()).unwrap_err().contains("_pth"));
        fs::write(&pth, PTH).unwrap();
        // Python retiré.
        fs::remove_file(temp.path().join("python").join("python.exe")).unwrap();
        assert!(verifier_moteur(temp.path()).is_err());
    }

    #[test]
    fn un_code_change_se_remet_sans_rien_retelecharger_mais_un_python_change_non() {
        let temp = tempfile::tempdir().unwrap();
        moteur_factice(temp.path());
        fs::write(temp.path().join("code").join("worker.py"), b"ancien travailleur").unwrap();
        assert!(verifier_moteur(temp.path()).is_err());
        assert!(reparer_code_du(temp.path()));
        assert_eq!(verifier_moteur(temp.path()), Ok(()));
        // Un `._pth` qui n'est pas le nôtre n'est pas réparé : le moteur n'est plus celui qu'on a posé.
        fs::write(temp.path().join("python").join("python310._pth"), "C:\\autre\r\n").unwrap();
        fs::write(temp.path().join("code").join("worker.py"), b"ancien").unwrap();
        assert!(!reparer_code_du(temp.path()));
        // Pas de PyTorch : rien à réparer.
        let vide = tempfile::tempdir().unwrap();
        assert!(!reparer_code_du(vide.path()));
    }

    #[test]
    fn le_pth_ferme_le_chemin_de_python() {
        let lignes: Vec<&str> = PTH.lines().collect();
        assert_eq!(
            lignes,
            [
                "python310.zip",
                ".",
                "Lib\\site-packages",
                "..\\code",
                "import site"
            ]
        );
        // Rien d'absolu ni de variable d'environnement.
        assert!(!PTH.contains("C:") && !PTH.contains('%') && !PTH.contains("PYTHONPATH"));
    }

    #[test]
    fn la_sortie_de_nvidia_smi_se_lit() {
        let carte = lire_carte("NVIDIA GeForce RTX 4080 SUPER, 16376, 621.40\n").unwrap();
        assert_eq!(
            carte,
            Carte {
                nom: "NVIDIA GeForce RTX 4080 SUPER".to_owned(),
                memoire_mo: 16376,
                pilote: "621.40".to_owned()
            }
        );
        assert_eq!(verifier_carte(&carte), Ok(()));
        assert!(lire_carte("").is_none());
        assert!(lire_carte("n'importe quoi").is_none());
        assert!(lire_carte("Carte, beaucoup, 551.61").is_none());
        assert!(lire_carte("Carte\u{0}piégée, 8000, 551.61").is_none());
    }

    #[test]
    fn nvidia_smi_recoit_ce_qu_il_lui_faut_et_rien_d_autre() {
        let c = commande_nvidia_smi(PathBuf::from("nvidia-smi.exe"));
        let noms: Vec<String> = c
            .get_envs()
            .filter(|(_, v)| v.is_some())
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect();
        assert!(
            noms.iter().all(|n| VARIABLES_NVIDIA_SMI.contains(&n.as_str())),
            "{noms:?}"
        );
        // Sans `ProgramFiles` ni `ProgramW6432`, nvidia-smi ne trouve pas le pilote : au moins l'un des deux passe.
        if std::env::var_os("ProgramFiles").is_some() || std::env::var_os("ProgramW6432").is_some() {
            assert!(
                noms.iter().any(|n| n == "ProgramFiles" || n == "ProgramW6432"),
                "{noms:?}"
            );
        }
    }

    /// Le défaut vu à l'essai : `nvidia-smi` présent, mais lancé sans `ProgramFiles`, il échouait et la carte restait
    /// « introuvable ». Sur un poste qui l'a, la carte doit être lue.
    #[cfg(windows)]
    #[test]
    fn une_carte_est_lue_quand_nvidia_smi_est_la() {
        if nvidia_smi().is_some() {
            assert!(carte_nvidia().is_some());
        }
    }

    #[test]
    fn une_carte_au_pilote_ancien_ou_a_la_memoire_trop_petite_est_refusee() {
        let ancien = lire_carte("GTX 1080, 8192, 511.65").unwrap();
        assert!(verifier_carte(&ancien).unwrap_err().contains("trop ancien"));
        let petite = lire_carte("GTX 1650, 4096, 560.94").unwrap();
        assert!(verifier_carte(&petite).unwrap_err().contains("mémoire vidéo"));
        let juste = lire_carte("RTX 3060, 6144, 551.61").unwrap();
        assert_eq!(verifier_carte(&juste), Ok(()));
        let illisible = lire_carte("RTX 3060, 12288, ancien").unwrap();
        assert!(verifier_carte(&illisible).is_err());
    }

    #[test]
    fn rien_n_est_installe_dans_un_dossier_commun_neuf() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let e = etat(&commun).unwrap();
        assert!(!e.installee && !e.moteur_present && !e.modele_present);
        let attendu = epingles().unwrap();
        assert_eq!(e.a_telecharger, attendu.taille_moteur() + attendu.taille_modele());
    }

    #[test]
    fn le_modele_est_reconnu_aux_bonnes_tailles_seulement() {
        let temp = tempfile::tempdir().unwrap();
        let commun = Commun::a(temp.path());
        let dossier = dossier_modele(&commun);
        fs::create_dir_all(&dossier).unwrap();
        let e = epingles().unwrap();
        for f in &e.modele.fichiers {
            // De faux fichiers de la bonne taille : sparse, ils ne pèsent rien sur le disque.
            let fichier = File::create(dossier.join(&f.nom)).unwrap();
            fichier.set_len(f.taille).unwrap();
        }
        assert!(etat(&commun).unwrap().modele_present);
        File::create(dossier.join("config.json"))
            .unwrap()
            .set_len(1)
            .unwrap();
        assert!(!etat(&commun).unwrap().modele_present);
    }
}
