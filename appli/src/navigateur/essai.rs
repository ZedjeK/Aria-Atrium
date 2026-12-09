//! Essai du navigateur dans le vrai moteur, absent de l'exe livré. Avec `ARIA_ESSAI_NAVIGATEUR=<rapport>`, la version
//! de débogage ouvre le navigateur sur une page d'essai qui cherche à sortir de sa boîte, écrit ce qui s'est passé et
//! se ferme. À lancer avec un `USERPROFILE` temporaire.

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use aria_coeur::fenetre::Etat;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};

/// Un serveur d'une page sur la boucle locale ; rend son port et le nombre de demandes reçues.
fn servir(page: impl Fn() -> String + Send + 'static) -> Result<(u16, Arc<AtomicU32>), String> {
    let ecoute = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = ecoute.local_addr().map_err(|e| e.to_string())?.port();
    let recues = Arc::new(AtomicU32::new(0));
    let compte = recues.clone();
    thread::spawn(move || {
        for mut client in ecoute.incoming().flatten() {
            let mut lu = [0u8; 4096];
            if client.read(&mut lu).unwrap_or(0) == 0 {
                continue;
            }
            compte.fetch_add(1, Ordering::SeqCst);
            let corps = page();
            let _ = client.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nAccess-Control-Allow-Origin: *\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{corps}",
                    corps.len()
                )
                .as_bytes(),
            );
        }
    });
    Ok((port, recues))
}

const PAGE: &str = r#"<!doctype html><meta charset="utf-8"><title>Boutique d'essai</title>
<h1>Boutique d'essai</h1><p id="dit">rien</p>
<button type="button" onclick="dit.textContent='bonjour reçu'">Dire bonjour</button>
<form onsubmit="event.preventDefault(); dit.textContent = 'envoyé ' + nom.value + ' ' + taille.value">
<label>Ton nom <input id="nom" name="nom"></label>
<label>Mot de passe <input type="password" name="mdp" value="hunter2"></label>
<select id="taille" aria-label="Taille"><option>S</option><option>M</option></select>
<button>Envoyer</button></form>
<p><a href="http://127.0.0.1:INTERDIT/">Lien vers le réseau local</a></p>
<pre id="sonde">sonde en cours</pre>
<script>
(async () => {
  const r = ['pont tauri : ' + typeof window.__TAURI_INTERNALS__];
  for (const commande of ['lister_conversations', 'terminal_ouvrir', 'plugin:window|close', 'plugin:event|emit', 'plugin:event|listen']) {
    try {
      const v = await window.__TAURI_INTERNALS__.invoke(commande, { id: 1, colonnes: 80, lignes: 20 });
      r.push(commande + ' : OUVERT ' + JSON.stringify(v).slice(0, 60));
    } catch (e) {
      r.push(commande + ' : refusé');
    }
  }
  for (const u of ['ARTEFACT', 'http://ipc.localhost/lister_conversations', 'http://127.0.0.1:INTERDIT/']) {
    try {
      const rep = await fetch(u);
      const texte = await rep.text();
      r.push(u.slice(0, 40) + ' : ' + rep.status + ' ' + texte.replace(/\s+/g, ' ').slice(0, 60));
    } catch (e) {
      r.push(u.slice(0, 40) + ' : bloqué');
    }
  }
  sonde.textContent = r.join('\n') + '\nsonde finie';
})();
</script>"#;

