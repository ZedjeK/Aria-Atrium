//! Le filtre par lequel passe tout le trafic du navigateur piloté : il n'ouvre de connexion que vers des adresses
//! publiques, et vers les adresses locales que l'utilisateur a ajoutées. C'est lui qui résout les noms, et il se
//! connecte à l'adresse qu'il vient de vérifier : un nom ne peut pas changer de cible entre les deux.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Arc, PoisonError, RwLock};
use std::thread;
use std::time::Duration;

const ENTETE_MAX: usize = 32 * 1024;
const CONNEXION: Duration = Duration::from_secs(15);
const REFUS: &str = "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nConnection: close\r\n\r\n\
    Adresse refusée par Aria Pilote : réseau local. Ajoute-la dans « Réglages », onglet « Agent », si tu y tiens.";

/// Les adresses locales permises, « hôte » ou « hôte:port », en minuscules.
pub type Exceptions = Arc<RwLock<Vec<String>>>;

/// Une adresse d'Internet : ni ce PC, ni le réseau local, ni une plage réservée.
fn publique(adresse: IpAddr) -> bool {
    match adresse {
        IpAddr::V4(a) => publique_v4(a),
        IpAddr::V6(a) => publique_v6(a),
    }
}

fn publique_v4(a: Ipv4Addr) -> bool {
    let [x, y, ..] = a.octets();
    !(a.is_private()
        || a.is_loopback()
        || a.is_link_local()
        || a.is_broadcast()
        || a.is_multicast()
        || a.is_documentation()
        || x == 0
        || x >= 240
        // Adresses partagées des fournisseurs (100.64.0.0/10) et bancs d'essai (198.18.0.0/15).
        || (x == 100 && (64..128).contains(&y))
        || (x == 198 && (18..20).contains(&y)))
}

fn publique_v6(a: Ipv6Addr) -> bool {
    if let Some(v4) = a.to_ipv4_mapped() {
        return publique_v4(v4);
    }
    let s = a.segments();
    // Seul l'espace global (2000::/3) compte, moins la documentation et les tunnels qui emballent une adresse IPv4.
    (s[0] & 0xe000) == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && (s[1] == 0x0db8 || s[1] == 0))
}

/// L'adresse à laquelle se connecter pour `hote:port`, ou rien si elle est refusée.
fn cible(hote: &str, port: u16, exceptions: &[String]) -> Option<Vec<SocketAddr>> {
    let nu = hote
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    let adresses: Vec<SocketAddr> = (nu.as_str(), port).to_socket_addrs().ok()?.collect();
    let permise = exceptions
        .iter()
        .any(|e| *e == nu || *e == format!("{nu}:{port}"));
    // Un nom qui mène aussi à une adresse locale est refusé en entier.
    (!adresses.is_empty() && (permise || adresses.iter().all(|a| publique(a.ip())))).then_some(adresses)
}

fn joindre(adresses: &[SocketAddr]) -> io::Result<TcpStream> {
    let mut derniere = io::Error::other("aucune adresse");
    for adresse in adresses {
        match TcpStream::connect_timeout(adresse, CONNEXION) {
            Ok(flux) => return Ok(flux),
            Err(e) => derniere = e,
        }
    }
    Err(derniere)
}

/// « hôte:port » ou « [v6]:port ».
fn separer(autorite: &str, defaut: u16) -> Option<(&str, u16)> {
    match autorite.rsplit_once(':') {
        Some((hote, port)) if !port.contains(']') => Some((hote, port.parse().ok()?)),
        _ => Some((autorite, defaut)),
    }
}

/// La ligne de requête et les en-têtes, puis ce qui a déjà été lu au-delà.
fn lire_entete(flux: &mut TcpStream) -> io::Result<(String, Vec<u8>)> {
    let mut lus = Vec::new();
    let mut morceau = [0u8; 4096];
    loop {
        let n = flux.read(&mut morceau)?;
        if n == 0 || lus.len() + n > ENTETE_MAX {
            return Err(io::Error::other("requête illisible"));
        }
        lus.extend_from_slice(morceau.get(..n).unwrap_or_default());
        if let Some(fin) = lus.windows(4).position(|f| f == b"\r\n\r\n") {
            let reste = lus.split_off(fin + 4);
            return Ok((String::from_utf8_lossy(&lus).into_owned(), reste));
        }
    }
}

fn relayer(client: TcpStream, serveur: TcpStream) {
    let (Ok(mut lire_client), Ok(mut lire_serveur)) = (client.try_clone(), serveur.try_clone()) else {
        return;
    };
    let (mut vers_client, mut vers_serveur) = (client, serveur);
    let aller = thread::spawn(move || {
        // Une coupure d'un côté ferme l'autre : rien à signaler.
        let _ = io::copy(&mut lire_client, &mut vers_serveur);
        let _ = vers_serveur.shutdown(Shutdown::Write);
    });
    let _ = io::copy(&mut lire_serveur, &mut vers_client);
    let _ = vers_client.shutdown(Shutdown::Both);
    let _ = aller.join();
}

