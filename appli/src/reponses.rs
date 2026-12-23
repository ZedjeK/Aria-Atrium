//! Les réponses en cours, une par conversation au plus : plusieurs conversations répondent en même temps, chacune avec son
//! propre « Arrêter ». Au-delà du nombre de demandes que le moteur sert à la fois, la suivante attend son tour, dans
//! l'ordre où elles sont parties.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Le nombre de demandes que `llama-server` sert à la fois quand la fiche n'en choisit pas.
pub const PLACES_D_OFFICE: usize = 4;

/// Le temps entre deux regards pendant qu'une réponse attend sa place.
const PAS: Duration = Duration::from_millis(100);

/// Les réponses en cours : par conversation, leur rang de départ et leur ordre d'arrêt.
#[derive(Default)]
pub struct Registre {
    en_cours: Mutex<BTreeMap<u64, (u64, Arc<AtomicBool>)>>,
    rang: AtomicU64,
}

/// Une réponse en cours ; la lâcher libère sa conversation et sa place.
pub struct Reponse<'a> {
    registre: &'a Registre,
    conversation: u64,
    rang: u64,
    /// Passe à vrai quand l'utilisateur arrête cette réponse.
    pub arret: Arc<AtomicBool>,
}

impl Drop for Reponse<'_> {
    fn drop(&mut self) {
        self.registre.verrou().remove(&self.conversation);
    }
}

impl Registre {
    pub const fn new() -> Self {
        Self {
            en_cours: Mutex::new(BTreeMap::new()),
            rang: AtomicU64::new(0),
        }
    }

    fn verrou(&self) -> MutexGuard<'_, BTreeMap<u64, (u64, Arc<AtomicBool>)>> {
        self.en_cours.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ouvre la réponse d'une conversation.
    ///
    /// # Errors
    /// La conversation a déjà une réponse en cours.
    pub fn commencer(&self, conversation: u64) -> Result<Reponse<'_>, String> {
        let mut en_cours = self.verrou();
        if en_cours.contains_key(&conversation) {
            return Err("une réponse est déjà en cours dans cette conversation".to_owned());
        }
        let rang = self.rang.fetch_add(1, Ordering::SeqCst);
        let arret = Arc::new(AtomicBool::new(false));
        en_cours.insert(conversation, (rang, arret.clone()));
        Ok(Reponse {
            registre: self,
            conversation,
            rang,
            arret,
        })
    }

    /// Arrête la réponse d'une conversation, et elle seule.
    pub fn arreter(&self, conversation: u64) {
        if let Some((_, arret)) = self.verrou().get(&conversation) {
            arret.store(true, Ordering::SeqCst);
        }
    }

    /// Une réponse arrive-t-elle dans cette conversation ?
    pub fn repond(&self, conversation: u64) -> bool {
        self.verrou().contains_key(&conversation)
    }

    /// Une réponse arrive-t-elle quelque part ?
    pub fn une_en_cours(&self) -> bool {
        !self.verrou().is_empty()
    }

    /// Les réponses parties avant celle-ci et encore en cours.
    fn devant(&self, rang: u64) -> usize {
        self.verrou().values().filter(|(r, _)| *r < rang).count()
    }

    /// Attend qu'une des `places` du moteur soit libre. `en_attente` est appelé une fois si la réponse doit patienter.
    /// Rend faux si elle est arrêtée pendant l'attente.
    pub fn attendre_une_place(
        &self,
        reponse: &Reponse<'_>,
        places: usize,
        en_attente: impl FnOnce(),
    ) -> bool {
        let places = places.max(1);
        let mut prevenir = Some(en_attente);
        while self.devant(reponse.rang) >= places {
            if reponse.arret.load(Ordering::SeqCst) {
                return false;
            }
            if let Some(prevenir) = prevenir.take() {
                prevenir();
            }
            std::thread::sleep(PAS);
        }
        !reponse.arret.load(Ordering::SeqCst)
    }
}

/// Prend un tour (une seule demande d'accord à l'écran à la fois) sans rester bloqué quand la réponse est arrêtée :
/// `None` dans ce cas.
pub fn prendre_un_tour<'a>(tour: &'a Mutex<()>, arret: &AtomicBool) -> Option<MutexGuard<'a, ()>> {
    loop {
        if arret.load(Ordering::SeqCst) {
            return None;
        }
        match tour.try_lock() {
            Ok(garde) => return Some(garde),
            Err(std::sync::TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(PAS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_conversation_a_au_plus_une_reponse() {
        let registre = Registre::new();
        let a = registre.commencer(1).unwrap();
        assert!(registre.commencer(1).is_err());
        let _b = registre.commencer(2).unwrap();
        assert!(registre.repond(1) && registre.repond(2) && !registre.repond(3));
        drop(a);
        assert!(!registre.repond(1) && registre.une_en_cours());
        assert!(registre.commencer(1).is_ok());
    }

    #[test]
    fn arreter_ne_touche_que_la_conversation_visee() {
        let registre = Registre::new();
        let a = registre.commencer(1).unwrap();
        let b = registre.commencer(2).unwrap();
        registre.arreter(2);
        registre.arreter(9);
        assert!(!a.arret.load(Ordering::SeqCst) && b.arret.load(Ordering::SeqCst));
    }

    #[test]
    fn une_place_libre_se_prend_tout_de_suite() {
        let registre = Registre::new();
        let _a = registre.commencer(1).unwrap();
        let b = registre.commencer(2).unwrap();
        let mut attendu = false;
        assert!(registre.attendre_une_place(&b, 2, || attendu = true));
        assert!(!attendu);
    }

    #[test]
    fn au_dela_des_places_la_reponse_attend_puis_passe() {
        let registre = Registre::new();
        let a = registre.commencer(1).unwrap();
        let b = registre.commencer(2).unwrap();
        let (prevenir, prevenue) = std::sync::mpsc::channel();
        std::thread::scope(|fils| {
            let attente = fils.spawn(|| registre.attendre_une_place(&b, 1, || prevenir.send(()).unwrap()));
            // La place ne se libère qu'une fois l'attente dite : un délai fixe ne suffit pas sur un PC chargé.
            let dite = prevenue.recv_timeout(Duration::from_secs(30)).is_ok();
            let attendait = !attente.is_finished();
            // Libérée avant tout contrôle : un échec laisserait sinon le fil attendre sans fin.
            drop(a);
            assert!(attente.join().unwrap());
            assert!(dite && attendait);
        });
    }

    #[test]
    fn arreter_une_reponse_qui_attend_la_libere() {
        let registre = Registre::new();
        let _a = registre.commencer(1).unwrap();
        let b = registre.commencer(2).unwrap();
        std::thread::scope(|fils| {
            let attente = fils.spawn(|| registre.attendre_une_place(&b, 1, || {}));
            std::thread::sleep(Duration::from_millis(150));
            registre.arreter(2);
            assert!(!attente.join().unwrap());
        });
    }

    #[test]
    fn un_tour_occupe_se_laisse_quand_la_reponse_est_arretee() {
        let tour = Mutex::new(());
        let arret = AtomicBool::new(false);
        let pris = tour.lock().unwrap();
        std::thread::scope(|fils| {
            let attente = fils.spawn(|| prendre_un_tour(&tour, &arret).is_none());
            std::thread::sleep(Duration::from_millis(150));
            arret.store(true, Ordering::SeqCst);
            assert!(attente.join().unwrap());
        });
        drop(pris);
        arret.store(false, Ordering::SeqCst);
        assert!(prendre_un_tour(&tour, &arret).is_some());
    }
}
