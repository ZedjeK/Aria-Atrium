//! Le côté appli de la voix premium : démarrer le Python embarqué sur `worker.py`, lui envoyer une phrase, lire le son
//! qui revient, et l'arrêter quand on n'en a plus besoin. L'arrêter rend la mémoire vidéo (environ 3 Go).
//!
//! Le travailleur ne reçoit qu'un environnement minimal (ni `PATH` de l'utilisateur, ni `PYTHONPATH`, ni rien de ce que
//! l'appli aurait en mémoire d'autre), n'a aucun droit de plus que l'appli, n'ouvre aucun port et ne parle que par ses
//! tubes. Hors ligne par construction : les variables de Hugging Face lui interdisent de chercher quoi que ce soit.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use base64::Engine;
use serde_json::{Value, json};

/// Charger Ming sur la carte prend de 3 à 10 s, davantage au premier lancement (les fichiers `.pyc` se créent).
const DELAI_CHARGEMENT: Duration = Duration::from_secs(240);
/// Une phrase de 220 caractères se calcule en quelques secondes : deux minutes de marge, carte occupée comprise.
const DELAI_PHRASE: Duration = Duration::from_secs(120);
/// On ne garde que la fin de ce que le travailleur écrit sur son erreur standard.
const ERREUR_MAX: usize = 2000;
/// Le texte d'une phrase : le travailleur en accepte autant, pas davantage.
pub const TEXTE_MAX: usize = 1000;
/// Le son d'une phrase : une minute au plus, en 16 bits à 48 kHz au plus.
const SON_MAX_OCTETS: usize = 48_000 * 2 * 60;

/// Les variables que le travailleur reçoit : ce qu'il faut à Windows pour charger ses DLL et à Python pour son dossier
/// temporaire. Rien d'autre ne passe ; les trois dernières sont posées par [`commande`].
const VARIABLES: [&str; 6] = [
    "USERPROFILE",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "TEMP",
    "TMP",
];

/// Ce que la lecture de la sortie du travailleur envoie à l'appli.
enum Recu {
    Ligne(Value),
    Fin,
}

/// Le son d'une phrase : des échantillons 16 bits petit-boutistes, un canal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Son {
    pub taux: u32,
    pub pcm: Vec<u8>,
}

/// Un travailleur démarré, avec la voix chargée sur la carte.
pub struct Travailleur {
    enfant: Child,
    entree: ChildStdin,
    recu: Receiver<Recu>,
    erreur: Arc<Mutex<String>>,
    suivant: u64,
    /// Combien de temps le chargement a pris, en millisecondes, d'après le travailleur.
    pub chargement_ms: u64,
    /// La mémoire vidéo que la voix occupe après son chargement, en mégaoctets.
    pub vram_mo: u64,
}

/// La commande qui lance Python sur `worker.py`, dans `dossier` (`moteurs\ming-tts\1.0.0\`). `-I` : isolé, ni variable
/// d'environnement ni dossier de l'utilisateur dans le chemin de Python (le fichier `._pth` le dit déjà).
pub fn commande(dossier: &Path, arguments: &[&str]) -> Command {
    let mut c = Command::new(dossier.join("python").join("python.exe"));
    c.arg("-I")
        .arg("worker.py")
        .args(arguments)
        .current_dir(dossier.join("code"))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for nom in VARIABLES {
        if let Some(valeur) = std::env::var_os(nom) {
            c.env(nom, valeur);
        }
    }
    c.env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .env("HF_HUB_DISABLE_TELEMETRY", "1")
        .env("DO_NOT_TRACK", "1")
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("TOKENIZERS_PARALLELISM", "false");
    // Rien ne s'écrit dans le dossier de l'utilisateur : le cache de Hugging Face va dans le dossier temporaire.
    c.env("HF_HOME", std::env::temp_dir().join("aria-atrium-ming"));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console.
        c.creation_flags(0x0800_0000);
    }
    c
}

