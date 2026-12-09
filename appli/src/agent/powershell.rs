//! Exécuter une commande que l'utilisateur vient d'accepter. Ce qui s'exécute est ce qui a été montré : la commande
//! passe encodée à PowerShell, sans réinterprétation, et les caractères qui pourraient la maquiller sont refusés.
//!
//! Une commande n'est pas enfermée dans le dossier de travail : l'accord est la seule barrière.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const COMMANDE_MAX: usize = 8_000;
const SORTIE_MAX: usize = 30_000;
/// Le délai des essais ; l'appli prend celui des réglages.
#[cfg(test)]
pub const DELAI: Duration = Duration::from_secs(5 * 60);

/// Refuse ce que l'écran ne montrerait pas fidèlement : caractères invisibles ou qui changent le sens de lecture.
pub fn verifier(commande: &str) -> Result<(), String> {
    if commande.trim().is_empty() {
        return Err("commande vide".to_owned());
    }
    if commande.len() > COMMANDE_MAX {
        return Err("commande trop longue : écris un script avec ecrire_fichier".to_owned());
    }
    let cache = |c: char| {
        (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    if commande.chars().any(cache) {
        return Err("la commande contient des caractères invisibles".to_owned());
    }
    Ok(())
}

/// PowerShell 7 s'il est installé pour tout le PC, sinon celui de Windows : jamais un `powershell` trouvé en chemin.
pub fn programme() -> PathBuf {
    let sept = std::env::var_os("ProgramFiles")
        .map(|p| PathBuf::from(p).join("PowerShell").join("7").join("pwsh.exe"))
        .filter(|p| p.is_file());
    sept.unwrap_or_else(|| {
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(windows).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
    })
}

/// Des octets en base64.
pub fn base64(octets: &[u8]) -> String {
    const LETTRES: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut sortie = String::with_capacity(octets.len().div_ceil(3) * 4);
    for bloc in octets.chunks(3) {
        let n = bloc
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &o)| n | u32::from(o) << (16 - 8 * i));
        for i in 0..4 {
            let lettre = LETTRES
                .get((n >> (18 - 6 * i)) as usize & 63)
                .copied()
                .unwrap_or(b'=');
            sortie.push(if i <= bloc.len() { char::from(lettre) } else { '=' });
        }
    }
    sortie
}

/// La forme qu'attend `-EncodedCommand` : base64 de l'UTF-16.
fn encoder(texte: &str) -> String {
    base64(
        &texte
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<u8>>(),
    )
}

/// Lit un flux dans le tampon commun, en s'arrêtant de garder au-delà de la limite.
fn recueillir(mut flux: impl Read + Send + 'static, tampon: Arc<Mutex<Vec<u8>>>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut morceau = [0u8; 4096];
        // Le flux est lu jusqu'au bout même plein : sinon la commande resterait bloquée à écrire.
        while let Ok(lu) = flux.read(&mut morceau) {
            if lu == 0 {
                break;
            }
            let mut garde = tampon.lock().unwrap_or_else(PoisonError::into_inner);
            let place = (SORTIE_MAX + 1).saturating_sub(garde.len());
            garde.extend(morceau.iter().take(lu.min(place)));
        }
    })
}

