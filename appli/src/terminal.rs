//! Le terminal de l'utilisateur : un PowerShell dans une pseudo-console de Windows (ConPTY), un par conversation, qui
//! tourne tant qu'on ne le ferme pas. Seul le clavier de l'utilisateur y écrit : le modèle n'a aucun outil pour
//! l'atteindre.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use aria_coeur::fenetre::Etat;
use aria_coeur::journal;
use tauri::State;
use tauri::ipc::Channel;

use crate::agent::powershell;
use crate::conversations;

/// Ce qui est gardé de l'affichage, pour le retrouver en revenant sur l'onglet.
const HISTORIQUE_MAX: usize = 200_000;

type Envoi = Box<dyn Fn(String) + Send>;

#[derive(Default)]
struct Partage {
    historique: String,
    envoi: Option<Envoi>,
    fini: bool,
}

fn verrou<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Partage {
    fn recevoir(&mut self, texte: String) {
        self.historique.push_str(&texte);
        if self.historique.len() > HISTORIQUE_MAX {
            // On coupe à une fin de ligne, pour ne pas laisser la moitié d'une commande d'affichage.
            let mut coupe = self.historique.len() - HISTORIQUE_MAX;
            while !self.historique.is_char_boundary(coupe) {
                coupe += 1;
            }
            let debut = self
                .historique
                .get(coupe..)
                .and_then(|r| r.find('\n'))
                .map_or(coupe, |i| coupe + i + 1);
            self.historique.drain(..debut);
        }
        if let Some(envoi) = &self.envoi {
            envoi(texte);
        }
    }
}

/// Le texte complet au début des octets reçus ; un caractère coupé en deux attend sa suite.
fn decoder(attente: &mut Vec<u8>) -> String {
    let mut texte = String::new();
    loop {
        match std::str::from_utf8(attente) {
            Ok(fin) => {
                texte.push_str(fin);
                attente.clear();
                return texte;
            }
            Err(e) => {
                let valide = e.valid_up_to();
                texte.push_str(&String::from_utf8_lossy(
                    attente.get(..valide).unwrap_or_default(),
                ));
                match e.error_len() {
                    Some(fautifs) => {
                        texte.push('\u{fffd}');
                        attente.drain(..valide + fautifs);
                    }
                    None => {
                        attente.drain(..valide);
                        return texte;
                    }
                }
            }
        }
    }
}

fn ecouter(mut sortie: File, partage: Arc<Mutex<Partage>>) {
    thread::spawn(move || {
        let mut morceau = [0u8; 8192];
        let mut attente = Vec::new();
        while let Ok(lu) = sortie.read(&mut morceau) {
            if lu == 0 {
                break;
            }
            attente.extend_from_slice(morceau.get(..lu).unwrap_or_default());
            let texte = decoder(&mut attente);
            if !texte.is_empty() {
                verrou(&partage).recevoir(texte);
            }
        }
        verrou(&partage).fini = true;
    });
}

#[cfg(windows)]
mod console {
    #![allow(unsafe_code)]

