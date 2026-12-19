//! Lancer `llama-server` sur un modèle : sur la boucle locale seulement, avec une clé neuve à chaque chargement, sans
//! sa page web. Le moteur est rattaché à un « job » de Windows : il s'arrête avec l'appli, même si elle plante.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use aria_coeur::http::{self, ureq::Agent};

use crate::modeles::fiche;

pub const PORT: u16 = 8701;

/// `STATUS_DLL_NOT_FOUND` (`0xC0000135`) : Windows n'a pas trouvé une bibliothèque dont le programme a besoin.
const BIBLIOTHEQUE_ABSENTE: i32 = -1_073_741_515;

/// Ce qu'il faut pour lancer un modèle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Demande {
    /// Le dossier de la version du moteur à lancer.
    pub moteur: PathBuf,
    pub modele: PathBuf,
    /// Le fichier de vision rangé à côté du modèle, s'il y en a un.
    pub vision: Option<PathBuf>,
    pub contexte: u32,
    /// Les réglages choisis pour ce modèle, déjà en arguments.
    pub reglages: Vec<String>,
    /// Ce que le moteur écrit, réécrit à chaque chargement.
    pub journal: PathBuf,
}

/// Le fichier de vision rangé dans le même dossier que le modèle.
pub fn vision_de(modele: &Path) -> Option<PathBuf> {
    let mut trouves: Vec<PathBuf> = fs::read_dir(modele.parent()?)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let nom = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            nom.contains("mmproj") && nom.ends_with(".gguf")
        })
        .collect();
    trouves.sort();
    trouves.into_iter().next()
}

/// Les arguments du serveur. La clé n'y est pas : elle passe par l'environnement. La répartition entre la carte
/// graphique et la mémoire est laissée au moteur (`--fit`, actif d'office).
pub fn arguments(demande: &Demande) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = vec![
        "--model".into(),
        demande.modele.clone().into(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        PORT.to_string().into(),
        "--ctx-size".into(),
        demande.contexte.to_string().into(),
        "--no-webui".into(),
        "--no-slots".into(),
        "--offline".into(),
    ];
    // Le nom que le moteur donne au modèle (`/v1/models`) : le nom du fichier, jamais son chemin, que le serveur local
    // montrerait sinon aux programmes qui le lisent.
    if let Some(nom) = demande.modele.file_stem() {
        arguments.push("--alias".into());
        arguments.push(nom.to_owned());
    }
    arguments.extend(demande.reglages.iter().map(OsString::from));
    if let Some(vision) = &demande.vision {
        arguments.push("--mmproj".into());
        arguments.push(vision.clone().into());
    }
    arguments
}

/// Les options que ce moteur annonce dans son aide ; vide si elle ne se lit pas. Lue une fois par version.
pub fn options(moteur: &Path) -> HashSet<String> {
    static LUES: Mutex<BTreeMap<PathBuf, HashSet<String>>> = Mutex::new(BTreeMap::new());
    let deja = LUES.lock().ok().and_then(|l| l.get(moteur).cloned());
    if let Some(options) = deja {
        return options;
    }
    let mut commande = Command::new(moteur.join("llama-server.exe"));
    commande.arg("--help").current_dir(moteur).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        commande.creation_flags(0x0800_0000);
    }
    let Ok(sortie) = commande.output() else {
        return HashSet::new();
    };
    let aide = [sortie.stdout, sortie.stderr].concat();
    let options = fiche::options_de_l_aide(&String::from_utf8_lossy(&aide));
    if !options.is_empty()
        && let Ok(mut lues) = LUES.lock()
    {
        lues.insert(moteur.to_owned(), options.clone());
    }
    options
}

/// Une clé de 32 octets tirés au hasard, en hexadécimal.
pub fn nouvelle_cle() -> Result<String, String> {
    let mut octets = [0u8; 32];
    getrandom::fill(&mut octets).map_err(|e| format!("tirage de la clé impossible : {e}"))?;
    Ok(octets.iter().map(|o| format!("{o:02x}")).collect())
}

