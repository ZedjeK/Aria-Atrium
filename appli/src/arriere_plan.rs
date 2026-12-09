//! Les commandes PowerShell qui continuent après la réponse : un serveur de développement, un suivi de journal.
//! Chacune a été acceptée comme une autre commande ; elle s'arrête sur demande, avec sa conversation, ou avec l'appli.

use std::io::Read;
use std::path::Path;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Channel;

use crate::agent::powershell;

/// La fin de la sortie qui est gardée.
const GARDE: usize = 20_000;
/// Au plus tant de commandes en route pour une conversation.
const EN_COURS_MAX: usize = 5;
/// Les terminées gardées à l'écran, par conversation.
const FINIES_MAX: usize = 10;

#[derive(Default)]
struct Sortie {
    octets: Mutex<Vec<u8>>,
    /// Il y a du neuf à montrer.
    neuve: AtomicBool,
    /// Les flux encore ouverts.
    flux: AtomicUsize,
}

struct Tache {
    numero: u32,
    conversation: u64,
    commande: String,
    /// Millisecondes depuis 1970.
    debut: u64,
    sortie: Arc<Sortie>,
    enfant: Child,
    fin: Option<String>,
}

/// Une tâche telle que l'écran la montre.
#[derive(Debug, Serialize)]
pub struct TacheMontree {
    pub numero: u32,
    pub commande: String,
    pub debut: u64,
    pub sortie: String,
    /// `null` tant qu'elle tourne.
    pub fin: Option<String>,
}

static TACHES: Mutex<Vec<Tache>> = Mutex::new(Vec::new());
static NUMERO: AtomicU32 = AtomicU32::new(1);
static ECRAN: Mutex<Option<Channel<()>>> = Mutex::new(None);

fn verrou<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn signaler() {
    if let Some(canal) = verrou(&ECRAN).as_ref() {
        // Un panneau fermé n'écoute plus : il relira en revenant.
        let _ = canal.send(());
    }
}

