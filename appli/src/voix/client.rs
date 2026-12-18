//! Le côté appli de la dictée : démarrer le processus travailleur (`Aria-Atrium.exe --voix`), lui envoyer le son, lire
//! le texte, et l'arrêter quand on n'en a plus besoin. Arrêter le processus rend la mémoire du modèle (environ 0,7 Go).
//!
//! Le travailleur ne reçoit qu'un environnement minimal (ni `PATH`, ni rien de ce que l'appli aurait en mémoire d'autre),
//! n'a aucun droit de plus que l'appli, et ne parle que par ses tubes.

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{ARGUMENT_TRAVAILLEUR, ECHANTILLONS_MAX};

/// Le chargement du modèle prend de 3 à 5 s dans le bac ; sur un disque lent, davantage.
const DELAI_CHARGEMENT: Duration = Duration::from_secs(120);
/// Un morceau de 18 s se décode en quelques secondes : une minute de marge.
const DELAI_MORCEAU: Duration = Duration::from_secs(60);
/// On ne garde que la fin de ce que le travailleur écrit sur son erreur standard.
const ERREUR_MAX: usize = 2000;

/// Ce que la lecture de la sortie du travailleur envoie à l'appli.
enum Recu {
    Ligne(Value),
    Fin,
}

/// Un travailleur démarré et prêt.
pub struct Travailleur {
    enfant: Child,
    entree: ChildStdin,
    recu: Receiver<Recu>,
    erreur: Arc<Mutex<String>>,
    /// Combien de temps le chargement a pris, en millisecondes, d'après le travailleur.
    pub chargement_ms: u64,
}

/// Le chemin de l'exe, pour le relancer en travailleur.
fn exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("l'exe de l'appli est introuvable : {e}"))
}

/// Les variables que le travailleur reçoit : ce qu'il faut à Windows pour charger ses DLL et au dossier de
/// l'utilisateur pour retrouver le dossier commun. Rien d'autre.
const VARIABLES: [&str; 6] = [
    "USERPROFILE",
    "SystemRoot",
    "SystemDrive",
    "windir",
    "TEMP",
    "TMP",
];