/// Lance le serveur, sans attendre qu'il soit prêt.
pub fn lancer(demande: &Demande, cle: &str) -> Result<Child, String> {
    // Un autre programme sur le port répondrait à notre place.
    TcpListener::bind(("127.0.0.1", PORT))
        .map(drop)
        .map_err(|_| format!("le port {PORT} est déjà pris par un autre programme"))?;
    if let Some(parent) = demande.journal.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let journal =
        File::create(&demande.journal).map_err(|e| format!("{} : {e}", demande.journal.display()))?;
    let erreurs = journal.try_clone().map_err(|e| e.to_string())?;
    let mut commande = Command::new(demande.moteur.join("llama-server.exe"));
    commande
        .args(arguments(demande))
        .env("LLAMA_API_KEY", cle)
        .current_dir(&demande.moteur)
        .stdin(Stdio::null())
        .stdout(journal)
        .stderr(erreurs);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console.
        commande.creation_flags(0x0800_0000);
    }
    let mut enfant = commande
        .spawn()
        .map_err(|e| format!("le moteur ne démarre pas : {e}"))?;
    if let Err(e) = rattacher(&enfant) {
        // Sans le job, le moteur pourrait survivre à l'appli et garder la mémoire vidéo : on ne le laisse pas tourner.
        arreter(&mut enfant);
        return Err(e);
    }
    Ok(enfant)
}

/// Arrête le serveur et attend sa fin : la mémoire vidéo est alors rendue.
pub fn arreter(enfant: &mut Child) {
    // Il peut s'être déjà arrêté : il n'y a alors rien à faire.
    let _ = enfant.kill();
    let _ = enfant.wait();
}

/// Le serveur répond-il qu'il est prêt ? Pendant le chargement il répond 503.
pub fn pret() -> bool {
    // La boucle locale, en HTTP : rien ne sort du PC, et aucun TLS n'est en jeu. Le reste de la configuration du
    // socle est gardé.
    let client: Agent = http::configuration()
        .https_only(false)
        .timeout_global(Some(Duration::from_secs(2)))
        .proxy(None)
        .build()
        .into();
    client
        .get(format!("http://127.0.0.1:{PORT}/health"))
        .call()
        .is_ok_and(|r| r.status().as_u16() == 200)
}

/// Pourquoi le moteur s'est arrêté pendant le chargement, d'après son code de sortie et ce qu'il a écrit.
pub fn raison_d_arret(code: Option<i32>, journal: &Path) -> String {
    // Le moteur s'arrête alors avant d'écrire quoi que ce soit : seul son code de sortie le dit.
    if code == Some(BIBLIOTHEQUE_ABSENTE) {
        return "une bibliothèque manque au moteur, sans doute Visual C++ : installe-le depuis \
                https://aka.ms/vs/17/release/vc_redist.x64.exe (Microsoft), puis recharge le modèle"
            .to_owned();
    }
    raison(journal)
}

/// Ce que le Journal dit d'un chargement raté. Une raison tirée du moteur cite ce qu'il a écrit, dont le fichier du
/// modèle : seules les raisons écrites d'avance par l'appli y vont entières.
pub fn echec_pour_le_journal(raison: &str) -> String {
    let ecrite_d_avance = ["une bibliothèque manque au moteur", "le port ", "chargement "]
        .iter()
        .any(|debut| raison.starts_with(debut));
    if ecrite_d_avance {
        format!("chargement raté : {raison}")
    } else {
        "chargement raté : la raison est à l'écran et dans cache\\moteur.log".to_owned()
    }
}

/// Les dernières lignes du moteur qui disent ce qui n'a pas marché.
fn raison(journal: &Path) -> String {
    let mut octets = Vec::new();
    if let Ok(mut fichier) = File::open(journal) {
        // Une lecture coupée donne ce qui a pu être lu.
        let _ = fichier.read_to_end(&mut octets);
    }
    extraire_raison(&String::from_utf8_lossy(&octets))
}

fn extraire_raison(texte: &str) -> String {
    let lignes: Vec<&str> = texte.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let parlantes: Vec<&str> = lignes
        .iter()
        .copied()
        .filter(|l| {
            let l = l.to_lowercase();
            l.contains("error") || l.contains("failed") || l.contains("unable")
        })
        .collect();
    let choisies = if parlantes.is_empty() { lignes } else { parlantes };
    let debut = choisies.len().saturating_sub(3);
    let fin: Vec<String> = choisies
        .into_iter()
        .skip(debut)
        .map(|l| l.chars().take(200).collect())
        .collect();
    if fin.is_empty() {
        "le moteur n'a rien dit".to_owned()
    } else {
        fin.join(" · ")
    }
}

/// Rattache le moteur au job de l'appli, que Windows ferme avec elle en arrêtant ce qu'il contient.
#[cfg(windows)]
pub fn rattacher(enfant: &Child) -> Result<(), String> {
    use std::os::windows::io::AsRawHandle;
    rattacher_poignee(windows::Win32::Foundation::HANDLE(enfant.as_raw_handle()))
}

