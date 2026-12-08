//! Le Linux isolé de l'agent : une distribution WSL « Aria-Pilote » à part. Les disques de Windows n'y sont pas
//! montés, ses programmes ne s'y lancent pas, et tout ce que fait l'agent passe par `enfermer.sh` : compte sans
//! privilège, ses propres processus, prises de Windows cachées, seul le dossier de sa conversation visible. Le réseau
//! est coupé, sauf commande acceptée.
//!
//! Un Linux WSL partage son noyau avec le reste de WSL : c'est une barrière, pas une machine virtuelle étanche.

pub mod web;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use aria_coeur::telechargement::{Attendu, telecharger, verifier as verifier_fichier};

use crate::agent::powershell::{suivre, verifier};

pub const NOM: &str = "Aria-Pilote";
/// Le script de préparation, envoyé à bash sans les retours chariot qu'un dépôt sous Windows peut ajouter.
const PREPARER: &str = include_str!("preparer.sh");
const FICHIER_MAX: u64 = 2 * 1024 * 1024;

/// L'image Debian officielle, telle que la liste de Microsoft la publie : source, taille et empreinte fixées ici.
pub fn image() -> Attendu {
    Attendu {
        adresse:
            "https://salsa.debian.org/debian/WSL/-/jobs/9606244/artifacts/raw/Debian_WSL_AMD64_v1.26.0.0.wsl"
                .to_owned(),
        taille: 89_228_801,
        sha256: "5ec7dc68216e75d1d4d4761474e99d8461a98d316537110314b137122a879e0f".to_owned(),
    }
}

/// `wsl.exe` de Windows, jamais un autre trouvé en chemin ; ses messages en UTF-8.
fn wsl() -> Command {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut commande = Command::new(PathBuf::from(windows).join(r"System32\wsl.exe"));
    commande.env("WSL_UTF8", "1").stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console.
        commande.creation_flags(0x0800_0000);
    }
    commande
}

fn texte_de(sortie: &std::process::Output) -> String {
    let mut texte = String::from_utf8_lossy(&sortie.stdout).into_owned();
    texte.push_str(&String::from_utf8_lossy(&sortie.stderr));
    texte.trim().to_owned()
}

/// La distribution de Pilote est-elle là ?
pub fn installee() -> bool {
    wsl().args(["--list", "--quiet"]).output().is_ok_and(|s| {
        String::from_utf8_lossy(&s.stdout)
            .lines()
            .any(|l| l.trim() == NOM)
    })
}

/// Donne un texte à l'entrée d'une commande, puis la ferme.
fn nourrir(enfant: &mut Child, contenu: &[u8]) -> Result<(), String> {
    match enfant.stdin.take() {
        Some(mut entree) => entree.write_all(contenu).map_err(|e| e.to_string()),
        None => Err("la commande n'a pas d'entrée".to_owned()),
    }
}

fn lancer(commande: &mut Command) -> Result<Child, String> {
    commande.spawn().map_err(|e| format!("WSL ne démarre pas : {e}"))
}