/// Arrête la commande et tout ce qu'elle a lancé.
pub fn arreter(enfant: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        // Déjà finie : taskkill échoue, et il n'y a rien à faire.
        let _ = Command::new(PathBuf::from(windows).join(r"System32\taskkill.exe"))
            .args(["/T", "/F", "/PID", &enfant.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = enfant.kill();
    let _ = enfant.wait();
}

/// Le processus PowerShell d'une commande, sans profil, avec ses deux flux à lire. Pas encore lancé.
pub fn preparer(commande: &str, dossier: &Path) -> Result<Command, String> {
    verifier(commande)?;
    // Réglages de la console seulement : accents lisibles, pas de barre de progression dans la sortie.
    let preambule = "$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.Encoding]::UTF8;";
    let mut processus = Command::new(programme());
    processus
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-OutputFormat",
            "Text",
            "-EncodedCommand",
        ])
        .arg(encoder(&format!("{preambule}\n{commande}")))
        // Un chemin « \\?\C:\… » gênerait PowerShell.
        .current_dir(dossier.to_string_lossy().trim_start_matches(r"\\?\"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console.
        processus.creation_flags(0x0800_0000);
    }
    Ok(processus)
}

/// Exécute `commande` dans `dossier` et rend sa sortie et son code, au plus pendant `delai` ; `interrompre` est lu
/// pendant qu'elle tourne, et `montrer` reçoit sa sortie au fil de l'eau.
pub fn executer(
    commande: &str,
    dossier: &Path,
    delai: Duration,
    interrompre: impl Fn() -> bool,
    montrer: &dyn Fn(&str),
) -> Result<String, String> {
    let mut enfant = preparer(commande, dossier)?
        .spawn()
        .map_err(|e| format!("PowerShell ne démarre pas : {e}"))?;
    if let Err(e) = crate::chargement::rattacher(&enfant) {
        arreter(&mut enfant);
        return Err(e);
    }
    Ok(suivre(enfant, delai, interrompre, arreter, montrer))
}

/// Ce qui est arrivé depuis `deja` octets, sans couper un caractère.
fn nouveau(octets: &[u8], deja: &mut usize) -> Option<String> {
    let reste = octets.get(*deja..).filter(|r| !r.is_empty())?;
    let entier = match std::str::from_utf8(reste) {
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        _ => reste.len(),
    };
    *deja += entier;
    (entier > 0).then(|| String::from_utf8_lossy(&reste[..entier]).into_owned())
}

/// Recueille la sortie d'une commande lancée avec ses deux flux, jusqu'à sa fin, `delai` ou une interruption ;
/// `arreter` la tue alors avec ce qu'elle a lancé. Rend la sortie, bornée, suivie de la façon dont elle a fini.
pub fn suivre(
    mut enfant: std::process::Child,
    delai: Duration,
    interrompre: impl Fn() -> bool,
    arreter: impl Fn(&mut std::process::Child),
    montrer: &dyn Fn(&str),
) -> String {
    let tampon = Arc::new(Mutex::new(Vec::new()));
    let lecteurs = [
        enfant.stdout.take().map(|f| recueillir(f, Arc::clone(&tampon))),
        enfant.stderr.take().map(|f| recueillir(f, Arc::clone(&tampon))),
    ];
    let limite = Instant::now() + delai;
    let mut montres = 0;
    let fin = loop {
        let neuf = nouveau(
            &tampon.lock().unwrap_or_else(PoisonError::into_inner),
            &mut montres,
        );
        if let Some(texte) = neuf {
            montrer(&texte);
        }
        match enfant.try_wait() {
            Ok(Some(statut)) => break format!("code de sortie {}", statut.code().unwrap_or(-1)),
            Ok(None) if interrompre() => break "arrêtée par l'utilisateur".to_owned(),
            Ok(None) if Instant::now() >= limite => {
                break format!("arrêtée après {} secondes", delai.as_secs());
            }
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(e) => break format!("suivi impossible : {e}"),
        }
    };
    arreter(&mut enfant);
    for lecteur in lecteurs.into_iter().flatten() {
        let _ = lecteur.join();
    }
    let octets = tampon.lock().unwrap_or_else(PoisonError::into_inner);
    let coupee = octets.len() > SORTIE_MAX;
    let texte = String::from_utf8_lossy(&octets[..octets.len().min(SORTIE_MAX)]).into_owned();
    let suite = if coupee { "\n[sortie coupée]" } else { "" };
    format!("{}{suite}\n[{fin}]", texte.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_base64_est_celui_de_powershell() {
        // « dir » en UTF-16 : la valeur que donne [Convert]::ToBase64String.
        assert_eq!(encoder("dir"), "ZABpAHIA");
        assert_eq!(encoder("a"), "YQA=");
        assert_eq!(encoder("ab"), "YQBiAA==");
    }

    #[test]
    fn une_commande_maquillee_ou_vide_est_refusee() {
        assert!(verifier("Get-Date\nGet-Host").is_ok());
        for mauvaise in ["", "   ", "dir\u{202e}txt", "dir\u{200b}", "a\u{7}"] {
            assert!(verifier(mauvaise).is_err(), "{mauvaise:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn la_sortie_et_le_code_reviennent_dans_le_dossier_voulu() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(temp.path().join("là.txt"), "x").unwrap();
        let sortie = executer(
            "(Get-ChildItem).Name; 'é'; exit 3",
            temp.path(),
            DELAI,
            || false,
            &|_| {},
        )
        .unwrap();
        assert!(sortie.contains("là.txt") && sortie.contains('é'), "{sortie}");
        assert!(sortie.ends_with("[code de sortie 3]"), "{sortie}");
    }

    #[test]
    fn un_caractere_coupe_attend_sa_suite() {
        let entier = "aé".as_bytes();
        let mut deja = 0;
        assert_eq!(nouveau(&entier[..2], &mut deja).as_deref(), Some("a"));
        assert_eq!(nouveau(&entier[..2], &mut deja), None);
        assert_eq!(nouveau(entier, &mut deja).as_deref(), Some("é"));
        assert_eq!(nouveau(entier, &mut deja), None);
    }

    #[cfg(windows)]
    #[test]
    fn une_commande_trop_longue_a_finir_est_arretee() {
        let temp = tempfile::tempdir().unwrap();
        let debut = Instant::now();
        let sortie = executer(
            "Start-Sleep 60",
            temp.path(),
            Duration::from_secs(2),
            || false,
            &|_| {},
        )
        .unwrap();
        assert!(sortie.contains("arrêtée après 2 secondes"), "{sortie}");
        assert!(debut.elapsed() < Duration::from_secs(30));
    }
}