/// Les lignes d'un tube, sans jamais s'arrêter sur un octet qui n'est pas de l'UTF-8 : une bibliothèque peut écrire sur
/// l'erreur standard dans la page de code de Windows (un « é » en un octet). `BufRead::lines` s'arrêterait là, le tube
/// se fermerait, et le travailleur échouerait à son écriture suivante (« OSError : [Errno 22] »). Une ligne illisible
/// est reprise avec des caractères de remplacement ; seule une vraie fin ou une vraie erreur du tube arrête la lecture.
fn lignes_tolerantes(tube: impl Read) -> impl Iterator<Item = String> {
    let mut lecteur = BufReader::new(tube);
    std::iter::from_fn(move || {
        let mut octets = Vec::new();
        match lecteur.read_until(b'\n', &mut octets) {
            Ok(0) | Err(_) => None,
            Ok(_) => {
                while matches!(octets.last(), Some(b'\n' | b'\r')) {
                    octets.pop();
                }
                Some(String::from_utf8_lossy(&octets).into_owned())
            }
        }
    })
}

fn lire_sortie(sortie: impl Read + Send + 'static, canal: std::sync::mpsc::Sender<Recu>) {
    thread::spawn(move || {
        for ligne in lignes_tolerantes(sortie) {
            // Une ligne qui n'est pas du JSON n'est pas de lui : on l'ignore.
            if let Ok(valeur) = serde_json::from_str::<Value>(&ligne)
                && canal.send(Recu::Ligne(valeur)).is_err()
            {
                return;
            }
        }
        let _ = canal.send(Recu::Fin);
    });
}

fn garder_la_fin(erreur: impl Read + Send + 'static, tampon: Arc<Mutex<String>>) {
    thread::spawn(move || {
        for ligne in lignes_tolerantes(erreur) {
            let mut t = tampon.lock().unwrap_or_else(PoisonError::into_inner);
            t.push_str(&ligne);
            t.push('\n');
            if t.len() > ERREUR_MAX {
                let coupe = t.len() - ERREUR_MAX;
                let coupe = (coupe..t.len())
                    .find(|i| t.is_char_boundary(*i))
                    .unwrap_or(t.len());
                t.drain(..coupe);
            }
        }
    });
}

/// Ce que dit `worker.py --sonde` : la première ligne JSON de sa sortie, même s'il s'arrête avec un code d'erreur
/// (c'est ainsi qu'il dit que PyTorch ne voit pas la carte).
///
/// # Errors
/// Python ne démarre pas, ne répond pas à temps, ou ne rend pas de JSON : la fin de son erreur est reprise.
pub fn sonde(dossier: &Path, delai: Duration) -> Result<Value, String> {
    let mut enfant = commande(dossier, &["--sonde"])
        .spawn()
        .map_err(|e| format!("Python ne démarre pas : {e}"))?;
    let (Some(entree), Some(sortie), Some(erreur)) =
        (enfant.stdin.take(), enfant.stdout.take(), enfant.stderr.take())
    else {
        let _ = enfant.kill();
        return Err("les tubes de Python ne s'ouvrent pas".to_owned());
    };
    drop(entree);
    let tampon = Arc::new(Mutex::new(String::new()));
    garder_la_fin(erreur, Arc::clone(&tampon));
    let (canal, recu) = channel();
    lire_sortie(sortie, canal);
    let reponse = match recu.recv_timeout(delai) {
        Ok(Recu::Ligne(valeur)) => Ok(valeur),
        Ok(Recu::Fin) | Err(RecvTimeoutError::Disconnected) => Err(()),
        Err(RecvTimeoutError::Timeout) => {
            let _ = enfant.kill();
            let _ = enfant.wait();
            return Err("Python ne répond pas à temps".to_owned());
        }
    };
    let _ = enfant.wait();
    reponse.map_err(|()| {
        let t = tampon.lock().unwrap_or_else(PoisonError::into_inner);
        let derniere = t
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("rien de lisible");
        format!("Python s'est arrêté sans répondre ({})", derniere.trim())
    })
}