    use std::fs::File;
    use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
    use std::path::Path;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Console::{
        COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole,
    };
    use windows::Win32::System::Pipes::CreatePipe;
    use windows::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
        PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess,
        UpdateProcThreadAttribute,
    };
    use windows::core::{PCWSTR, PWSTR};

    /// La pseudo-console et le programme qui y tourne.
    pub struct Console {
        poignee: HPCON,
        processus: OwnedHandle,
    }

    impl Drop for Console {
        fn drop(&mut self) {
            use std::os::windows::io::AsRawHandle;
            // SAFETY : les deux poignées sont les nôtres et valides ; la console n'est fermée qu'ici. Un programme déjà
            // fini fait seulement échouer l'arrêt.
            unsafe {
                let _ = TerminateProcess(HANDLE(self.processus.as_raw_handle()), 1);
                ClosePseudoConsole(self.poignee);
            }
        }
    }

    fn taille(colonnes: u16, lignes: u16) -> COORD {
        let borne = |v: u16, min: u16| i16::try_from(v.clamp(min, 1000)).unwrap_or(80);
        COORD {
            X: borne(colonnes, 10),
            Y: borne(lignes, 3),
        }
    }

    /// Un tuyau : (bout où lire, bout où écrire), chacun refermé avec sa valeur.
    fn tuyau() -> Result<(OwnedHandle, OwnedHandle), String> {
        let (mut lire, mut ecrire) = (HANDLE::default(), HANDLE::default());
        // SAFETY : deux emplacements valides, que Windows remplit ; en cas de succès les deux poignées sont à nous.
        unsafe {
            CreatePipe(&raw mut lire, &raw mut ecrire, None, 0).map_err(|e| e.to_string())?;
            Ok((
                OwnedHandle::from_raw_handle(lire.0 as RawHandle),
                OwnedHandle::from_raw_handle(ecrire.0 as RawHandle),
            ))
        }
    }

    impl Console {
        /// Lance `commande` dans une pseudo-console ; rend aussi son clavier et son écran.
        pub fn lancer(
            commande: &str,
            dossier: &Path,
            colonnes: u16,
            lignes: u16,
        ) -> Result<(Self, File, File), String> {
            use std::os::windows::io::AsRawHandle;
            let (clavier_lu, clavier) = tuyau()?;
            let (ecran, ecran_ecrit) = tuyau()?;
            // SAFETY : les poignées des tuyaux vivent pendant l'appel ; la console en garde ses propres copies.
            let poignee = unsafe {
                CreatePseudoConsole(
                    taille(colonnes, lignes),
                    HANDLE(clavier_lu.as_raw_handle()),
                    HANDLE(ecran_ecrit.as_raw_handle()),
                    0,
                )
            }
            .map_err(|e| format!("pseudo-console impossible : {e}"))?;
            let processus = match demarrer(poignee, commande, dossier) {
                Ok(processus) => processus,
                Err(e) => {
                    // SAFETY : la console vient d'être créée et n'a pas d'autre propriétaire.
                    unsafe { ClosePseudoConsole(poignee) };
                    return Err(e);
                }
            };
            // `clavier_lu` et `ecran_ecrit` se ferment ici : sans cela la fin du programme ne se verrait pas.
            let console = Self { poignee, processus };
            Ok((console, File::from(clavier), File::from(ecran)))
        }

        pub fn redimensionner(&self, colonnes: u16, lignes: u16) -> Result<(), String> {
            // SAFETY : la console vit tant que `self`.
            unsafe { ResizePseudoConsole(self.poignee, taille(colonnes, lignes)) }.map_err(|e| e.to_string())
        }
    }

    fn demarrer(console: HPCON, commande: &str, dossier: &Path) -> Result<OwnedHandle, String> {
        let echec = |e: windows::core::Error| format!("le terminal ne démarre pas : {e}");
        let mut octets = 0usize;
        // SAFETY : premier appel sans liste, qui ne fait que dire la place nécessaire (et « échoue » pour cela).
        let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &raw mut octets) };
        // Des `usize` pour l'alignement.
        let mut tampon = vec![0usize; octets.div_ceil(size_of::<usize>())];
        let liste = LPPROC_THREAD_ATTRIBUTE_LIST(tampon.as_mut_ptr().cast());
        // SAFETY : `tampon` a la taille annoncée et vit jusqu'à la fin de la fonction.
        unsafe { InitializeProcThreadAttributeList(Some(liste), 1, None, &raw mut octets) }.map_err(echec)?;

        let mut depart = STARTUPINFOEXW::default();
        depart.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(0);
        // Des poignées standard nulles : sinon le programme pourrait hériter de celles de l'appli, pas de la console.
        depart.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        depart.lpAttributeList = liste;
        let mut ligne: Vec<u16> = commande.encode_utf16().chain([0]).collect();
        let ici = dossier.to_string_lossy();
        let ici: Vec<u16> = ici
            .trim_start_matches(r"\\?\")
            .encode_utf16()
            .chain([0])
            .collect();
        let mut infos = PROCESS_INFORMATION::default();
        // SAFETY : l'attribut « pseudo-console » reçoit la poignée elle-même comme valeur ; la liste, la ligne de
        // commande (modifiable, comme l'exige l'API) et le dossier, finis par un zéro, vivent pendant les appels.
        let lance = unsafe {
            UpdateProcThreadAttribute(
                liste,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                Some(console.0 as *const core::ffi::c_void),
                size_of::<HPCON>(),
                None,
                None,
            )
            .and_then(|()| {
                CreateProcessW(
                    PCWSTR::null(),
                    Some(PWSTR(ligne.as_mut_ptr())),
                    None,
                    None,
                    false,
                    EXTENDED_STARTUPINFO_PRESENT,
                    None,
                    PCWSTR(ici.as_ptr()),
                    &raw const depart.StartupInfo,
                    &raw mut infos,
                )
            })
        };
        // SAFETY : la liste a été initialisée plus haut et ne sert plus.
        unsafe { DeleteProcThreadAttributeList(liste) };
        lance.map_err(echec)?;
        // SAFETY : après un lancement réussi, les deux poignées sont à nous.
        let (processus, _fil) = unsafe {
            (
                OwnedHandle::from_raw_handle(infos.hProcess.0 as RawHandle),
                OwnedHandle::from_raw_handle(infos.hThread.0 as RawHandle),
            )
        };
        // Le terminal s'arrête avec l'appli, même si elle plante.
        crate::chargement::rattacher_poignee(infos.hProcess)?;
        Ok(processus)
    }
}