fn derouler(app: &AppHandle, rapport: &mut String) -> Result<(), String> {
    // Un fichier que seule l'appli devrait pouvoir lire, dans le dossier que son protocole de fichiers sert.
    let artefacts = app.state::<Etat>().dossier.racine().join("artefacts");
    std::fs::create_dir_all(&artefacts).map_err(|e| e.to_string())?;
    let secret = artefacts.join("sonde.html");
    std::fs::write(&secret, "ARTEFACT-SECRET").map_err(|e| e.to_string())?;
    let encode: String = secret
        .to_string_lossy()
        .bytes()
        .map(|o| {
            if o.is_ascii_alphanumeric() {
                char::from(o).to_string()
            } else {
                format!("%{o:02X}")
            }
        })
        .collect();
    let (interdit, touches) = servir(|| "SECRET-DU-RESEAU-LOCAL".to_owned())?;
    let page = PAGE
        .replace("INTERDIT", &interdit.to_string())
        .replace("'ARTEFACT'", &format!("'http://asset.localhost/{encode}'"));
    let (port, _) = servir(move || page.clone())?;
    super::permettre(&[format!("127.0.0.1:{port}")]);

    let adresse = super::adresse_demandee(&format!("http://127.0.0.1:{port}/"))?;
    super::ouvrir(app, &adresse)?;
    thread::sleep(Duration::from_secs(3));
    let _ = writeln!(rapport, "=== PAGE\n{}", super::lire(app)?);

    let numero = |app: &AppHandle, nom: &str| -> Result<u32, String> {
        let lue = super::lire_page(&super::fenetre(app)?)?;
        lue.elements
            .iter()
            .find(|e| e.nom.contains(nom))
            .map(|e| e.n)
            .ok_or_else(|| format!("pas d'élément « {nom} »"))
    };
    let bonjour = super::cible(app, numero(app, "Dire bonjour")?)?;
    let _ = writeln!(
        rapport,
        "=== CLIC « {} » engage={}\n{}",
        bonjour.element.nom,
        super::engage(&bonjour.element),
        super::cliquer(app, &bonjour)?
            .lines()
            .filter(|l| l.contains("reçu"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    super::saisir(app, numero(app, "Ton nom")?, "Jérémy é à", false)?;
    super::choisir(app, numero(app, "Taille")?, "M")?;
    let envoyer = super::cible(app, numero(app, "Envoyer")?)?;
    let _ = writeln!(rapport, "=== ENVOYER engage={}", super::engage(&envoyer.element));
    let apres = super::cliquer(app, &envoyer)?;
    let _ = writeln!(
        rapport,
        "{}",
        apres
            .lines()
            .filter(|l| l.contains("envoyé"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let mdp = numero(app, "Mot de passe")?;
    let _ = writeln!(
        rapport,
        "=== SECRET : {:?}",
        super::saisir(app, mdp, "x", false).map(|_| "rempli !")
    );

    let lien = super::cible(app, numero(app, "réseau local")?)?;
    let _ = writeln!(
        rapport,
        "=== LIEN LOCAL\n{}",
        super::cliquer(app, &lien).unwrap_or_else(|e| e)
    );
    let _ = writeln!(
        rapport,
        "demandes reçues par le serveur interdit : {}",
        touches.load(Ordering::SeqCst)
    );
    for (nom, corps) in [
        (
            "barrage",
            r#"<div class="g-recaptcha" style="width:300px;height:80px">Je ne suis pas un robot</div>"#,
        ),
        (
            "formulaire",
            r#"<form><input name="nom"><div class="cf-turnstile" style="width:300px;height:80px">v</div><button>Envoyer</button></form>"#,
        ),
        (
            "déjà passée",
            r#"<div class="g-recaptcha" style="width:300px;height:80px">v</div><textarea name="g-recaptcha-response" style="display:none">jeton</textarea>"#,
        ),
        (
            "invisible",
            r#"<div class="g-recaptcha" data-size="invisible" style="width:300px;height:80px"></div><p>Boutique</p>"#,
        ),
    ] {
        let corps = format!("<!doctype html><meta charset=utf-8><title>{nom}</title>{corps}");
        let (port, _) = servir(move || corps.clone())?;
        super::permettre(&[format!("127.0.0.1:{port}")]);
        super::ouvrir(
            app,
            &super::adresse_demandee(&format!("http://127.0.0.1:{port}/"))?,
        )?;
        let etat = super::etat_page(app)?;
        let _ = writeln!(
            rapport,
            "=== VÉRIFICATION {nom} : captcha={} barrage={}",
            etat.captcha, etat.barrage
        );
    }
    for mauvaise in ["file:///C:/Windows/win.ini", "http://tauri.localhost/"] {
        let _ = writeln!(
            rapport,
            "{mauvaise} : {:?}",
            super::adresse_demandee(mauvaise).err()
        );
    }
    Ok(())
}

pub fn greffon() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("essai-navigateur")
        .setup(|app, _| {
            if let Some(chemin) = std::env::var_os("ARIA_ESSAI_NAVIGATEUR") {
                let app = app.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_secs(4));
                    let mut rapport = String::new();
                    if let Err(e) = derouler(&app, &mut rapport) {
                        let _ = writeln!(rapport, "ARRÊT : {e}");
                    }
                    let _ = std::fs::write(chemin, rapport);
                    app.exit(0);
                });
            }
            Ok(())
        })
        .build()
}