/// Lit la réponse à une demande de lecture : le son, ou l'erreur que le travailleur a rendue.
///
/// # Errors
/// L'erreur du travailleur, ou une réponse incohérente (autre numéro, son trop long, échantillons coupés en deux).
pub fn lire_reponse(reponse: &Value, id: u64) -> Result<Son, String> {
    if let Some(erreur) = reponse.get("erreur").and_then(Value::as_str) {
        return Err(erreur.to_owned());
    }
    if reponse.get("id").and_then(Value::as_u64) != Some(id) {
        return Err("réponse inattendue du travailleur de la voix".to_owned());
    }
    let taux = reponse
        .get("taux")
        .and_then(Value::as_u64)
        .and_then(|t| u32::try_from(t).ok())
        .filter(|t| (8_000..=48_000).contains(t))
        .ok_or_else(|| "fréquence du son invraisemblable".to_owned())?;
    let texte = reponse
        .get("pcm")
        .and_then(Value::as_str)
        .ok_or_else(|| "le son manque dans la réponse".to_owned())?;
    // Une réponse trop longue est refusée avant d'être décodée : 4 octets de texte font 3 octets de son.
    if texte.len() > SON_MAX_OCTETS / 3 * 4 + 4 {
        return Err("son trop long".to_owned());
    }
    let pcm = base64::engine::general_purpose::STANDARD
        .decode(texte)
        .map_err(|_| "son illisible".to_owned())?;
    if pcm.len() % 2 != 0 || pcm.len() > SON_MAX_OCTETS {
        return Err("son illisible".to_owned());
    }
    Ok(Son { taux, pcm })
}

impl Travailleur {
    /// Démarre le travailleur et attend qu'il ait chargé la voix sur la carte.
    ///
    /// # Errors
    /// Python ne démarre pas, le travailleur répond une erreur (pas de carte, mémoire vidéo insuffisante, modèle
    /// absent), ou il ne répond pas à temps.
    pub fn demarrer(moteur: &Path, modele: &Path) -> Result<Self, String> {
        let mut enfant = commande(moteur, &[])
            .spawn()
            .map_err(|e| format!("le travailleur de la voix ne démarre pas : {e}"))?;
        let (Some(mut entree), Some(sortie), Some(erreur)) =
            (enfant.stdin.take(), enfant.stdout.take(), enfant.stderr.take())
        else {
            let _ = enfant.kill();
            return Err("les tubes du travailleur ne s'ouvrent pas".to_owned());
        };
        let tampon = Arc::new(Mutex::new(String::new()));
        garder_la_fin(erreur, Arc::clone(&tampon));
        let (canal, recu) = channel();
        lire_sortie(sortie, canal);
        writeln!(
            entree,
            "{}",
            json!({ "op": "charger", "modele": modele.to_string_lossy() })
        )
        .and_then(|()| entree.flush())
        .map_err(|e| format!("le travailleur ne reçoit pas sa demande : {e}"))?;
        let mut travailleur = Self {
            enfant,
            entree,
            recu,
            erreur: tampon,
            suivant: 1,
            chargement_ms: 0,
            vram_mo: 0,
        };
        let reponse = travailleur.attendre(DELAI_CHARGEMENT)?;
        if reponse.get("etat").and_then(Value::as_str) != Some("pret") {
            return Err(reponse.get("erreur").and_then(Value::as_str).map_or_else(
                || "réponse inattendue du travailleur de la voix".to_owned(),
                ToOwned::to_owned,
            ));
        }
        travailleur.chargement_ms = reponse.get("ms").and_then(Value::as_u64).unwrap_or(0);
        travailleur.vram_mo = reponse.get("vram_mo").and_then(Value::as_u64).unwrap_or(0);
        Ok(travailleur)
    }

    fn attendre(&mut self, delai: Duration) -> Result<Value, String> {
        match self.recu.recv_timeout(delai) {
            Ok(Recu::Ligne(valeur)) => Ok(valeur),
            Ok(Recu::Fin) | Err(RecvTimeoutError::Disconnected) => Err(format!(
                "le travailleur de la voix s'est arrêté{}",
                self.fin_de_l_erreur()
            )),
            Err(RecvTimeoutError::Timeout) => {
                Err("le travailleur de la voix ne répond pas à temps".to_owned())
            }
        }
    }