#[cfg(not(windows))]
mod console {
    use std::fs::File;
    use std::path::Path;

    pub struct Console;

    impl Console {
        pub fn lancer(_: &str, _: &Path, _: u16, _: u16) -> Result<(Self, File, File), String> {
            Err("le terminal n'existe que sous Windows".to_owned())
        }
        pub fn redimensionner(&self, _: u16, _: u16) -> Result<(), String> {
            Ok(())
        }
    }
}

struct Terminal {
    console: console::Console,
    clavier: File,
    partage: Arc<Mutex<Partage>>,
}

impl Terminal {
    fn ouvrir(commande: &str, dossier: &Path, colonnes: u16, lignes: u16) -> Result<Self, String> {
        let (console, clavier, ecran) = console::Console::lancer(commande, dossier, colonnes, lignes)?;
        let partage = Arc::new(Mutex::new(Partage::default()));
        ecouter(ecran, partage.clone());
        Ok(Self {
            console,
            clavier,
            partage,
        })
    }

    fn ecrire(&mut self, texte: &str) -> Result<(), String> {
        self.clavier
            .write_all(texte.as_bytes())
            .map_err(|e| format!("le terminal ne reçoit plus : {e}"))
    }
}

static TERMINAUX: Mutex<BTreeMap<u64, Terminal>> = Mutex::new(BTreeMap::new());

/// Ferme le terminal d'une conversation et ce qu'il fait tourner.
pub fn fermer(conversation: u64) {
    let retire = verrou(&TERMINAUX).remove(&conversation);
    // Fermé hors du verrou : la pseudo-console peut attendre que sa sortie soit lue.
    drop(retire);
}

fn dossier_de(etat: &Etat, conversation: u64) -> Result<PathBuf, String> {
    let travail = conversations::lister(&etat.dossier)?
        .into_iter()
        .find(|c| c.id == conversation)
        .and_then(|c| c.dossier)
        .map(PathBuf::from)
        .filter(|d| d.is_dir());
    travail
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .ok_or_else(|| "le dossier de l'utilisateur est introuvable".to_owned())
}

/// Ouvre le terminal d'une conversation, ou le retrouve : rend ce qu'il a déjà affiché, la suite passe par `canal`.
#[tauri::command(async)]
pub fn terminal_ouvrir(
    etat: State<'_, Etat>,
    id: u64,
    colonnes: u16,
    lignes: u16,
    canal: Channel<String>,
) -> Result<String, String> {
    let fini = verrou(&TERMINAUX)
        .get(&id)
        .is_some_and(|t| verrou(&t.partage).fini);
    if fini {
        fermer(id);
    }
    let envoi: Envoi = Box::new(move |texte| {
        // Un onglet fermé ne reçoit plus rien : l'historique garde la suite.
        let _ = canal.send(texte);
    });
    let mut terminaux = verrou(&TERMINAUX);
    let terminal = match terminaux.entry(id) {
        Entry::Occupied(deja) => deja.into_mut(),
        Entry::Vacant(place) => {
            let commande = format!("\"{}\" -NoLogo", powershell::programme().display());
            let neuf = Terminal::ouvrir(&commande, &dossier_de(&etat, id)?, colonnes, lignes)?;
            journal::consigner(&etat.dossier, "terminal", "un terminal ouvert");
            place.insert(neuf)
        }
    };
    terminal.console.redimensionner(colonnes, lignes)?;
    let mut partage = verrou(&terminal.partage);
    partage.envoi = Some(envoi);
    Ok(partage.historique.clone())
}

