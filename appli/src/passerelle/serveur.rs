//! Le serveur de la passerelle : un HTTP/1.1 minimal sur la boucle locale, qui vérifie chaque demande avant de la passer
//! au moteur déjà chargé et de lui rendre sa réponse, flux compris.
//!
//! Ce qu'il fait, dans l'ordre, pour chaque demande : lire l'en-tête (borné), vérifier `Host` (anti rebond DNS), refuser
//! tout `Origin` (une page web ne doit pas pouvoir appeler le PC), vérifier le jeton en temps constant, ne laisser passer
//! qu'une liste de routes, lire le corps (borné), puis transmettre au moteur avec sa clé à lui. Ce qu'il ne fait pas :
//! garder le contenu, le journaliser, écouter ailleurs que sur `127.0.0.1`, ni garder une connexion ouverte (une demande
//! par connexion).

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Le port d'office de la passerelle (8700 à 8711 sont à Aria Pilote : voir le registre des ports de la famille).
pub const PORT_D_OFFICE: u16 = 8720;

/// Les plus gros en-têtes acceptés.
const EN_TETES_MAX: usize = 32 * 1024;
/// Le plus gros corps accepté : une conversation avec quelques images en base64.
pub const CORPS_MAX: usize = 32 * 1024 * 1024;
/// Combien de temps on attend la suite d'une demande qui arrive.
const DELAI_ENTREE: Duration = Duration::from_secs(30);
/// Combien de temps on attend la connexion au moteur.
const DELAI_CONNEXION_AMONT: Duration = Duration::from_secs(3);
/// Le temps total pour recevoir l'en-tête d'une demande : un client qui l'envoie octet par octet ne garde pas sa place.
const DELAI_TETE: Duration = Duration::from_secs(15);
/// Le temps total pour recevoir le corps d'une demande (32 Mio au plus).
const DELAI_CORPS: Duration = Duration::from_secs(120);
/// Combien de temps le moteur peut se taire (le traitement d'un très long contexte avant le premier mot).
const DELAI_SILENCE_AMONT: Duration = Duration::from_secs(900);
/// Les demandes traitées en même temps ; au-delà : 429.
const PARALLELE_MAX: usize = 4;

/// Le moteur chargé : son port et sa clé, qui ne sortent jamais du Rust.
#[derive(Debug, Clone)]
pub struct Amont {
    pub port: u16,
    pub cle: String,
}

/// Ce que la passerelle demande à l'appli.
pub trait Source: Send + Sync + 'static {
    /// Le jeton que les programmes doivent présenter ; rien : toute demande est refusée.
    fn jeton(&self) -> Option<String>;
    /// Le moteur chargé et prêt, s'il y en a un.
    fn moteur(&self) -> Option<Amont>;
    /// Atrium est en train de répondre à l'utilisateur : sa discussion garde la priorité.
    fn atrium_repond(&self) -> bool;
    /// Une ligne de journal : l'heure vient du journal, la ligne ne dit que la route, le code et la durée.
    fn consigner(&self, ligne: &str);
}

/// Une demande refusée : le code, et ce que l'API visée en dit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Erreur {
    pub code: u16,
    pub message: String,
    /// Une pause avant de réessayer, en secondes (429 et 503).
    pub reessayer: Option<u32>,
}

impl Erreur {
    fn new(code: u16, message: &str) -> Self {
        Self {
            code,
            message: message.to_owned(),
            reessayer: None,
        }
    }

    fn apres(mut self, secondes: u32) -> Self {
        self.reessayer = Some(secondes);
        self
    }

    /// Le corps JSON, au format de l'API que le client croit parler.
    pub fn corps(&self, anthropic: bool) -> String {
        let genre = match self.code {
            401 => "authentication_error",
            403 => "permission_error",
            // Un verbe refusé est une demande mal formée : le type « not found » est réservé à une route absente.
            400 | 405 | 411 | 413 | 431 => "invalid_request_error",
            404 => "not_found_error",
            429 => "rate_limit_error",
            _ => "api_error",
        };
        if anthropic {
            serde_json::json!({ "type": "error", "error": { "type": genre, "message": self.message } })
                .to_string()
        } else {
            let code = match self.code {
                401 => "invalid_api_key",
                404 => "not_found",
                405 => "method_not_allowed",
                429 => "rate_limit_exceeded",
                _ => genre,
            };
            serde_json::json!({ "error": { "message": self.message, "type": genre, "param": null, "code": code } })
                .to_string()
        }
    }
}

fn raison(code: u16) -> &'static str {
    match code {
        100 => "Continue",
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

/// Une demande lue : sa méthode, son chemin (sans la requête) et ses en-têtes, noms en minuscules.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Requete {
    methode: String,
    chemin: String,
    avec_requete: String,
    en_tetes: Vec<(String, String)>,
}

impl Requete {
    fn en_tete(&self, nom: &str) -> Option<&str> {
        self.en_tetes
            .iter()
            .find(|(n, _)| n == nom)
            .map(|(_, v)| v.as_str())
    }

    /// La route est-elle celle de l'API d'Anthropic (pour le format des erreurs) ?
    fn anthropic(&self) -> bool {
        self.chemin.starts_with("/v1/messages")
    }
}

/// Les routes permises : (méthode, chemin).
const ROUTES: [(&str, &str); 6] = [
    ("GET", "/v1/models"),
    ("POST", "/v1/chat/completions"),
    ("POST", "/v1/completions"),
    ("POST", "/v1/messages"),
    ("POST", "/v1/messages/count_tokens"),
    ("GET", "/health"),
];

/// Deux textes égaux, comparés sans s'arrêter au premier octet qui diffère.
pub fn egaux_en_temps_constant(a: &[u8], b: &[u8]) -> bool {
    let n = a.len().max(b.len());
    let mut diff = usize::from(a.len() != b.len());
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// Le `Host` est-il l'adresse de la passerelle, et non un nom que le DNS d'un autre site ferait pointer ici ?
fn hote_permis(hote: &str, port: u16) -> bool {
    let hote = hote.to_ascii_lowercase();
    hote == format!("127.0.0.1:{port}") || hote == format!("localhost:{port}")
}

/// Le jeton présenté, par `Authorization: Bearer` (OpenAI, Claude Code) ou par `x-api-key` (kits d'Anthropic).
fn jeton_presente(requete: &Requete) -> Option<String> {
    if let Some(valeur) = requete.en_tete("authorization") {
        let valeur = valeur.trim();
        if valeur.get(..7).is_some_and(|d| d.eq_ignore_ascii_case("bearer ")) {
            return valeur.get(7..).map(|j| j.trim().to_owned());
        }
    }
    requete.en_tete("x-api-key").map(|v| v.trim().to_owned())
}

/// Cherche la fin d'un en-tête (`\r\n\r\n`).
fn fin_d_en_tete(octets: &[u8]) -> Option<usize> {
    octets.windows(4).position(|f| f == b"\r\n\r\n").map(|p| p + 4)
}

/// Un flux qui s'arrête de lui-même à une échéance : chaque lecture est refusée une fois le temps total écoulé, quelle
/// que soit la lenteur du client à chaque octet.
struct AvecEcheance<R> {
    source: R,
    fin: Instant,
}

impl<R> AvecEcheance<R> {
    fn new(source: R, delai: Duration) -> Self {
        Self {
            source,
            fin: Instant::now() + delai,
        }
    }
}

impl<R: Read> Read for AvecEcheance<R> {
    fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
        if Instant::now() >= self.fin {
            return Err(ErrorKind::TimedOut.into());
        }
        self.source.read(tampon)
    }
}