fn recueillir(mut flux: impl Read + Send + 'static, sortie: Arc<Sortie>) {
    sortie.flux.fetch_add(1, Ordering::SeqCst);
    thread::spawn(move || {
        let mut morceau = [0u8; 4096];
        while let Ok(lu) = flux.read(&mut morceau) {
            if lu == 0 {
                break;
            }
            let mut octets = verrou(&sortie.octets);
            octets.extend_from_slice(morceau.get(..lu).unwrap_or_default());
            let trop = octets.len().saturating_sub(GARDE);
            octets.drain(..trop);
            sortie.neuve.store(true, Ordering::SeqCst);
        }
        sortie.flux.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Prévient l'écran deux fois par seconde au plus, tant que la tâche écrit ; une dernière fois à sa fin.
fn prevenir(sortie: Arc<Sortie>) {
    thread::spawn(move || {
        while sortie.flux.load(Ordering::SeqCst) > 0 {
            thread::sleep(Duration::from_millis(500));
            if sortie.neuve.swap(false, Ordering::SeqCst) {
                signaler();
            }
        }
        signaler();
    });
}

/// Note les tâches qui viennent de finir.
fn actualiser(taches: &mut [Tache]) {
    for tache in taches.iter_mut().filter(|t| t.fin.is_none()) {
        if let Ok(Some(statut)) = tache.enfant.try_wait() {
            tache.fin = Some(format!("code de sortie {}", statut.code().unwrap_or(-1)));
        }
    }
}

fn montrer(tache: &Tache) -> TacheMontree {
    let octets = verrou(&tache.sortie.octets);
    TacheMontree {
        numero: tache.numero,
        commande: tache.commande.clone(),
        debut: tache.debut,
        sortie: String::from_utf8_lossy(&octets).trim_end().to_owned(),
        fin: tache.fin.clone(),
    }
}

/// Lance la commande et rend son numéro sans l'attendre.
pub fn lancer(conversation: u64, commande: &str, dossier: &Path, maintenant: u64) -> Result<u32, String> {
    let mut taches = verrou(&TACHES);
    actualiser(&mut taches);
    let a_elle = |t: &&Tache| t.conversation == conversation;
    if taches.iter().filter(a_elle).filter(|t| t.fin.is_none()).count() >= EN_COURS_MAX {
        return Err(format!(
            "{EN_COURS_MAX} commandes tournent déjà en arrière-plan : arrêtes-en une d'abord"
        ));
    }
    let mut enfant = powershell::preparer(commande, dossier)?
        .spawn()
        .map_err(|e| format!("PowerShell ne démarre pas : {e}"))?;
    if let Err(e) = crate::chargement::rattacher(&enfant) {
        powershell::arreter(&mut enfant);
        return Err(e);
    }
    let sortie = Arc::new(Sortie::default());
    if let Some(flux) = enfant.stdout.take() {
        recueillir(flux, sortie.clone());
    }
    if let Some(flux) = enfant.stderr.take() {
        recueillir(flux, sortie.clone());
    }
    prevenir(sortie.clone());
    // Les plus anciennes terminées laissent la place.
    let finies = taches.iter().filter(a_elle).filter(|t| t.fin.is_some()).count();
    let mut a_oublier = finies.saturating_sub(FINIES_MAX);
    taches.retain(|t| {
        let oublier = a_oublier > 0 && t.conversation == conversation && t.fin.is_some();
        a_oublier -= usize::from(oublier);
        !oublier
    });
    let numero = NUMERO.fetch_add(1, Ordering::SeqCst);
    taches.push(Tache {
        numero,
        conversation,
        commande: commande.to_owned(),
        debut: maintenant,
        sortie,
        enfant,
        fin: None,
    });
    Ok(numero)
}

/// Les tâches d'une conversation, la plus récente d'abord.
pub fn lister(conversation: u64) -> Vec<TacheMontree> {
    let mut taches = verrou(&TACHES);
    actualiser(&mut taches);
    taches
        .iter()
        .rev()
        .filter(|t| t.conversation == conversation)
        .map(montrer)
        .collect()
}

/// Ce que le modèle lit d'une tâche : son état et la fin de sa sortie.
pub fn lire(conversation: u64, numero: u32) -> Result<String, String> {
    let tache = lister(conversation)
        .into_iter()
        .find(|t| t.numero == numero)
        .ok_or_else(|| format!("pas de tâche n° {numero} dans cette conversation"))?;
    let etat = tache.fin.unwrap_or_else(|| "toujours en cours".to_owned());
    let sortie = if tache.sortie.is_empty() {
        "(rien d'écrit)"
    } else {
        &tache.sortie
    };
    Ok(format!("Tâche n° {numero} : {etat}.\n{sortie}"))
}

pub fn arreter(conversation: u64, numero: u32) -> Result<(), String> {
    let mut taches = verrou(&TACHES);
    actualiser(&mut taches);
    let tache = taches
        .iter_mut()
        .find(|t| t.conversation == conversation && t.numero == numero)
        .ok_or_else(|| format!("pas de tâche n° {numero} dans cette conversation"))?;
    if tache.fin.is_none() {
        powershell::arreter(&mut tache.enfant);
        tache.fin = Some("arrêtée".to_owned());
    }
    drop(taches);
    signaler();
    Ok(())
}

/// Arrête et oublie tout ce qui tourne pour une conversation supprimée.
pub fn fermer(conversation: u64) {
    verrou(&TACHES).retain_mut(|t| {
        let sienne = t.conversation == conversation;
        if sienne && t.fin.is_none() {
            powershell::arreter(&mut t.enfant);
        }
        !sienne
    });
}

#[tauri::command(async)]
pub fn lister_arriere_plan(id: u64) -> Vec<TacheMontree> {
    lister(id)
}

#[tauri::command(async)]
pub fn arreter_arriere_plan(id: u64, numero: u32) -> Result<Vec<TacheMontree>, String> {
    arreter(id, numero)?;
    Ok(lister(id))
}

/// Le panneau demande à être prévenu quand une sortie change.
#[tauri::command(async)]
pub fn suivre_arriere_plan(canal: Channel<()>) {
    *verrou(&ECRAN) = Some(canal);
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn attendre(conversation: u64, numero: u32, quoi: &str) {
        let debut = Instant::now();
        while !lire(conversation, numero).unwrap().contains(quoi) {
            assert!(
                debut.elapsed() < Duration::from_secs(60),
                "pas de « {quoi} » : {:?}",
                lire(conversation, numero)
            );
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    #[cfg(windows)]
    fn une_commande_continue_se_lit_et_s_arrete_dans_sa_conversation() {
        let temp = tempfile::tempdir().unwrap();
        let longue = "'pret'; Start-Sleep 120";
        let numero = lancer(901, longue, temp.path(), 1).unwrap();
        attendre(901, numero, "pret");
        assert!(lire(901, numero).unwrap().contains("toujours en cours"));
        assert!(lire(902, numero).is_err() && arreter(902, numero).is_err());
        arreter(901, numero).unwrap();
        assert_eq!(lister(901)[0].fin.as_deref(), Some("arrêtée"));
        let courte = lancer(901, "exit 3", temp.path(), 2).unwrap();
        attendre(901, courte, "code de sortie 3");
        fermer(901);
        assert!(lister(901).is_empty());
    }
}