/// La même chose pour un processus lancé sans passer par la bibliothèque standard. La poignée doit être valide.
#[cfg(windows)]
#[allow(unsafe_code)]
pub fn rattacher_poignee(poignee: windows::Win32::Foundation::HANDLE) -> Result<(), String> {
    use std::sync::OnceLock;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows::core::PCWSTR;

    // La poignée est gardée tant que l'appli vit, comme un nombre : Windows la ferme à la fin du processus.
    static JOB: OnceLock<Result<usize, String>> = OnceLock::new();
    let job = JOB.get_or_init(|| {
        let mut limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limites.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY : un job anonyme ; `limites` vit pendant l'appel et la taille donnée est celle de son type.
        unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null()).map_err(|e| e.to_string())?;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limites).cast(),
                u32::try_from(size_of_val(&limites)).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            Ok(job.0 as usize)
        }
    });
    let job = job
        .clone()
        .map_err(|e| format!("arrêt avec l'appli impossible : {e}"))?;
    // SAFETY : le job vit tant que l'appli ; la poignée du processus est valide, à la charge de l'appelant.
    unsafe {
        AssignProcessToJobObject(HANDLE(job as *mut _), poignee)
            .map_err(|e| format!("arrêt avec l'appli impossible : {e}"))
    }
}

#[cfg(not(windows))]
pub fn rattacher(_enfant: &Child) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demande(vision: Option<PathBuf>) -> Demande {
        Demande {
            moteur: PathBuf::from("m"),
            modele: PathBuf::from("modele.gguf"),
            vision,
            contexte: 8192,
            reglages: Vec::new(),
            journal: PathBuf::from("j.log"),
        }
    }

    fn textes(d: &Demande) -> Vec<String> {
        arguments(d)
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn le_serveur_reste_sur_la_boucle_locale_sans_page_web_ni_cle_visible() {
        let a = textes(&demande(None));
        let apres = |cle: &str| {
            a.iter()
                .position(|x| x == cle)
                .and_then(|i| a.get(i + 1))
                .cloned()
        };
        assert_eq!(apres("--host").as_deref(), Some("127.0.0.1"));
        assert_eq!(apres("--ctx-size").as_deref(), Some("8192"));
        assert!(a.contains(&"--no-webui".to_owned()));
        // Le moteur nomme le modèle par son fichier, sans dossier ni extension.
        assert_eq!(apres("--alias").as_deref(), Some("modele"));
        assert!(!a.iter().any(|x| x.contains("api-key") || x == "--mmproj"));
        assert!(textes(&demande(Some("v.gguf".into()))).contains(&"--mmproj".to_owned()));
    }

    #[test]
    fn la_vision_se_cherche_a_cote_du_modele() {
        let temp = tempfile::tempdir().unwrap();
        let modele = temp.path().join("m.gguf");
        assert_eq!(vision_de(&modele), None);
        fs::write(temp.path().join("mmproj-m.gguf"), b"x").unwrap();
        assert_eq!(vision_de(&modele), Some(temp.path().join("mmproj-m.gguf")));
    }

    #[test]
    fn chaque_cle_est_neuve() {
        let (a, b) = (nouvelle_cle().unwrap(), nouvelle_cle().unwrap());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
    }

    #[test]
    fn la_raison_d_un_echec_garde_les_lignes_qui_parlent() {
        let journal = "load: ok\nerror: out of memory\nbla\nfailed to load model\n";
        assert_eq!(
            extraire_raison(journal),
            "error: out of memory · failed to load model"
        );
        assert_eq!(extraire_raison(""), "le moteur n'a rien dit");
    }

    #[test]
    fn une_bibliotheque_absente_dit_quoi_installer() {
        let temp = tempfile::tempdir().unwrap();
        let journal = temp.path().join("moteur.log");
        fs::write(&journal, "").unwrap();
        // 0xC0000135, STATUS_DLL_NOT_FOUND : le code vu sur un Windows sans Visual C++.
        let dite = raison_d_arret(Some(-1_073_741_515), &journal);
        assert!(dite.contains("Visual C++"), "{dite}");
        assert!(
            dite.contains("https://aka.ms/vs/17/release/vc_redist.x64.exe"),
            "{dite}"
        );
        assert_eq!(raison_d_arret(Some(1), &journal), "le moteur n'a rien dit");
        assert_eq!(raison_d_arret(None, &journal), "le moteur n'a rien dit");
    }

    #[test]
    fn le_journal_ne_reprend_pas_ce_que_le_moteur_dit_du_modele() {
        let dite = echec_pour_le_journal("error loading model: D:\\Modeles\\mon-modele.gguf");
        assert!(!dite.contains("mon-modele"), "{dite}");
        assert!(dite.contains("moteur.log"), "{dite}");
        let port = "le port 8701 est déjà pris par un autre programme";
        assert!(echec_pour_le_journal(port).ends_with(port));
    }
}