/// Un en-tête lu, et ce qui l'a déjà suivi dans le flux.
type TeteLue = (Vec<u8>, Vec<u8>);

/// Lit l'en-tête d'un flux : rien si la connexion se ferme avant sa fin.
fn lire_tete(flux: &mut impl Read) -> Result<Option<TeteLue>, Erreur> {
    let mut tampon: Vec<u8> = Vec::with_capacity(2048);
    let mut bloc = [0u8; 4096];
    loop {
        if let Some(fin) = fin_d_en_tete(&tampon) {
            let reste = tampon.split_off(fin);
            return Ok(Some((tampon, reste)));
        }
        if tampon.len() > EN_TETES_MAX {
            return Err(Erreur::new(431, "Les en-têtes de la demande sont trop gros."));
        }
        match flux.read(&mut bloc) {
            Ok(0) => return Ok(None),
            Ok(n) => tampon.extend_from_slice(bloc.get(..n).unwrap_or_default()),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(Erreur::new(408, "La demande est arrivée trop lentement."));
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Ok(None),
        }
    }
}

fn lire_requete(tete: &[u8]) -> Result<Requete, Erreur> {
    let mut en_tetes = [httparse::EMPTY_HEADER; 64];
    let mut demande = httparse::Request::new(&mut en_tetes);
    let mauvaise = || Erreur::new(400, "La demande n'est pas du HTTP lisible.");
    match demande.parse(tete) {
        Ok(httparse::Status::Complete(_)) => {}
        _ => return Err(mauvaise()),
    }
    let methode = demande.method.ok_or_else(mauvaise)?.to_owned();
    let cible = demande.path.ok_or_else(mauvaise)?;
    if !cible.starts_with('/') || cible.chars().any(|c| c.is_control() || c == ' ') || cible.len() > 2048 {
        return Err(mauvaise());
    }
    let chemin = cible.split(['?', '#']).next().unwrap_or("").to_owned();
    let en_tetes = demande
        .headers
        .iter()
        .map(|h| {
            (
                h.name.to_ascii_lowercase(),
                String::from_utf8_lossy(h.value).trim().to_owned(),
            )
        })
        .collect();
    Ok(Requete {
        methode,
        chemin,
        avec_requete: cible.to_owned(),
        en_tetes,
    })
}

/// Le corps d'une demande : `Content-Length` ou découpé (`chunked`), borné. Rien : pas de corps.
fn lire_corps(flux: &mut TcpStream, requete: &Requete, reste: Vec<u8>) -> Result<Vec<u8>, Erreur> {
    let decoupe = requete
        .en_tete("transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let longueur = requete.en_tete("content-length");
    if requete
        .en_tete("expect")
        .is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
    {
        let _ = flux.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    if decoupe {
        return lire_corps_decoupe(
            &mut std::io::Cursor::new(reste).chain(AvecEcheance::new(&mut *flux, DELAI_CORPS)),
        );
    }
    match longueur {
        Some(texte) => {
            let n: usize = texte
                .parse()
                .map_err(|_| Erreur::new(400, "Content-Length illisible."))?;
            if n > CORPS_MAX {
                return Err(Erreur::new(413, "Le corps de la demande est trop gros."));
            }
            let mut corps = reste;
            corps.truncate(n);
            let mut manque = n.saturating_sub(corps.len());
            let mut bloc = [0u8; 16 * 1024];
            let mut borne = AvecEcheance::new(&mut *flux, DELAI_CORPS);
            while manque > 0 {
                let voulu = manque.min(bloc.len());
                let lus = match borne.read(bloc.get_mut(..voulu).unwrap_or_default()) {
                    Ok(0) => return Err(Erreur::new(400, "Le corps de la demande est incomplet.")),
                    Ok(lus) => lus,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                        return Err(Erreur::new(408, "La demande est arrivée trop lentement."));
                    }
                    Err(_) => return Err(Erreur::new(400, "Le corps de la demande est incomplet.")),
                };
                corps.extend_from_slice(bloc.get(..lus).unwrap_or_default());
                manque = manque.saturating_sub(lus);
            }
            Ok(corps)
        }
        None if requete.methode == "POST" => Err(Erreur::new(411, "Content-Length est obligatoire.")),
        None => Ok(Vec::new()),
    }
}

/// Décode un corps `Transfer-Encoding: chunked`.
fn lire_corps_decoupe(source: &mut impl Read) -> Result<Vec<u8>, Erreur> {
    let mauvais = || Erreur::new(400, "Le corps découpé de la demande est illisible.");
    let mut lecteur = BufReader::new(source);
    let mut corps = Vec::new();
    loop {
        let mut ligne = String::new();
        let lu = lecteur
            .by_ref()
            .take(64)
            .read_line(&mut ligne)
            .map_err(|_| mauvais())?;
        if lu == 0 {
            return Err(mauvais());
        }
        let taille_texte = ligne.split(';').next().unwrap_or("").trim();
        let taille = usize::from_str_radix(taille_texte, 16).map_err(|_| mauvais())?;
        if taille == 0 {
            // Les en-têtes de fin, jusqu'à la ligne vide.
            loop {
                let mut fin = String::new();
                let n = lecteur
                    .by_ref()
                    .take(8192)
                    .read_line(&mut fin)
                    .map_err(|_| mauvais())?;
                if n == 0 || fin.trim().is_empty() {
                    return Ok(corps);
                }
            }
        }
        if corps.len().saturating_add(taille) > CORPS_MAX {
            return Err(Erreur::new(413, "Le corps de la demande est trop gros."));
        }
        let mut morceau = vec![0u8; taille];
        lecteur.read_exact(&mut morceau).map_err(|_| mauvais())?;
        corps.extend_from_slice(&morceau);
        let mut saut = [0u8; 2];
        lecteur.read_exact(&mut saut).map_err(|_| mauvais())?;
        if saut != *b"\r\n" {
            return Err(mauvais());
        }
    }
}

fn ecrire_erreur(flux: &mut TcpStream, erreur: &Erreur, anthropic: bool) {
    let corps = erreur.corps(anthropic);
    let mut tete = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n",
        erreur.code,
        raison(erreur.code),
        corps.len()
    );
    if let Some(s) = erreur.reessayer {
        tete.push_str(&format!("Retry-After: {s}\r\n"));
    }
    tete.push_str("\r\n");
    let _ = flux.write_all(tete.as_bytes());
    let _ = flux.write_all(corps.as_bytes());
    let _ = flux.flush();
}