fn lire_sortie(sortie: impl std::io::Read + Send + 'static, canal: std::sync::mpsc::Sender<Recu>) {
    thread::spawn(move || {
        for ligne in BufReader::new(sortie).lines() {
            let Ok(ligne) = ligne else { break };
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

fn garder_la_fin(erreur: impl std::io::Read + Send + 'static, tampon: Arc<Mutex<String>>) {
    thread::spawn(move || {
        for ligne in BufReader::new(erreur).lines() {
            let Ok(ligne) = ligne else { break };
            let mut t = tampon.lock().unwrap_or_else(PoisonError::into_inner);
            t.push_str(&ligne);
            t.push('\n');
            if t.len() > ERREUR_MAX {
                let coupe = t.len() - ERREUR_MAX;
                // Sur une frontière de caractère.
                let coupe = (coupe..t.len())
                    .find(|i| t.is_char_boundary(*i))
                    .unwrap_or(t.len());
                t.drain(..coupe);
            }
        }
    });
}

impl Travailleur {
    /// Démarre le travailleur et attend qu'il ait chargé le modèle.
    ///
    /// # Errors
    /// L'exe ne se lance pas, le travailleur répond une erreur (moteur ou modèle absents ou altérés), ou il ne répond
    /// pas à temps.
    pub fn demarrer(fils: u32) -> Result<Self, String> {
        Self::demarrer_avec(&exe()?, fils)
    }

    /// Comme [`Self::demarrer`], avec un autre exe qui sait faire `--voix` (l'essai manuel dans le bac).
    ///
    /// # Errors
    /// Celles de [`Self::demarrer`].
    pub fn demarrer_avec(exe: &std::path::Path, fils: u32) -> Result<Self, String> {
        let mut commande = Command::new(exe);
        commande
            .arg(ARGUMENT_TRAVAILLEUR)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for nom in VARIABLES {
            if let Some(valeur) = std::env::var_os(nom) {
                commande.env(nom, valeur);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Pas de fenêtre de console.
            commande.creation_flags(0x0800_0000);
        }
        let mut enfant = commande
            .spawn()
            .map_err(|e| format!("le travailleur de dictée ne démarre pas : {e}"))?;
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
        let mut travailleur = Self {
            enfant,
            entree: {
                // La demande de démarrage : une ligne, le nombre de fils.
                writeln!(entree, "{}", json!({ "fils": fils }))
                    .and_then(|()| entree.flush())
                    .map_err(|e| format!("le travailleur ne reçoit pas sa demande : {e}"))?;
                entree
            },
            recu,
            erreur: tampon,
            chargement_ms: 0,
        };
        let reponse = travailleur.attendre(DELAI_CHARGEMENT)?;
        if reponse.get("etat").and_then(Value::as_str) != Some("pret") {
            return Err(travailleur.refus(&reponse));
        }
        travailleur.chargement_ms = reponse.get("ms").and_then(Value::as_u64).unwrap_or(0);
        Ok(travailleur)
    }

    /// Attend une réponse du travailleur.
    fn attendre(&mut self, delai: Duration) -> Result<Value, String> {
        match self.recu.recv_timeout(delai) {
            Ok(Recu::Ligne(valeur)) => Ok(valeur),
            Ok(Recu::Fin) | Err(RecvTimeoutError::Disconnected) => Err(format!(
                "le travailleur de dictée s'est arrêté{}",
                self.fin_de_l_erreur()
            )),
            Err(RecvTimeoutError::Timeout) => {
                Err("le travailleur de dictée ne répond pas à temps".to_owned())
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

    fn refus(&self, reponse: &Value) -> String {
        reponse.get("erreur").and_then(Value::as_str).map_or_else(
            || "réponse inattendue du travailleur de dictée".to_owned(),
            ToOwned::to_owned,
        )
    }

    /// Le texte dit dans `pcm` (16 kHz, un canal, de -1 à 1, au plus 30 s).
    ///
    /// # Errors
    /// Le son est trop long, le tube se casse, le moteur répond une erreur ou ne répond pas.
    pub fn transcrire(&mut self, pcm: &[f32]) -> Result<String, String> {
        if pcm.is_empty() {
            return Ok(String::new());
        }
        if pcm.len() > ECHANTILLONS_MAX {
            return Err("morceau de son trop long".to_owned());
        }
        let mut trame = Vec::with_capacity(4 + pcm.len() * 4);
        trame.extend_from_slice(
            &u32::try_from(pcm.len())
                .map_err(|_| "son trop long".to_owned())?
                .to_le_bytes(),
        );
        for x in pcm {
            trame.extend_from_slice(&x.to_le_bytes());
        }
        self.entree
            .write_all(&trame)
            .and_then(|()| self.entree.flush())
            .map_err(|e| format!("le son n'arrive pas au travailleur de dictée : {e}"))?;
        let reponse = self.attendre(DELAI_MORCEAU)?;
        match reponse.get("texte").and_then(Value::as_str) {
            Some(texte) => Ok(texte.to_owned()),
            None => Err(self.refus(&reponse)),
        }
    }

    /// Le travailleur vit-il encore ?
    pub fn vivant(&mut self) -> bool {
        matches!(self.enfant.try_wait(), Ok(None))
    }
}

impl Drop for Travailleur {
    fn drop(&mut self) {
        // Un morceau vide lui dit de s'arrêter ; s'il ne le fait pas tout de suite, on l'arrête.
        let _ = self.entree.write_all(&0u32.to_le_bytes());
        let _ = self.entree.flush();
        let limite = Instant::now() + Duration::from_secs(2);
        while Instant::now() < limite {
            if matches!(self.enfant.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_travailleur_ne_recoit_que_six_variables() {
        assert_eq!(VARIABLES.len(), 6);
        assert!(!VARIABLES.contains(&"PATH"));
        assert!(!VARIABLES.iter().any(|v| v.to_ascii_uppercase().contains("TOKEN")));
    }

    #[test]
    fn la_fin_de_l_erreur_garde_les_derniers_caracteres_sur_une_frontiere() {
        let tampon = Arc::new(Mutex::new(String::new()));
        let long = "é".repeat(ERREUR_MAX);
        let lecteur = std::io::Cursor::new(format!("{long}\nfin\n").into_bytes());
        garder_la_fin(lecteur, Arc::clone(&tampon));
        // Le fil de lecture finit tout seul ; on lui laisse le temps.
        for _ in 0..50 {
            if tampon.lock().unwrap().ends_with("fin\n") {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let t = tampon.lock().unwrap();
        assert!(t.ends_with("fin\n"));
        assert!(t.len() <= ERREUR_MAX);
    }
}