fn servir(mut client: TcpStream, exceptions: &Exceptions) -> io::Result<()> {
    let (entete, reste) = lire_entete(&mut client)?;
    let permises = exceptions.read().unwrap_or_else(PoisonError::into_inner).clone();
    let mut mots = entete.split_whitespace();
    let (Some(methode), Some(adresse)) = (mots.next(), mots.next()) else {
        return Err(io::Error::other("requête illisible"));
    };
    let tunnel = methode.eq_ignore_ascii_case("CONNECT");
    let (autorite, chemin) = if tunnel {
        (adresse, String::new())
    } else {
        let sans = adresse
            .strip_prefix("http://")
            .or_else(|| adresse.strip_prefix("ws://"))
            .ok_or_else(|| io::Error::other("protocole refusé"))?;
        let coupe = sans.find('/').unwrap_or(sans.len());
        let (autorite, chemin) = sans.split_at(coupe);
        (
            autorite,
            if chemin.is_empty() {
                "/".to_owned()
            } else {
                chemin.to_owned()
            },
        )
    };
    let serveur = separer(autorite, if tunnel { 443 } else { 80 })
        .filter(|(hote, _)| !hote.contains('@'))
        .and_then(|(hote, port)| cible(hote, port, &permises))
        .map(|adresses| joindre(&adresses));
    let Some(serveur) = serveur else {
        return client.write_all(REFUS.as_bytes());
    };
    let mut serveur = serveur?;
    if tunnel {
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
    } else {
        // Une requête par connexion : la suivante repasse par la vérification.
        let version = mots.next().unwrap_or("HTTP/1.1");
        let mut demande = format!("{methode} {chemin} {version}\r\n");
        for ligne in entete.lines().skip(1).filter(|l| !l.is_empty()) {
            let nom = ligne.split(':').next().unwrap_or_default().to_ascii_lowercase();
            let amelioration = ligne.to_ascii_lowercase().contains("upgrade");
            if nom != "proxy-connection" && (nom != "connection" || amelioration) {
                demande.push_str(ligne);
                demande.push_str("\r\n");
            }
        }
        if !entete.to_ascii_lowercase().contains("upgrade:") {
            demande.push_str("Connection: close\r\n");
        }
        demande.push_str("\r\n");
        serveur.write_all(demande.as_bytes())?;
    }
    serveur.write_all(&reste)?;
    relayer(client, serveur);
    Ok(())
}

/// Démarre le filtre sur un port libre de la boucle locale et rend ce port.
pub fn demarrer(exceptions: Exceptions) -> io::Result<u16> {
    let ecoute = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = ecoute.local_addr()?.port();
    thread::spawn(move || {
        for client in ecoute.incoming().flatten() {
            let exceptions = exceptions.clone();
            thread::spawn(move || {
                // Une connexion ratée n'intéresse que la page, qui le voit.
                let _ = servir(client, &exceptions);
            });
        }
    });
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seules_les_adresses_d_internet_sont_publiques() {
        for locale in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "198.18.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "::ffff:192.168.1.1",
            "64:ff9b::c0a8:101",
            "2002:c0a8:101::1",
        ] {
            assert!(!publique(locale.parse().unwrap()), "{locale}");
        }
        for ouverte in ["93.184.216.34", "1.1.1.1", "2606:4700::1111"] {
            assert!(publique(ouverte.parse().unwrap()), "{ouverte}");
        }
    }

    #[test]
    fn une_adresse_locale_ne_passe_que_si_elle_est_ajoutee() {
        assert!(cible("127.0.0.1", 80, &[]).is_none());
        assert!(cible("localhost", 80, &[]).is_none());
        assert!(cible("[::1]", 80, &[]).is_none());
        assert!(cible("localhost", 3000, &["localhost:3000".into()]).is_some());
        assert!(cible("localhost", 3001, &["localhost:3000".into()]).is_none());
        assert!(cible("127.0.0.1", 5, &["127.0.0.1".into()]).is_some());
    }

    /// Un petit serveur local, et la réponse qu'on obtient de lui à travers le filtre.
    fn a_travers(exceptions: Vec<String>, demande: impl Fn(u16) -> String) -> String {
        let serveur = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = serveur.local_addr().unwrap().port();
        thread::spawn(move || {
            if let Ok((mut client, _)) = serveur.accept() {
                let mut lu = [0u8; 2048];
                let n = client.read(&mut lu).unwrap();
                let ligne = String::from_utf8_lossy(&lu[..n])
                    .lines()
                    .next()
                    .unwrap()
                    .to_owned();
                let _ = client
                    .write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nVU {ligne}").as_bytes());
            }
        });
        let permises = exceptions
            .into_iter()
            .map(|e| e.replace("PORT", &port.to_string()))
            .collect();
        let filtre = demarrer(Arc::new(RwLock::new(permises))).unwrap();
        let mut flux = TcpStream::connect(("127.0.0.1", filtre)).unwrap();
        flux.write_all(demande(port).as_bytes()).unwrap();
        let mut reponse = String::new();
        flux.read_to_string(&mut reponse).unwrap();
        reponse
    }

    #[test]
    fn le_filtre_relaie_ce_qui_est_permis_et_refuse_le_reste() {
        let demande = |port| format!("GET http://127.0.0.1:{port}/page?a=1 HTTP/1.1\r\nHost: x\r\n\r\n");
        let refusee = a_travers(Vec::new(), demande);
        assert!(refusee.starts_with("HTTP/1.1 403") && !refusee.contains("VU "));
        let permise = a_travers(vec!["127.0.0.1:PORT".into()], demande);
        assert!(permise.contains("VU GET /page?a=1 HTTP/1.1"), "{permise}");
    }
}