/// Lance un script en root dans la distribution, par son entrée standard : rien n'est réinterprété en chemin.
fn en_root(script: &str) -> Result<String, String> {
    let mut enfant = lancer(
        wsl()
            .args(["-d", NOM, "-u", "root", "--exec", "/bin/bash", "-s"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )?;
    nourrir(&mut enfant, script.replace('\r', "").as_bytes())?;
    let sortie = enfant.wait_with_output().map_err(|e| e.to_string())?;
    let texte = texte_de(&sortie);
    if sortie.status.success() {
        return Ok(texte);
    }
    let mut fin: Vec<&str> = texte.lines().rev().take(3).collect();
    fin.reverse();
    Err(fin.join(" · "))
}

/// Télécharge l'image si elle n'est pas déjà là, crée la distribution dans `emplacement`, puis la prépare.
pub fn installer(
    telechargements: &Path,
    emplacement: &Path,
    avancer: impl Fn(f64, &str),
    annulee: impl Fn() -> bool,
) -> Result<(), String> {
    if !installee() {
        let attendu = image();
        let fichier = telechargements.join("debian.wsl");
        if verifier_fichier(&fichier, &attendu).is_err() {
            let total = attendu.taille.max(1) as f64;
            telecharger(
                &attendu,
                &fichier,
                |recu, _| avancer(recu as f64 / total * 0.5, "téléchargement de Debian"),
                &annulee,
            )?;
        }
        avancer(0.5, "création de la distribution");
        let sortie = wsl()
            .args(["--install", "--from-file"])
            .arg(&fichier)
            .args(["--name", NOM, "--location"])
            .arg(emplacement)
            .arg("--no-launch")
            .output()
            .map_err(|e| format!("WSL ne démarre pas : {e}"))?;
        if !sortie.status.success() {
            return Err(format!("WSL a refusé la distribution : {}", texte_de(&sortie)));
        }
        // L'image a servi : la distribution est créée. Si elle reste, elle sera revérifiée.
        let _ = fs::remove_file(&fichier);
    }
    avancer(0.65, "préparation et outils");
    en_root(PREPARER)?;
    // La distribution redémarre au prochain appel, pour que `wsl.conf` s'applique. Déjà arrêtée : rien à faire.
    let _ = wsl().args(["--terminate", NOM]).output();
    Ok(())
}

/// Met à jour les paquets, sans changer de version majeure de Debian : les sources nomment la version installée.
pub fn mettre_a_jour() -> Result<String, String> {
    let sortie = en_root(
        // Le premier geste répare une mise à jour coupée en route.
        "set -eu\nexport DEBIAN_FRONTEND=noninteractive\ndpkg --configure -a\napt-get update -q\n\
         apt-get -y -q upgrade\napt-get clean\n",
    )?;
    Ok(resume_mise_a_jour(&sortie))
}

/// « 3 upgraded, 0 newly installed… » devient « 3 paquet(s) mis à jour ».
fn resume_mise_a_jour(sortie: &str) -> String {
    let nombre = sortie
        .lines()
        .find(|l| l.contains(" upgraded, "))
        .and_then(|l| l.split_whitespace().next())
        .and_then(|n| n.parse::<u32>().ok());
    match nombre {
        Some(0) => "Linux déjà à jour".to_owned(),
        Some(n) => format!("Linux : {n} paquet(s) mis à jour"),
        None => "Linux mis à jour".to_owned(),
    }
}

/// Retire la distribution et tout ce qu'elle contient.
pub fn retirer() -> Result<(), String> {
    let sortie = wsl()
        .args(["--unregister", NOM])
        .output()
        .map_err(|e| format!("WSL ne démarre pas : {e}"))?;
    if sortie.status.success() {
        Ok(())
    } else {
        Err(texte_de(&sortie))
    }
}

/// Efface le dossier d'une conversation supprimée. Sans distribution, il n'y a rien à faire.
pub fn effacer(conversation: u64) {
    if installee() {
        // Au pire, un dossier reste dans le Linux : l'identifiant n'est jamais repris.
        let _ = en_root(&format!("rm -rf -- /travail/{conversation}\n"));
    }
}

/// Le dossier d'une conversation dans le Linux.
fn travail(conversation: u64) -> String {
    format!("/travail/{conversation}")
}

/// Un nom relatif sûr à passer au Linux.
fn relatif(nom: &str) -> Result<&str, String> {
    let sain = !nom.contains('\\')
        && !nom.chars().any(char::is_control)
        && nom.split('/').all(|p| !p.is_empty() && p != "..");
    sain.then_some(nom)
        .ok_or_else(|| format!("nom refusé : « {nom} »"))
}

const ENFERMER: &str = include_str!("enfermer.sh");
/// Le programme d'une commande : le script arrive par l'entrée, lue en entier avant de s'exécuter sans entrée.
const COMMANDE: [&str; 3] = ["bash", "-c", "s=$(cat); exec bash -c \"$s\" </dev/null"];
const COPIE: Duration = Duration::from_secs(30);

/// Les arguments de `wsl` pour un programme de l'agent : ses propres processus et montages, pas de réseau sauf
/// demandé, et un délai tenu par le Linux lui-même, au cas où l'appli disparaîtrait.
fn arguments(conversation: u64, reseau: bool, delai: Duration, programme: &[&str]) -> Vec<String> {
    let mut a: Vec<String> = ["-d", NOM, "-u", "root", "--exec", "/usr/bin/timeout", "-k", "5"]
        .map(str::to_owned)
        .to_vec();
    a.push((delai.as_secs() + 10).to_string());
    a.extend(
        [
            "/usr/bin/unshare",
            "--mount",
            "--pid",
            "--fork",
            "--mount-proc",
            "--kill-child",
        ]
        .map(str::to_owned),
    );
    if !reseau {
        a.push("--net".to_owned());
    }
    a.extend(["--", "/bin/sh", "-c"].map(str::to_owned));
    a.push(ENFERMER.replace('\r', ""));
    a.push("sh".to_owned());
    a.push(travail(conversation));
    a.extend(programme.iter().map(|p| (*p).to_owned()));
    a
}

/// Arrête une commande : tuer `wsl.exe` ne suffit pas, les processus du Linux sont tués de l'intérieur.
fn arreter(enfant: &mut Child) {
    if matches!(enfant.try_wait(), Ok(Some(_))) {
        return;
    }
    // Une seule commande tourne à la fois : tout `unshare` est le sien.
    let _ = wsl()
        .args([
            "-d",
            NOM,
            "-u",
            "root",
            "--exec",
            "/usr/bin/pkill",
            "-KILL",
            "-x",
            "unshare",
        ])
        .output();
    let _ = enfant.kill();
    let _ = enfant.wait();
}

/// Exécute une commande bash dans le dossier de la conversation et rend sa sortie et son code.
pub fn executer(
    conversation: u64,
    script: &str,
    reseau: bool,
    delai: Duration,
    interrompre: impl Fn() -> bool,
) -> Result<String, String> {
    verifier(script)?;
    let mut enfant = lancer(
        wsl()
            .args(arguments(conversation, reseau, delai, &COMMANDE))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )?;
    if let Err(e) = crate::chargement::rattacher(&enfant)
        .and_then(|()| nourrir(&mut enfant, script.replace('\r', "").as_bytes()))
    {
        arreter(&mut enfant);
        return Err(e);
    }
    Ok(suivre(enfant, delai, interrompre, arreter, &|_| {}))
}

/// Copie un fichier du projet dans le dossier de la conversation.
pub fn deposer(conversation: u64, nom: &str, contenu: &[u8]) -> Result<(), String> {
    if contenu.len() as u64 > FICHIER_MAX {
        return Err("fichier trop gros".to_owned());
    }
    let cible = format!("./{}", relatif(nom)?);
    // Le chemin est un paramètre, jamais du texte interprété.
    let programme = [
        "sh",
        "-c",
        "mkdir -p -- \"$(dirname -- \"$1\")\" && cat > \"$1\"",
        "sh",
        &cible,
    ];
    let mut enfant = lancer(
        wsl()
            .args(arguments(conversation, false, COPIE, &programme))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped()),
    )?;
    nourrir(&mut enfant, contenu)?;
    let sortie = enfant.wait_with_output().map_err(|e| e.to_string())?;
    if sortie.status.success() {
        Ok(())
    } else {
        Err(texte_de(&sortie))
    }
}

/// Lit un fichier texte du dossier de la conversation.
pub fn lire(conversation: u64, nom: &str) -> Result<String, String> {
    let source = format!("./{}", relatif(nom)?);
    let mut enfant = lancer(
        wsl()
            .args(arguments(conversation, false, COPIE, &["cat", "--", &source]))
            .stdout(Stdio::piped())
            .stderr(Stdio::null()),
    )?;
    let mut octets = Vec::new();
    if let Some(sortie) = enfant.stdout.take() {
        sortie
            .take(FICHIER_MAX + 1)
            .read_to_end(&mut octets)
            .map_err(|e| e.to_string())?;
    }
    if octets.len() as u64 > FICHIER_MAX {
        arreter(&mut enfant);
        return Err("fichier trop gros".to_owned());
    }
    if !enfant.wait().is_ok_and(|s| s.success()) {
        return Err(format!("{nom} : introuvable dans le Linux"));
    }
    if octets.contains(&0) {
        return Err("ce n'est pas un fichier texte".to_owned());
    }
    String::from_utf8(octets).map_err(|_| "ce fichier n'est pas en UTF-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::powershell::DELAI;

    #[test]
    fn une_commande_est_toujours_enfermee_et_sans_reseau_d_office() {
        let sans = arguments(3, false, DELAI, &COMMANDE);
        assert!(sans.iter().any(|a| a == "--net") && sans.iter().any(|a| a == "--pid"));
        assert!(sans.iter().any(|a| a == "/travail/3"));
        assert!(!arguments(3, true, DELAI, &COMMANDE).iter().any(|a| a == "--net"));
        for attendu in [
            "cacher /run/WSL",
            "cacher /mnt/wslg",
            "tmpfs /tmp",
            "setpriv --reuid=pilote",
        ] {
            assert!(ENFERMER.contains(attendu), "{attendu}");
        }
    }

    #[test]
    fn la_preparation_coupe_les_disques_et_les_programmes_de_windows() {
        let script = PREPARER.replace('\r', "");
        for attendu in ["[automount]\nenabled = false", "[interop]\nenabled = false"] {
            assert!(script.contains(attendu), "{attendu}");
        }
    }

    #[test]
    fn un_nom_qui_sort_du_dossier_est_refuse() {
        assert!(relatif("src/a.py").is_ok());
        for nom in ["", "/etc/passwd", "../x", "a/../../x", "a//b", "a\\b", "a\nb"] {
            assert!(relatif(nom).is_err(), "{nom:?}");
        }
    }

    #[test]
    fn le_bilan_de_mise_a_jour_se_lit_dans_apt() {
        let apt = "x\n52 upgraded, 0 newly installed, 0 to remove.";
        assert_eq!(resume_mise_a_jour(apt), "Linux : 52 paquet(s) mis à jour");
        assert_eq!(
            resume_mise_a_jour("0 upgraded, 0 newly installed."),
            "Linux déjà à jour"
        );
        assert_eq!(resume_mise_a_jour("rien"), "Linux mis à jour");
    }

    /// Sur la vraie distribution : `cargo test -p aria-pilote linux -- --ignored`.
    #[test]
    #[ignore = "demande la distribution WSL « Aria-Pilote »"]
    fn sur_la_vraie_distribution_la_commande_reste_enfermee() {
        assert!(installee());
        let essai = |script: &str, reseau| executer(999, script, reseau, DELAI, || false).unwrap();
        let s = essai(
            "id -un; pwd; ls /mnt/c 2>/dev/null | wc -l; ls /run/WSL 2>&1; command -v cmd.exe || echo sans-cmd",
            false,
        );
        assert!(s.starts_with("pilote\n/travail/999\n0\n"), "{s}");
        assert!(s.contains("Permission denied") && s.contains("sans-cmd"), "{s}");
        let reseau = "python3 -c 'import socket;socket.create_connection((\"deb.debian.org\",443),5);print(\"relié\")'";
        assert!(!essai(reseau, false).contains("relié\n"));
        assert!(essai(reseau, true).contains("relié\n"));

        // Aucune prise (écran, presse-papiers, micro, interopérabilité), avec ou sans réseau.
        let prises = "find / -type s 2>/dev/null | wc -l; grep -c '@.*X11' /proc/net/unix";
        for avec in [false, true] {
            let s = essai(prises, avec);
            assert!(s.starts_with("0\n0\n"), "réseau {avec} : {s}");
        }
        // Les dossiers des autres conversations sont cachés, et /tmp ne passe pas d'une commande à l'autre.
        deposer(998, "secret.txt", b"x").unwrap();
        assert!(essai("ls /travail; touch /tmp/reste", false).starts_with("999\n"));
        assert!(essai("ls /tmp/reste 2>/dev/null || echo propre", false).contains("propre"));
        essai("ln -s /travail/998/secret.txt lien", false);
        assert!(lire(999, "lien").is_err());

        deposer(999, "d é/a b.py", b"print(40 + 2)\n").unwrap();
        assert!(essai("python3 'd é/a b.py' > r.txt", false).ends_with("[code de sortie 0]"));
        assert_eq!(lire(999, "r.txt").unwrap(), "42\n");
        assert!(lire(999, "absent").is_err());

        // Un processus laissé en arrière-plan ne survit pas à la commande.
        essai("setsid nohup sleep 300 >/dev/null 2>&1 & disown; true", false);
        assert!(essai("pgrep -x sleep || echo aucun", false).contains("aucun"));
        // Une commande qui dure trop est tuée jusque dans le Linux.
        let lente = executer(999, "sleep 300", false, Duration::from_secs(3), || false).unwrap();
        assert!(lente.contains("arrêtée après 3 secondes"), "{lente}");
        let restants = en_root("pgrep -x sleep || echo aucun").unwrap();
        assert!(restants.contains("aucun"), "{restants}");
        en_root("rm -rf /travail/998 /travail/999").unwrap();
    }
}