    fn fin_de_l_erreur(&self) -> String {
        let t = self.erreur.lock().unwrap_or_else(PoisonError::into_inner);
        let derniere = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
        if derniere.is_empty() {
            String::new()
        } else {
            format!(" ({})", derniere.trim())
        }
    }

    /// Le son de `texte` avec `voix` (une des voix de [`super::VOIX`]).
    ///
    /// # Errors
    /// Le texte est vide, trop long ou porte un caractère de commande ; le tube se casse ; le travailleur répond une
    /// erreur ou ne répond pas à temps.
    pub fn dire(&mut self, texte: &str, voix: &str) -> Result<Son, String> {
        if texte.trim().is_empty() {
            return Err("rien à dire".to_owned());
        }
        if texte.chars().count() > TEXTE_MAX || texte.chars().any(|c| c.is_control() && c != '\n') {
            return Err("texte refusé".to_owned());
        }
        let id = self.suivant;
        self.suivant += 1;
        writeln!(
            self.entree,
            "{}",
            json!({ "op": "dire", "id": id, "texte": texte, "voix": super::voix_permise(voix) })
        )
        .and_then(|()| self.entree.flush())
        .map_err(|e| format!("le travailleur de la voix ne reçoit plus rien : {e}"))?;
        let reponse = self.attendre(DELAI_PHRASE)?;
        lire_reponse(&reponse, id)
    }

    /// Le travailleur tourne-t-il encore ?
    pub fn vivant(&mut self) -> bool {
        matches!(self.enfant.try_wait(), Ok(None))
    }
}