/// Ce que l'utilisateur tape ou colle.
#[tauri::command(async)]
pub fn terminal_ecrire(id: u64, texte: String) -> Result<(), String> {
    verrou(&TERMINAUX)
        .get_mut(&id)
        .ok_or_else(|| "ce terminal est fermé".to_owned())?
        .ecrire(&texte)
}

#[tauri::command(async)]
pub fn terminal_taille(id: u64, colonnes: u16, lignes: u16) -> Result<(), String> {
    verrou(&TERMINAUX)
        .get(&id)
        .map_or(Ok(()), |t| t.console.redimensionner(colonnes, lignes))
}

#[tauri::command(async)]
pub fn terminal_fermer(id: u64) {
    fermer(id);
}

/// Ouvre un PowerShell administrateur dans sa propre fenêtre, après l'accord que Windows demande. L'appli n'y écrit
/// jamais rien.
#[tauri::command(async)]
#[allow(unsafe_code)]
pub fn ouvrir_powershell_admin(etat: State<'_, Etat>) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::{PCWSTR, w};

        let programme: Vec<u16> = powershell::programme()
            .as_os_str()
            .encode_wide()
            .chain([0])
            .collect();
        // SAFETY : les chaînes finissent par un zéro et vivent pendant l'appel.
        let code = unsafe {
            ShellExecuteW(
                None,
                w!("runas"),
                PCWSTR(programme.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // Au-delà de 32, c'est parti ; en deçà, un refus à l'invite de Windows ou une erreur.
        if code.0 as isize <= 32 {
            return Err("PowerShell administrateur non ouvert (refusé à l'invite de Windows ?)".to_owned());
        }
    }
    journal::consigner(
        &etat.dossier,
        "terminal",
        "PowerShell administrateur ouvert à part",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn un_caractere_coupe_attend_sa_suite() {
        let entier = "é✓".as_bytes();
        let mut attente = entier[..3].to_vec();
        assert_eq!(decoder(&mut attente), "é");
        attente.extend_from_slice(&entier[3..]);
        assert_eq!(decoder(&mut attente), "✓");
        let mut abime = vec![b'a', 0xff, b'b'];
        assert_eq!(decoder(&mut abime), "a\u{fffd}b");
        assert!(abime.is_empty());
    }

    #[test]
    fn l_historique_reste_borne() {
        let mut partage = Partage::default();
        for _ in 0..30 {
            partage.recevoir("é".repeat(5_000) + "\n");
        }
        assert!(partage.historique.len() <= HISTORIQUE_MAX);
        assert!(partage.historique.starts_with('é'));
    }

    #[test]
    #[cfg(windows)]
    fn un_vrai_powershell_repond_et_garde_son_dossier() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir(temp.path().join("dedans")).unwrap();
        let commande = format!("\"{}\" -NoLogo -NoProfile", powershell::programme().display());
        let mut terminal = Terminal::ouvrir(&commande, temp.path(), 120, 30).unwrap();
        let attendre = |terminal: &Terminal, quoi: &str| {
            let debut = Instant::now();
            while !verrou(&terminal.partage).historique.contains(quoi) {
                assert!(
                    debut.elapsed() < Duration::from_secs(60),
                    "pas de « {quoi} » : {:?}",
                    verrou(&terminal.partage).historique
                );
                thread::sleep(Duration::from_millis(100));
            }
        };
        attendre(&terminal, "PS ");
        terminal.ecrire("cd dedans\r").unwrap();
        // La réponse n'est pas dans ce qui est tapé : seul le programme peut l'écrire.
        terminal
            .ecrire("'ARIA-' + (Split-Path -Leaf (Get-Location)) + '-' + (6*7)\r")
            .unwrap();
        attendre(&terminal, "ARIA-dedans-42");
    }
}