/// Les en-têtes de la réponse du moteur qui ne passent pas : ceux de la connexion, et ceux de CORS (la passerelle
/// n'ouvre rien aux pages web).
fn en_tete_retenu(nom: &str) -> bool {
    let nom = nom.to_ascii_lowercase();
    !(matches!(
        nom.as_str(),
        "connection" | "keep-alive" | "proxy-connection" | "upgrade" | "te" | "trailer" | "server"
    ) || nom.starts_with("access-control-"))
}

/// Transmet la demande au moteur et rend sa réponse au client, au fur et à mesure. Rend le code de la réponse.
fn transmettre(
    client: &mut TcpStream,
    amont: &Amont,
    requete: &Requete,
    corps: &[u8],
    arret: &AtomicBool,
) -> Result<u16, Erreur> {
    let adresse = SocketAddr::from(([127, 0, 0, 1], amont.port));
    let mut moteur = TcpStream::connect_timeout(&adresse, DELAI_CONNEXION_AMONT)
        .map_err(|_| Erreur::new(502, "Le moteur du modèle ne répond pas."))?;
    let _ = moteur.set_read_timeout(Some(DELAI_SILENCE_AMONT));
    let _ = moteur.set_write_timeout(Some(DELAI_ENTREE));
    let mut tete = format!(
        "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nConnection: close\r\n",
        requete.methode, requete.avec_requete, amont.port, amont.cle
    );
    for nom in ["content-type", "accept", "anthropic-version"] {
        if let Some(valeur) = requete.en_tete(nom)
            && !valeur.chars().any(char::is_control)
        {
            tete.push_str(&format!("{nom}: {valeur}\r\n"));
        }
    }
    if requete.methode == "POST" {
        tete.push_str(&format!("Content-Length: {}\r\n", corps.len()));
    }
    tete.push_str("\r\n");
    moteur
        .write_all(tete.as_bytes())
        .and_then(|()| moteur.write_all(corps))
        .and_then(|()| moteur.flush())
        .map_err(|_| Erreur::new(502, "Le moteur du modèle ne répond pas."))?;

    // L'en-tête de la réponse du moteur.
    let Some((reponse_tete, debut)) =
        lire_tete(&mut moteur).map_err(|_| Erreur::new(502, "Le moteur du modèle a répondu de travers."))?
    else {
        return Err(Erreur::new(
            502,
            "Le moteur du modèle a fermé la connexion sans répondre.",
        ));
    };
    let mut en_tetes = [httparse::EMPTY_HEADER; 64];
    let mut reponse = httparse::Response::new(&mut en_tetes);
    let mauvaise = || Erreur::new(502, "Le moteur du modèle a répondu de travers.");
    if !matches!(reponse.parse(&reponse_tete), Ok(httparse::Status::Complete(_))) {
        return Err(mauvaise());
    }
    let code = reponse.code.ok_or_else(mauvaise)?;
    if requete.anthropic() && code == 404 {
        return Err(Erreur::new(
            501,
            "Le moteur chargé ne parle pas l'API des messages d'Anthropic : mets le moteur à jour dans « Réglages », « Moteurs ».",
        ));
    }
    let mut sortie = format!(
        "HTTP/1.1 {} {}\r\n",
        code,
        reponse
            .reason
            .filter(|r| !r.is_empty())
            .unwrap_or_else(|| raison(code))
    );
    for h in reponse.headers.iter().filter(|h| en_tete_retenu(h.name)) {
        let valeur = String::from_utf8_lossy(h.value);
        if !valeur.chars().any(char::is_control) {
            sortie.push_str(&format!("{}: {}\r\n", h.name, valeur));
        }
    }
    sortie.push_str("Connection: close\r\nCache-Control: no-store\r\n\r\n");
    if client.write_all(sortie.as_bytes()).is_err()
        || client.write_all(&debut).is_err()
        || client.flush().is_err()
    {
        let _ = moteur.shutdown(Shutdown::Both);
        return Ok(code);
    }
    // Le corps, tel quel, octets lus octets rendus : un flux SSE arrive mot à mot.
    let mut bloc = [0u8; 8192];
    loop {
        if arret.load(Ordering::Relaxed) {
            break;
        }
        match moteur.read(&mut bloc) {
            Ok(0) => break,
            Ok(n) => {
                if client.write_all(bloc.get(..n).unwrap_or_default()).is_err() || client.flush().is_err() {
                    // Le client est parti : le moteur le voit à la fermeture et arrête son calcul.
                    break;
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let _ = moteur.shutdown(Shutdown::Both);
    Ok(code)
}

/// Sert une connexion : une demande, une réponse. Rend ce qu'il faut au journal (route, code).
fn servir(
    client: &mut TcpStream,
    source: &dyn Source,
    port: u16,
    arret: &AtomicBool,
) -> Option<(String, u16)> {
    let _ = client.set_read_timeout(Some(DELAI_ENTREE));
    let _ = client.set_write_timeout(Some(DELAI_ENTREE));
    let _ = client.set_nodelay(true);
    let (tete, reste) = match lire_tete(&mut AvecEcheance::new(&mut *client, DELAI_TETE)) {
        Ok(Some(t)) => t,
        Ok(None) => return None,
        Err(e) => {
            ecrire_erreur(client, &e, false);
            return Some(("?".to_owned(), e.code));
        }
    };
    let requete = match lire_requete(&tete) {
        Ok(r) => r,
        Err(e) => {
            ecrire_erreur(client, &e, false);
            return Some(("?".to_owned(), e.code));
        }
    };
    // Le journal ne prend que ce qu'on sert : une route inconnue, écrite par n'importe quel programme, n'y entre pas.
    let etiquette = if ROUTES
        .iter()
        .any(|(m, c)| *m == requete.methode && *c == requete.chemin)
    {
        format!("{} {}", requete.methode, requete.chemin)
    } else {
        "(route inconnue)".to_owned()
    };
    let anthropic = requete.anthropic();
    let resultat = traiter(client, source, port, arret, &requete, reste);
    match resultat {
        Ok(code) => Some((etiquette, code)),
        Err(e) => {
            ecrire_erreur(client, &e, anthropic);
            Some((etiquette, e.code))
        }
    }
}

fn traiter(
    client: &mut TcpStream,
    source: &dyn Source,
    port: u16,
    arret: &AtomicBool,
    requete: &Requete,
    reste: Vec<u8>,
) -> Result<u16, Erreur> {
    if !requete.en_tete("host").is_some_and(|h| hote_permis(h, port)) {
        return Err(Erreur::new(
            403,
            "Adresse refusée : appelle la passerelle par 127.0.0.1 ou localhost.",
        ));
    }
    if requete.en_tete("origin").is_some() {
        return Err(Erreur::new(
            403,
            "Les demandes qui viennent d'une page web sont refusées.",
        ));
    }
    let attendu = source
        .jeton()
        .ok_or_else(|| Erreur::new(401, "Aucun jeton n'est défini."))?;
    let presente = jeton_presente(requete).unwrap_or_default();
    if presente.is_empty() || !egaux_en_temps_constant(presente.as_bytes(), attendu.as_bytes()) {
        return Err(Erreur::new(401, "Jeton absent ou faux."));
    }
    let connue = ROUTES.iter().any(|(_, chemin)| *chemin == requete.chemin);
    if !connue {
        return Err(Erreur::new(
            404,
            "Cette route n'existe pas sur la passerelle d'Atrium.",
        ));
    }
    if !ROUTES
        .iter()
        .any(|(m, chemin)| *m == requete.methode && *chemin == requete.chemin)
    {
        return Err(Erreur::new(
            405,
            "Cette méthode n'est pas permise sur cette route.",
        ));
    }
    let corps = lire_corps(client, requete, reste)?;
    let amont = source.moteur().ok_or_else(|| {
        Erreur::new(
            503,
            "Aucun modèle n'est chargé dans Atrium : charge-en un, puis réessaie.",
        )
        .apres(5)
    })?;
    if source.atrium_repond() && requete.methode == "POST" {
        return Err(Erreur::new(429, "Atrium répond à ta conversation : réessaie dans un moment.").apres(2));
    }
    transmettre(client, &amont, requete, &corps, arret)
}

/// Ce qu'on vide au plus d'une connexion qu'on ferme, et pendant combien de temps : assez pour un corps de requête
/// ordinaire (un long contexte de conversation), pas assez pour retenir un fil sur un client qui goutte.
const VIDAGE_MAX: usize = 4 * 1024 * 1024;
const VIDAGE_DELAI: Duration = Duration::from_millis(1500);

/// Ferme la connexion sans la déchirer : fermer un socket qui a encore des octets à lire envoie un RST, et le client
/// perdrait la fin de la réponse. On clôt l'écriture, puis on vide ce qui arrive encore, dans la limite ci-dessus.
fn fermer_poliment(flux: &mut TcpStream) {
    let _ = flux.shutdown(Shutdown::Write);
    let fin = Instant::now() + VIDAGE_DELAI;
    let mut bloc = [0u8; 16 * 1024];
    let mut vus = 0usize;
    while vus < VIDAGE_MAX {
        let reste = fin.saturating_duration_since(Instant::now());
        if reste.is_zero() {
            break;
        }
        let _ = flux.set_read_timeout(Some(reste.min(Duration::from_millis(200))));
        match flux.read(&mut bloc) {
            Ok(0) | Err(_) => break,
            Ok(n) => vus += n,
        }
    }
    let _ = flux.shutdown(Shutdown::Both);
}

/// La passerelle qui écoute. La lâcher la ferme.
pub struct Passerelle {
    arret: Arc<AtomicBool>,
    port: u16,
    fil: Option<JoinHandle<()>>,
}

/// Compte une place prise (une demande servie, ou une fermeture en cours), et la rend à la fin, quoi qu'il arrive.
struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Passerelle {
    /// Écoute sur `127.0.0.1:port`.
    ///
    /// # Errors
    /// Le port est pris ou refusé.
    pub fn demarrer(port: u16, source: Arc<dyn Source>) -> Result<Self, String> {
        let ecouteur = TcpListener::bind(("127.0.0.1", port))
            .map_err(|e| format!("le port {port} n'est pas libre : {e}"))?;
        let arret = Arc::new(AtomicBool::new(false));
        let drapeau = Arc::clone(&arret);
        let fil = thread::Builder::new()
            .name("passerelle".to_owned())
            .spawn(move || boucle(&ecouteur, port, &source, &drapeau))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            arret,
            port,
            fil: Some(fil),
        })
    }

    /// Ferme le port ; les demandes en cours s'arrêtent à leur prochain bloc.
    pub fn arreter(&mut self) {
        self.arret.store(true, Ordering::SeqCst);
        if let Some(fil) = self.fil.take() {
            // La boucle attend une connexion sans jamais sonder (aucune attente ajoutée aux demandes, aucun
            // réveil à vide) : on lui en offre une, la sienne, pour qu'elle voie le drapeau.
            let adresse = SocketAddr::from(([127, 0, 0, 1], self.port));
            let _ = TcpStream::connect_timeout(&adresse, Duration::from_secs(1));
            let _ = fil.join();
        }
    }
}

impl Drop for Passerelle {
    fn drop(&mut self) {
        self.arreter();
    }
}

/// Les connexions qu'on ferme poliment en même temps (refus compris) ; au-delà, la connexion est lâchée sans attendre.
/// Une connexion qui se ferme n'occupe plus de place du moteur : ces fermetures ne comptent pas dans `PARALLELE_MAX`.
const FERMETURES_MAX: usize = 32;

fn boucle(ecouteur: &TcpListener, port: u16, source: &Arc<dyn Source>, arret: &Arc<AtomicBool>) {
    let en_cours = Arc::new(AtomicUsize::new(0));
    let fermetures = Arc::new(AtomicUsize::new(0));
    while !arret.load(Ordering::SeqCst) {
        match ecouteur.accept() {
            Ok((mut flux, adresse)) => {
                // La connexion de réveil de `arreter` : la boucle s'arrête sans la servir.
                if arret.load(Ordering::SeqCst) {
                    break;
                }
                // Seule la boucle locale est servie, même si quelque chose redirigeait ici.
                if !adresse.ip().is_loopback() {
                    continue;
                }
                if en_cours.fetch_add(1, Ordering::SeqCst) >= PARALLELE_MAX {
                    en_cours.fetch_sub(1, Ordering::SeqCst);
                    let _ = flux.set_write_timeout(Some(Duration::from_secs(2)));
                    let e = Erreur::new(429, "Trop de demandes en même temps : réessaie dans un moment.")
                        .apres(2);
                    ecrire_erreur(&mut flux, &e, false);
                    // Le client envoie peut-être encore sa demande : on la vide à part, sans retenir la boucle.
                    if fermetures.fetch_add(1, Ordering::SeqCst) < FERMETURES_MAX {
                        let fermeture = Place(Arc::clone(&fermetures));
                        let _ = thread::Builder::new()
                            .name("passerelle-refus".to_owned())
                            .spawn(move || {
                                let _fermeture = fermeture;
                                fermer_poliment(&mut flux);
                            });
                    } else {
                        fermetures.fetch_sub(1, Ordering::SeqCst);
                    }
                    continue;
                }
                let place = Place(Arc::clone(&en_cours));
                let source = Arc::clone(source);
                let arret = Arc::clone(arret);
                let fermetures = Arc::clone(&fermetures);
                let _ = thread::Builder::new()
                    .name("passerelle-demande".to_owned())
                    .spawn(move || {
                        let debut = Instant::now();
                        let servie = servir(&mut flux, source.as_ref(), port, &arret);
                        let duree = debut.elapsed().as_millis();
                        // La réponse est partie : la place est rendue avant la fermeture et la ligne de journal,
                        // qui peuvent traîner (le client ne ferme pas son côté, le journal s'écrit sur le disque).
                        drop(place);
                        if fermetures.fetch_add(1, Ordering::SeqCst) < FERMETURES_MAX {
                            let _fermeture = Place(Arc::clone(&fermetures));
                            fermer_poliment(&mut flux);
                            if let Some((route, code)) = servie {
                                source.consigner(&format!("{route} : {code} en {duree} ms"));
                            }
                        } else {
                            // Un afflux de connexions qui traînent : on les lâche, sans journal pour celles-là.
                            fermetures.fetch_sub(1, Ordering::SeqCst);
                        }
                    });
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => thread::sleep(Duration::from_millis(100)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::mpsc;

    use super::*;

    struct Faux {
        jeton: Option<String>,
        amont: Mutex<Option<Amont>>,
        repond: AtomicBool,
        journal: Mutex<Vec<String>>,
        /// Le temps que prend une ligne de journal (celui de l'appli n'est pas instantané).
        pause_journal: Mutex<Duration>,
    }

    impl Faux {
        fn new(jeton: &str, amont: Option<Amont>) -> Arc<Self> {
            Arc::new(Self {
                jeton: Some(jeton.to_owned()),
                amont: Mutex::new(amont),
                repond: AtomicBool::new(false),
                journal: Mutex::new(Vec::new()),
                pause_journal: Mutex::new(Duration::ZERO),
            })
        }
    }

    impl Source for Faux {
        fn jeton(&self) -> Option<String> {
            self.jeton.clone()
        }
        fn moteur(&self) -> Option<Amont> {
            self.amont.lock().unwrap().clone()
        }
        fn atrium_repond(&self) -> bool {
            self.repond.load(Ordering::SeqCst)
        }
        fn consigner(&self, ligne: &str) {
            let pause = *self.pause_journal.lock().unwrap();
            thread::sleep(pause);
            self.journal.lock().unwrap().push(ligne.to_owned());
        }
    }

    /// Un port libre, trouvé en en ouvrant un.
    fn port_libre() -> u16 {
        TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port()
    }

    /// Un faux moteur : il répond `reponse` à la première connexion et rend ce qu'il a reçu.
    fn faux_moteur(reponse: Vec<u8>) -> (u16, mpsc::Receiver<Vec<u8>>) {
        let ecouteur = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = ecouteur.local_addr().unwrap().port();
        let (envoi, recu) = mpsc::channel();
        thread::spawn(move || {
            if let Ok((mut flux, _)) = ecouteur.accept() {
                let (tete, reste) = lire_tete(&mut flux).unwrap().unwrap();
                let mut tout = tete;
                let n = String::from_utf8_lossy(&tout)
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|v| v.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                let mut corps = reste;
                while corps.len() < n {
                    let mut b = [0u8; 4096];
                    let lus = flux.read(&mut b).unwrap();
                    if lus == 0 {
                        break;
                    }
                    corps.extend_from_slice(&b[..lus]);
                }
                tout.extend_from_slice(&corps);
                let _ = envoi.send(tout);
                let _ = flux.write_all(&reponse);
                let _ = flux.flush();
            }
        });
        (port, recu)
    }

    /// Envoie des octets bruts à la passerelle et lit tout ce qu'elle répond jusqu'à la fermeture.
    fn echanger(port: u16, demande: &[u8]) -> (u16, String, String) {
        let mut flux = TcpStream::connect(("127.0.0.1", port)).unwrap();
        flux.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        flux.write_all(demande).unwrap();
        let mut tout = Vec::new();
        let _ = flux.read_to_end(&mut tout);
        let texte = String::from_utf8_lossy(&tout).into_owned();
        let code = texte.split(' ').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
        let (tete, corps) = texte.split_once("\r\n\r\n").unwrap_or((&texte, ""));
        (code, tete.to_owned(), corps.to_owned())
    }

    fn demande(
        methode: &str,
        chemin: &str,
        port: u16,
        jeton: Option<&str>,
        autres: &str,
        corps: &str,
    ) -> Vec<u8> {
        let mut t = format!("{methode} {chemin} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n");
        if let Some(j) = jeton {
            t.push_str(&format!("Authorization: Bearer {j}\r\n"));
        }
        t.push_str(autres);
        if !corps.is_empty() || methode == "POST" {
            t.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                corps.len()
            ));
        }
        t.push_str("\r\n");
        t.push_str(corps);
        t.into_bytes()
    }

    fn demarrer(jeton: &str, amont: Option<Amont>) -> (Passerelle, Arc<Faux>, u16) {
        let source = Faux::new(jeton, amont);
        let port = port_libre();
        let p = Passerelle::demarrer(port, source.clone()).unwrap();
        (p, source, port)
    }

    const JETON: &str = "atrium-jeton-d-essai";

    #[test]
    fn un_mauvais_jeton_donne_401_au_format_de_l_api_visee() {
        let (_p, _s, port) = demarrer(JETON, None);
        let (code, _, corps) = echanger(port, &demande("GET", "/v1/models", port, Some("faux"), "", ""));
        assert_eq!(code, 401);
        assert!(corps.contains("\"invalid_api_key\""), "{corps}");
        let (code, _, corps) = echanger(
            port,
            &demande("POST", "/v1/messages", port, Some("faux"), "", "{}"),
        );
        assert_eq!(code, 401);
        assert!(
            corps.contains("\"type\":\"error\"") && corps.contains("authentication_error"),
            "{corps}"
        );
        let (code, ..) = echanger(port, &demande("GET", "/v1/models", port, None, "", ""));
        assert_eq!(code, 401);
    }

    #[test]
    fn le_jeton_passe_par_authorization_ou_par_x_api_key() {
        let (moteur, _recu) = faux_moteur(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec());
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "cle-du-moteur".into(),
            }),
        );
        let (code, ..) = echanger(
            port,
            &demande(
                "GET",
                "/v1/models",
                port,
                None,
                &format!("x-api-key: {JETON}\r\n"),
                "",
            ),
        );
        assert_eq!(code, 200);
    }

    #[test]
    fn un_origin_ou_un_mauvais_host_sont_refuses() {
        let (_p, _s, port) = demarrer(JETON, None);
        let (code, ..) = echanger(
            port,
            &demande(
                "GET",
                "/v1/models",
                port,
                Some(JETON),
                "Origin: https://exemple.test\r\n",
                "",
            ),
        );
        assert_eq!(code, 403);
        let brut = format!(
            "GET /v1/models HTTP/1.1\r\nHost: evil.test:{port}\r\nAuthorization: Bearer {JETON}\r\n\r\n"
        );
        assert_eq!(echanger(port, brut.as_bytes()).0, 403);
        let brut =
            format!("GET /v1/models HTTP/1.1\r\nHost: 127.0.0.1:1\r\nAuthorization: Bearer {JETON}\r\n\r\n");
        assert_eq!(echanger(port, brut.as_bytes()).0, 403);
        let brut = format!("GET /v1/models HTTP/1.1\r\nAuthorization: Bearer {JETON}\r\n\r\n");
        assert_eq!(echanger(port, brut.as_bytes()).0, 403);
    }

    #[test]
    fn une_route_hors_liste_donne_404_et_un_mauvais_verbe_405() {
        let (_p, _s, port) = demarrer(JETON, None);
        for chemin in [
            "/props",
            "/slots",
            "/metrics",
            "/v1/files",
            "/",
            "/v1/models/x",
            "/v1/embeddings",
        ] {
            let (code, ..) = echanger(port, &demande("GET", chemin, port, Some(JETON), "", ""));
            assert_eq!(code, 404, "{chemin}");
        }
        let (code, ..) = echanger(port, &demande("POST", "/v1/models", port, Some(JETON), "", "{}"));
        assert_eq!(code, 405);
        let (code, ..) = echanger(
            port,
            &demande("GET", "/v1/chat/completions", port, Some(JETON), "", ""),
        );
        assert_eq!(code, 405);
    }

    #[test]
    fn un_mauvais_verbe_se_nomme_method_not_allowed_et_pas_not_found() {
        let (_p, _s, port) = demarrer(JETON, None);
        let (code, _, corps) = echanger(port, &demande("POST", "/v1/models", port, Some(JETON), "", "{}"));
        assert_eq!(code, 405);
        let json: serde_json::Value = serde_json::from_str(&corps).expect("corps JSON");
        assert_eq!(json["error"]["code"], "method_not_allowed");
        assert_eq!(json["error"]["type"], "invalid_request_error");
        // Une route absente reste un 404 « not found ».
        let (code, _, corps) = echanger(port, &demande("GET", "/props", port, Some(JETON), "", ""));
        assert_eq!(code, 404);
        let json: serde_json::Value = serde_json::from_str(&corps).expect("corps JSON");
        assert_eq!(json["error"]["code"], "not_found");
    }

    #[test]
    fn sans_modele_charge_la_reponse_est_503_et_quand_atrium_repond_429() {
        let (_p, source, port) = demarrer(JETON, None);
        let (code, tete, corps) = echanger(
            port,
            &demande("POST", "/v1/chat/completions", port, Some(JETON), "", "{}"),
        );
        assert_eq!(code, 503);
        assert!(tete.to_ascii_lowercase().contains("retry-after: 5"));
        assert!(corps.contains("Aucun modèle"), "{corps}");
        let (moteur, _recu) = faux_moteur(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec());
        *source.amont.lock().unwrap() = Some(Amont {
            port: moteur,
            cle: "k".into(),
        });
        source.repond.store(true, Ordering::SeqCst);
        let (code, tete, _) = echanger(
            port,
            &demande("POST", "/v1/chat/completions", port, Some(JETON), "", "{}"),
        );
        assert_eq!(code, 429);
        assert!(tete.to_ascii_lowercase().contains("retry-after: 2"));
    }

    #[test]
    fn un_corps_trop_gros_est_refuse_sans_etre_lu() {
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: 1,
                cle: "k".into(),
            }),
        );
        let brut = format!(
            "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {JETON}\r\nContent-Length: {}\r\n\r\n",
            CORPS_MAX + 1
        );
        assert_eq!(echanger(port, brut.as_bytes()).0, 413);
        let brut = format!(
            "POST /v1/messages HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {JETON}\r\n\r\n"
        );
        assert_eq!(echanger(port, brut.as_bytes()).0, 411);
    }

    /// Une boucle d'accueil témoin : elle attend une connexion sans sonder et répond tout de suite. Elle donne le temps
    /// qu'un échange de ce genre prend à la machine, à cet instant (les tests tournent en parallèle, et la CI est lente).
    fn temoin(echanges: usize) -> u16 {
        let ecouteur = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = ecouteur.local_addr().unwrap().port();
        thread::spawn(move || {
            for _ in 0..echanges {
                let Ok((mut flux, _)) = ecouteur.accept() else {
                    return;
                };
                let _ = lire_tete(&mut flux);
                let _ = flux.write_all(
                    b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                let _ = flux.shutdown(Shutdown::Write);
            }
        });
        port
    }

    #[test]
    fn une_demande_n_attend_pas_la_boucle_d_accueil() {
        const N: usize = 21;
        let (_p, _s, port) = demarrer(JETON, None);
        let port_temoin = temoin(N);
        let brut = demande("GET", "/v1/models", port, None, "", "");
        let brut_temoin = demande("GET", "/v1/models", port_temoin, None, "", "");
        let (mut passerelle, mut temoins) = (Vec::new(), Vec::new());
        // Un échange chez le témoin, puis un chez la passerelle, tour à tour : la charge de la machine pèse sur les deux.
        for _ in 0..N {
            let debut = Instant::now();
            assert_eq!(echanger(port_temoin, &brut_temoin).0, 401);
            temoins.push(debut.elapsed());
            let debut = Instant::now();
            assert_eq!(echanger(port, &brut).0, 401);
            passerelle.push(debut.elapsed());
        }
        passerelle.sort();
        temoins.sort();
        let (m_passerelle, m_temoin) = (
            passerelle.get(N / 2).copied().unwrap_or_default(),
            temoins.get(N / 2).copied().unwrap_or_default(),
        );
        // Une boucle qui sonde toutes les 25 ms fait attendre chaque demande de 25 ms de plus que le témoin ; la
        // passerelle doit ajouter bien moins de 20 ms (critère de l'issue de cadrage).
        assert!(
            m_passerelle < m_temoin + Duration::from_millis(15),
            "médiane : {m_passerelle:?}, témoin : {m_temoin:?}"
        );
    }

    #[test]
    fn un_journal_lent_ne_garde_pas_la_place_du_moteur() {
        let (_p, source, port) = demarrer(JETON, None);
        *source.pause_journal.lock().unwrap() = Duration::from_millis(150);
        let brut = demande("GET", "/v1/models", port, None, "", "");
        // Des demandes qui se suivent sans attendre : la ligne de journal de l'une ne retient pas la place de la
        // suivante.
        for i in 0..(PARALLELE_MAX * 3) {
            // Le client s'en va dès qu'il a l'en-tête, sans attendre la fermeture du serveur.
            let mut flux = TcpStream::connect(("127.0.0.1", port)).unwrap();
            flux.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            flux.write_all(&brut).unwrap();
            let mut recu = Vec::new();
            let mut bloc = [0u8; 1024];
            while !recu.windows(4).any(|f| f == b"\r\n\r\n") {
                let n = flux.read(&mut bloc).unwrap();
                assert!(n > 0, "demande {i} : fermée sans réponse");
                recu.extend_from_slice(&bloc[..n]);
            }
            let texte = String::from_utf8_lossy(&recu);
            assert!(texte.starts_with("HTTP/1.1 401"), "demande {i} : {texte}");
        }
    }

    #[test]
    fn une_connexion_qui_traine_apres_sa_reponse_ne_garde_pas_sa_place() {
        let (_p, _s, port) = demarrer(JETON, None);
        let brut = demande("GET", "/v1/models", port, None, "", "");
        // Des clients qui ont lu leur réponse mais ne ferment pas leur côté : la place du moteur doit déjà être rendue.
        let mut trainent = Vec::new();
        for i in 0..(PARALLELE_MAX * 2) {
            let mut flux = TcpStream::connect(("127.0.0.1", port)).unwrap();
            flux.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            flux.write_all(&brut).unwrap();
            let mut tout = Vec::new();
            let _ = flux.read_to_end(&mut tout);
            let texte = String::from_utf8_lossy(&tout);
            assert!(texte.starts_with("HTTP/1.1 401"), "demande {i} : {texte}");
            trainent.push(flux);
        }
        drop(trainent);
    }

    #[test]
    fn au_dela_des_places_la_reponse_est_un_429_lisible_et_non_une_connexion_dechiree() {
        let (_p, _s, port) = demarrer(JETON, None);
        // Les places sont prises par des connexions qui n'envoient rien.
        let occupees: Vec<TcpStream> = (0..PARALLELE_MAX)
            .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
            .collect();
        thread::sleep(Duration::from_millis(400));
        // Un client qui envoie encore son corps (plus gros que ce qu'on vide d'ordinaire) quand la réponse part.
        let gros = "x".repeat(600 * 1024);
        let brut = demande("POST", "/v1/chat/completions", port, Some(JETON), "", &gros);
        let (code, tete, corps) = echanger(port, &brut);
        assert_eq!(code, 429, "tête : {tete} / corps : {corps}");
        assert!(tete.to_ascii_lowercase().contains("retry-after: 2"));
        assert!(corps.contains("rate_limit_exceeded"));
        drop(occupees);
    }

    #[test]
    fn la_demande_part_au_moteur_avec_sa_cle_et_sans_ce_que_le_client_envoie_d_autre() {
        let reponse = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nServer: llama\r\nConnection: keep-alive\r\nContent-Length: 11\r\n\r\n{\"ok\":true}".to_vec();
        let (moteur, recu) = faux_moteur(reponse);
        let (_p, source, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "cle-du-moteur".into(),
            }),
        );
        let corps = "{\"model\":\"gpt-4o\",\"messages\":[]}";
        let (code, tete, rendu) = echanger(
            port,
            &demande(
                "POST",
                "/v1/chat/completions?x=1",
                port,
                Some(JETON),
                "Cookie: secret=1\r\nX-Autre: oui\r\n",
                corps,
            ),
        );
        assert_eq!(code, 200);
        assert_eq!(rendu, "{\"ok\":true}");
        let bas = tete.to_ascii_lowercase();
        assert!(
            !bas.contains("access-control") && !bas.contains("server:") && !bas.contains("keep-alive"),
            "{tete}"
        );
        assert!(bas.contains("connection: close"));
        let envoye = String::from_utf8(recu.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        assert!(
            envoye.starts_with("POST /v1/chat/completions?x=1 HTTP/1.1"),
            "{envoye}"
        );
        assert!(envoye.contains("Authorization: Bearer cle-du-moteur"));
        assert!(
            !envoye.contains(JETON)
                && !envoye.to_ascii_lowercase().contains("cookie")
                && !envoye.contains("X-Autre")
        );
        assert!(envoye.ends_with(corps), "{envoye}");
        // Le journal ne dit que la route, le code et la durée : jamais le texte, ni la requête.
        thread::sleep(Duration::from_millis(200));
        let lignes = source.journal.lock().unwrap().clone();
        assert!(
            lignes
                .iter()
                .any(|l| l.starts_with("POST /v1/chat/completions : 200 en ")),
            "{lignes:?}"
        );
        assert!(
            lignes.iter().all(|l| !l.contains("gpt-4o") && !l.contains("x=1")),
            "{lignes:?}"
        );
    }

    #[test]
    fn un_corps_decoupe_et_un_expect_sont_lus() {
        let (moteur, recu) = faux_moteur(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec());
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "k".into(),
            }),
        );
        let brut = format!(
            "POST /v1/messages HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nx-api-key: {JETON}\r\nTransfer-Encoding: chunked\r\nContent-Type: application/json\r\n\r\n4\r\n{{\"a\"\r\n6\r\n:true}}\r\n0\r\n\r\n"
        );
        // Le moteur reçoit un Content-Length : la demande découpée est reconstituée.
        let (code, ..) = echanger(port, brut.as_bytes());
        assert_eq!(code, 200);
        let envoye = String::from_utf8(recu.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        assert!(
            envoye.contains("Content-Length: 10") && envoye.ends_with("{\"a\":true}"),
            "{envoye}"
        );
    }

    #[test]
    fn un_moteur_sans_api_claude_donne_501_sur_les_routes_d_anthropic() {
        let (moteur, _recu) = faux_moteur(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec());
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "k".into(),
            }),
        );
        let (code, _, corps) = echanger(
            port,
            &demande("POST", "/v1/messages", port, Some(JETON), "", "{}"),
        );
        assert_eq!(code, 501);
        assert!(
            corps.contains("\"type\":\"error\"") && corps.contains("Anthropic"),
            "{corps}"
        );
    }

    #[test]
    fn un_moteur_injoignable_donne_502() {
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: port_libre(),
                cle: "k".into(),
            }),
        );
        let (code, ..) = echanger(
            port,
            &demande("POST", "/v1/chat/completions", port, Some(JETON), "", "{}"),
        );
        assert_eq!(code, 502);
    }

    #[test]
    fn un_flux_arrive_sans_attendre_la_fin_et_le_depart_du_client_arrete_le_moteur() {
        let ecouteur = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let moteur = ecouteur.local_addr().unwrap().port();
        let (feu, attend) = mpsc::channel::<()>();
        let (fin, fini) = mpsc::channel::<bool>();
        thread::spawn(move || {
            let (mut flux, _) = ecouteur.accept().unwrap();
            let _ = lire_tete(&mut flux);
            flux.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n",
            )
            .unwrap();
            flux.write_all(b"6\r\ndata:1\r\n").unwrap();
            flux.flush().unwrap();
            // Le second morceau n'est envoyé que quand le client a reçu le premier.
            let _ = attend.recv_timeout(Duration::from_secs(10));
            // Puis le moteur écrit tant que le client est là : une erreur dit qu'il est parti.
            let mut parti = false;
            for _ in 0..200 {
                if flux
                    .write_all(b"6\r\ndata:2\r\n")
                    .and_then(|()| flux.flush())
                    .is_err()
                {
                    parti = true;
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            let _ = fin.send(parti);
        });
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "k".into(),
            }),
        );
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        client
            .write_all(&demande(
                "POST",
                "/v1/chat/completions",
                port,
                Some(JETON),
                "Accept: text/event-stream\r\n",
                "{}",
            ))
            .unwrap();
        let mut vu = Vec::new();
        let mut bloc = [0u8; 1024];
        while !String::from_utf8_lossy(&vu).contains("data:1") {
            let n = client
                .read(&mut bloc)
                .expect("le premier morceau doit arriver avant la fin du flux");
            assert!(n > 0, "flux fermé trop tôt");
            vu.extend_from_slice(&bloc[..n]);
        }
        feu.send(()).unwrap();
        drop(client);
        assert!(
            fini.recv_timeout(Duration::from_secs(10)).unwrap(),
            "le moteur aurait dû voir le départ du client"
        );
    }

    #[test]
    fn les_demandes_tordues_sont_refusees_ou_ramenees_a_une_seule() {
        let (moteur, recu) = faux_moteur(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec());
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "k".into(),
            }),
        );
        // Adresse en forme absolue, ou qui sort du chemin : refusées avant tout.
        let brut = format!(
            "GET http://evil.test/v1/models HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {JETON}\r\n\r\n"
        );
        assert_eq!(echanger(port, brut.as_bytes()).0, 400);
        let (code, ..) = echanger(
            port,
            &demande("GET", "/v1/models/../props", port, Some(JETON), "", ""),
        );
        assert_eq!(code, 404);
        let (code, ..) = echanger(port, &demande("HEAD", "/v1/models", port, Some(JETON), "", ""));
        assert_eq!(code, 405);
        // Un caractère de commande dans un en-tête : httparse le refuse.
        let brut = format!(
            "GET /v1/models HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Mal: a\u{1}b\r\nAuthorization: Bearer {JETON}\r\n\r\n"
        );
        assert_eq!(echanger(port, brut.as_bytes()).0, 400);
        // Content-Length et découpé ensemble (contrebande de requête) : le découpé l'emporte, et le moteur ne reçoit
        // qu'une demande, avec la longueur qu'on a comptée nous-mêmes.
        let brut = format!(
            "POST /v1/messages HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nx-api-key: {JETON}\r\nContent-Length: 4\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n\r\nGET /props HTTP/1.1\r\nHost: x\r\n\r\n"
        );
        let (code, ..) = echanger(port, brut.as_bytes());
        assert_eq!(code, 200);
        let envoye = String::from_utf8(recu.recv_timeout(Duration::from_secs(5)).unwrap()).unwrap();
        assert!(
            envoye.contains("Content-Length: 3") && envoye.ends_with("abc") && !envoye.contains("/props"),
            "{envoye}"
        );
    }

    /// Un lecteur qui rend un octet à la fois, avec une pause : un client malveillant ou très lent.
    struct Goutte(usize);

    impl Read for Goutte {
        fn read(&mut self, tampon: &mut [u8]) -> std::io::Result<usize> {
            thread::sleep(Duration::from_millis(20));
            self.0 += 1;
            if let Some(o) = tampon.first_mut() {
                *o = b'a';
            }
            Ok(1)
        }
    }

    #[test]
    fn un_en_tete_qui_arrive_goutte_a_goutte_est_coupe_a_l_echeance() {
        let debut = Instant::now();
        let mut lent = AvecEcheance::new(Goutte(0), Duration::from_millis(150));
        let e = lire_tete(&mut lent).unwrap_err();
        assert_eq!(e.code, 408);
        assert!(debut.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn une_route_inconnue_n_entre_pas_au_journal() {
        let (_p, source, port) = demarrer(JETON, None);
        let (code, ..) = echanger(
            port,
            &demande("GET", "/un/chemin/tres/particulier", port, Some(JETON), "", ""),
        );
        assert_eq!(code, 404);
        thread::sleep(Duration::from_millis(200));
        let lignes = source.journal.lock().unwrap().clone();
        assert!(
            lignes.iter().any(|l| l.starts_with("(route inconnue) : 404")),
            "{lignes:?}"
        );
        assert!(lignes.iter().all(|l| !l.contains("particulier")), "{lignes:?}");
    }

    #[test]
    fn deux_demandes_sur_une_connexion_n_en_servent_qu_une() {
        let (moteur, _recu) = faux_moteur(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok".to_vec());
        let (_p, _s, port) = demarrer(
            JETON,
            Some(Amont {
                port: moteur,
                cle: "k".into(),
            }),
        );
        let un = format!(
            "GET /v1/models HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {JETON}\r\n\r\n"
        );
        let (_, tete, corps) = echanger(port, format!("{un}{un}").as_bytes());
        assert_eq!(format!("{tete}\r\n\r\n{corps}").matches("HTTP/1.1 ").count(), 1);
    }

    #[test]
    fn la_passerelle_fermee_rend_son_port() {
        let (mut p, _s, port) = demarrer(JETON, None);
        p.arreter();
        assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
    }

    #[test]
    fn un_port_pris_est_dit() {
        let occupe = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = occupe.local_addr().unwrap().port();
        let e = Passerelle::demarrer(port, Faux::new(JETON, None)).err().unwrap();
        assert!(e.contains(&port.to_string()), "{e}");
    }

    #[test]
    fn le_jeton_se_compare_en_temps_constant_et_le_host_est_strict() {
        assert!(egaux_en_temps_constant(b"abc", b"abc"));
        assert!(!egaux_en_temps_constant(b"abc", b"abd"));
        assert!(!egaux_en_temps_constant(b"abc", b"abcd"));
        assert!(!egaux_en_temps_constant(b"", b"a"));
        assert!(egaux_en_temps_constant(b"", b""));
        assert!(hote_permis("127.0.0.1:8720", 8720) && hote_permis("LOCALHOST:8720", 8720));
        assert!(!hote_permis("127.0.0.1", 8720) && !hote_permis("127.0.0.1:8721", 8720));
        assert!(!hote_permis("evil.test:8720", 8720) && !hote_permis("127.0.0.1:8720.evil.test", 8720));
    }
}