impl Drop for Travailleur {
    fn drop(&mut self) {
        // Un arrêt poli, puis la force : la mémoire vidéo doit revenir.
        let _ = writeln!(self.entree, "{}", json!({ "op": "quitter" }));
        let _ = self.entree.flush();
        for _ in 0..30 {
            if matches!(self.enfant.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    fn pcm_de(echantillons: &[i16]) -> String {
        let octets: Vec<u8> = echantillons.iter().flat_map(|e| e.to_le_bytes()).collect();
        STANDARD.encode(octets)
    }

    #[test]
    fn une_reponse_valide_rend_le_son() {
        let r = json!({ "id": 7, "taux": 44100, "pcm": pcm_de(&[0, 1000, -1000, i16::MAX]), "ms": 12 });
        let son = lire_reponse(&r, 7).unwrap();
        assert_eq!(son.taux, 44100);
        assert_eq!(son.pcm.len(), 8);
        assert_eq!(i16::from_le_bytes([son.pcm[2], son.pcm[3]]), 1000);
    }

    #[test]
    fn l_erreur_du_travailleur_est_rendue_telle_quelle() {
        let r = json!({ "id": 7, "erreur": "la mémoire vidéo ne suffit plus" });
        assert_eq!(
            lire_reponse(&r, 7).unwrap_err(),
            "la mémoire vidéo ne suffit plus"
        );
    }

    #[test]
    fn une_reponse_d_un_autre_numero_ou_incomplete_est_refusee() {
        let bon = pcm_de(&[1, 2]);
        assert!(lire_reponse(&json!({ "id": 8, "taux": 44100, "pcm": bon }), 7).is_err());
        assert!(lire_reponse(&json!({ "taux": 44100, "pcm": bon }), 7).is_err());
        assert!(lire_reponse(&json!({ "id": 7, "pcm": bon }), 7).is_err());
        assert!(lire_reponse(&json!({ "id": 7, "taux": 44100 }), 7).is_err());
        assert!(lire_reponse(&json!({ "id": 7, "taux": 44100, "pcm": 12 }), 7).is_err());
    }

    #[test]
    fn une_frequence_invraisemblable_est_refusee() {
        let pcm = pcm_de(&[1, 2]);
        for taux in [0u64, 100, 7_999, 48_001, 4_000_000_000, u64::MAX] {
            assert!(
                lire_reponse(&json!({ "id": 7, "taux": taux, "pcm": pcm }), 7).is_err(),
                "{taux}"
            );
        }
        assert!(lire_reponse(&json!({ "id": 7, "taux": 48_000, "pcm": pcm }), 7).is_ok());
    }

    #[test]
    fn un_son_illisible_ou_trop_long_est_refuse() {
        // Pas du base64.
        assert!(lire_reponse(&json!({ "id": 7, "taux": 44100, "pcm": "***" }), 7).is_err());
        // Un nombre impair d'octets : ce n'est pas du 16 bits.
        assert!(
            lire_reponse(
                &json!({ "id": 7, "taux": 44100, "pcm": STANDARD.encode([1u8, 2, 3]) }),
                7
            )
            .is_err()
        );
        // Plus d'une minute.
        let trop = STANDARD.encode(vec![0u8; SON_MAX_OCTETS + 2]);
        assert!(lire_reponse(&json!({ "id": 7, "taux": 44100, "pcm": trop }), 7).is_err());
        // Juste ce qu'on permet.
        let juste = STANDARD.encode(vec![0u8; SON_MAX_OCTETS]);
        assert!(lire_reponse(&json!({ "id": 7, "taux": 44100, "pcm": juste }), 7).is_ok());
    }

    #[test]
    fn une_ligne_qui_n_est_pas_de_l_utf8_ne_coupe_pas_la_lecture_du_tube() {
        // Un « é » de la page de code de Windows (0xE9) au milieu d'une ligne, comme le travailleur en écrivait.
        let flux: &[u8] = b"avant\nr\xe9ponses d'Atrium\r\n\ndernier sans fin de ligne";
        let lignes: Vec<String> = lignes_tolerantes(flux).collect();
        assert_eq!(
            lignes,
            [
                "avant",
                "r\u{fffd}ponses d'Atrium",
                "",
                "dernier sans fin de ligne"
            ]
        );
    }

    #[test]
    fn la_commande_ne_donne_au_travailleur_que_l_environnement_minimal() {
        let c = commande(Path::new("C:\\moteur"), &[]);
        let noms: std::collections::BTreeSet<String> = c
            .get_envs()
            .filter(|(_, v)| v.is_some())
            .map(|(k, _)| k.to_string_lossy().into_owned())
            .collect();
        let permis: std::collections::BTreeSet<String> = VARIABLES
            .iter()
            .map(|s| (*s).to_owned())
            .chain(
                [
                    "HF_HUB_OFFLINE",
                    "TRANSFORMERS_OFFLINE",
                    "HF_HUB_DISABLE_TELEMETRY",
                    "DO_NOT_TRACK",
                    "PYTHONUTF8",
                    "PYTHONIOENCODING",
                    "TOKENIZERS_PARALLELISM",
                    "HF_HOME",
                ]
                .map(str::to_owned),
            )
            .collect();
        assert!(
            noms.is_subset(&permis),
            "variables en trop : {:?}",
            noms.difference(&permis).collect::<Vec<_>>()
        );
        assert!(!noms.contains("PATH") && !noms.contains("PYTHONPATH") && !noms.contains("PYTHONHOME"));
        assert!(noms.contains("HF_HUB_OFFLINE") && noms.contains("TRANSFORMERS_OFFLINE"));
    }

    #[test]
    fn la_commande_lance_python_isole_sur_le_travailleur_du_dossier_du_moteur() {
        let c = commande(Path::new("C:\\moteur"), &["--sonde"]);
        assert_eq!(
            c.get_program(),
            Path::new("C:\\moteur")
                .join("python")
                .join("python.exe")
                .as_os_str()
        );
        let args: Vec<_> = c.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-I", "worker.py", "--sonde"]);
        assert_eq!(
            c.get_current_dir(),
            Some(Path::new("C:\\moteur").join("code").as_path())
        );
    }
}
