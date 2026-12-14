//! Parler à un serveur MCP local : un message JSON-RPC par ligne, sur son entrée et sa sortie. Les outils seulement,
//! avec le mode d'emploi que le serveur donne en se présentant. Un serveur récent (spécification 2026-07-28) répond à
//! `server/discover` ; un plus ancien reçoit la poignée de main `initialize`. Tout ce qui vient du serveur est une
//! donnée.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::pieces;

const MODERNE: &str = "2026-07-28";
const HERITEE: &str = "2025-11-25";
const SONDE: Duration = Duration::from_secs(20);
/// Un serveur lancé par `npx` ou `uvx` peut devoir se télécharger la première fois.
const DEMARRAGE: Duration = Duration::from_secs(90);
const REPONSE: Duration = Duration::from_secs(30);
const APPEL: Duration = Duration::from_secs(120);
const LIGNE_MAX: u64 = 4 * 1024 * 1024;
const OUTILS_MAX: usize = 200;
/// Au plus par appel : chaque image prend du contexte.
const IMAGES_MAX: usize = 2;
/// Ce qu'un résultat d'outil peut prendre dans le contexte.
const RESULTAT_MAX: usize = 20_000;
/// Ce que le mode d'emploi d'un serveur peut prendre dans le contexte, en caractères.
const INSTRUCTIONS_MAX: usize = 8_000;
/// Le code d'une version de protocole refusée.
const VERSION_REFUSEE: i64 = -32022;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outil {
    pub nom: String,
    pub description: String,
    pub schema: Value,
}

#[derive(Debug)]
enum Echec {
    /// Le serveur a répondu par une erreur.
    Refus(Value),
    Muet,
    Mort,
    Arret,
    /// La réponse tardive à la sonde est venue : le serveur est récent, il mettait longtemps à démarrer.
    Recent,
}

impl Echec {
    fn dit(&self) -> String {
        match self {
            Self::Refus(erreur) => erreur
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("erreur sans message")
                .chars()
                .take(300)
                .collect(),
            Self::Muet => "le serveur ne répond pas".to_owned(),
            Self::Mort => "le serveur s'est arrêté".to_owned(),
            Self::Arret => "arrêté".to_owned(),
            Self::Recent => "le serveur est récent".to_owned(),
        }
    }
}

pub struct Connexion {
    enfant: Child,
    entree: ChildStdin,
    recus: Receiver<Value>,
    prochain: u64,
    moderne: bool,
    /// Le temps que la sonde `server/discover` attend une réponse.
    sonde: Duration,
    /// Le numéro de la sonde restée sans réponse : sa réponse peut encore venir d'un serveur lent à démarrer.
    sonde_perdue: Option<u64>,
    pub outils: Vec<Outil>,
    /// Le mode d'emploi que le serveur a donné en se présentant (`instructions`), nettoyé ; vide s'il n'en donne pas.
    pub instructions: String,
    /// Le serveur ne répondra plus : à rouvrir.
    pub morte: bool,
    /// Les images du dernier appel.
    pub images: Vec<Vec<u8>>,
}

impl Drop for Connexion {
    fn drop(&mut self) {
        // Un lanceur (`npx.cmd`) a des enfants : tout part avec lui.
        crate::agent::powershell::arreter(&mut self.enfant);
    }
}

/// Lit les lignes du serveur jusqu'à sa fin. Une ligne démesurée coupe la conversation.
fn ecouter(sortie: impl Read + Send + 'static) -> Receiver<Value> {
    let (envoyer, recus) = channel();
    thread::spawn(move || {
        let mut sortie = BufReader::new(sortie);
        let mut ligne = Vec::new();
        loop {
            ligne.clear();
            let lu = (&mut sortie).take(LIGNE_MAX).read_until(b'\n', &mut ligne);
            if !matches!(lu, Ok(n) if n > 0) || (ligne.len() as u64 == LIGNE_MAX && !ligne.ends_with(b"\n")) {
                break;
            }
            // Une ligne qui n'est pas du JSON (un message de démarrage égaré) est ignorée.
            if let Ok(message) = serde_json::from_slice::<Value>(&ligne)
                && envoyer.send(message).is_err()
            {
                break;
            }
        }
    });
    recus
}

fn client() -> Value {
    json!({ "name": "Aria Atrium", "version": env!("CARGO_PKG_VERSION") })
}

impl Connexion {
    /// Lance le serveur décrit par `commande`, se présente et lit ses outils.
    pub fn ouvrir(commande: Command) -> Result<Self, String> {
        Self::ouvrir_avec(commande, SONDE)
    }

    /// Comme `ouvrir`, avec le temps donné à la sonde : les essais le raccourcissent pour jouer un serveur lent.
    pub(super) fn ouvrir_avec(mut commande: Command, sonde: Duration) -> Result<Self, String> {
        commande.stdin(Stdio::piped()).stdout(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Pas de fenêtre de console.
            commande.creation_flags(0x0800_0000);
        }
        let mut enfant = commande
            .spawn()
            .map_err(|e| format!("le serveur ne démarre pas : {e}"))?;
        let tuyaux = enfant.stdin.take().zip(enfant.stdout.take());
        let rattache = crate::chargement::rattacher(&enfant);
        let Some((entree, sortie)) = tuyaux.filter(|_| rattache.is_ok()) else {
            crate::agent::powershell::arreter(&mut enfant);
            return Err(rattache.err().unwrap_or_else(|| "serveur injoignable".to_owned()));
        };
        let mut connexion = Self {
            enfant,
            entree,
            recus: ecouter(sortie),
            prochain: 1,
            moderne: true,
            sonde,
            sonde_perdue: None,
            outils: Vec::new(),
            instructions: String::new(),
            morte: false,
            images: Vec::new(),
        };
        connexion.presenter()?;
        connexion.outils = connexion.lister()?;
        Ok(connexion)
    }

    fn presenter(&mut self) -> Result<(), String> {
        let numero_sonde = self.prochain;
        match self.demander("server/discover", json!({}), self.sonde, &|| false) {
            Ok(resultat) => {
                let sait = resultat
                    .get("supportedVersions")
                    .and_then(Value::as_array)
                    .is_some_and(|v| v.iter().any(|v| v == MODERNE));
                if sait {
                    self.instructions = instructions_de(&resultat);
                    Ok(())
                } else {
                    Err("ce serveur ne parle aucune version du protocole qu'Atrium connaît".to_owned())
                }
            }
            Err(Echec::Refus(erreur)) if erreur.get("code") == Some(&json!(VERSION_REFUSEE)) => {
                Err("ce serveur ne parle aucune version du protocole qu'Atrium connaît".to_owned())
            }
            Err(Echec::Mort) => Err(Echec::Mort.dit()),
            // Toute autre réponse, ou aucune : un serveur d'avant. Un serveur récent lent à démarrer répondra à la sonde
            // après coup : la poignée de main d'avant l'attend, et le laisse alors récent.
            Err(echec) => {
                self.sonde_perdue = matches!(echec, Echec::Muet).then_some(numero_sonde);
                self.moderne = false;
                let salut = json!({ "protocolVersion": HERITEE, "capabilities": {}, "clientInfo": client() });
                match self.demander("initialize", salut, DEMARRAGE, &|| false) {
                    Err(Echec::Recent) => Ok(()),
                    Err(autre) => Err(autre.dit()),
                    Ok(resultat) => {
                        self.instructions = instructions_de(&resultat);
                        self.envoyer(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
                            .map_err(|e| e.dit())
                    }
                }
            }
        }
    }

    fn envoyer(&mut self, message: &Value) -> Result<(), Echec> {
        let mut ligne = message.to_string();
        ligne.push('\n');
        self.entree
            .write_all(ligne.as_bytes())
            .and_then(|()| self.entree.flush())
            .map_err(|_| {
                self.morte = true;
                Echec::Mort
            })
    }

    fn demander(
        &mut self,
        methode: &str,
        mut parametres: Value,
        delai: Duration,
        arreter: &dyn Fn() -> bool,
    ) -> Result<Value, Echec> {
        let numero = self.prochain;
        self.prochain += 1;
        if self.moderne
            && let Some(objet) = parametres.as_object_mut()
        {
            objet.insert(
                "_meta".to_owned(),
                json!({
                    "io.modelcontextprotocol/protocolVersion": MODERNE,
                    "io.modelcontextprotocol/clientInfo": client(),
                    "io.modelcontextprotocol/clientCapabilities": {},
                }),
            );
        }
        self.envoyer(&json!({ "jsonrpc": "2.0", "id": numero, "method": methode, "params": parametres }))?;
        let debut = Instant::now();
        loop {
            match self.recus.recv_timeout(Duration::from_millis(100)) {
                Ok(message) => {
                    if let Some(demande) = message.get("method").and_then(Value::as_str) {
                        self.repondre_au_serveur(demande, message.get("id"))?;
                    } else if message.get("id") == Some(&json!(numero)) {
                        return match message.get("error") {
                            Some(erreur) => Err(Echec::Refus(erreur.clone())),
                            None => Ok(message.get("result").cloned().unwrap_or_default()),
                        };
                    } else if self.sonde_tardive_recente(&message) {
                        return Err(Echec::Recent);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    self.morte = true;
                    return Err(Echec::Mort);
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            let abandon = if arreter() {
                Some(Echec::Arret)
            } else if debut.elapsed() >= delai {
                Some(Echec::Muet)
            } else {
                None
            };
            if let Some(echec) = abandon {
                // La sonde d'un serveur d'avant n'a rien à annuler.
                if methode != "server/discover" {
                    self.envoyer(&json!({ "jsonrpc": "2.0", "method": "notifications/cancelled",
                        "params": { "requestId": numero } }))?;
                }
                return Err(echec);
            }
        }
    }

    /// La réponse, venue après coup, à la sonde laissée sans réponse ? Si elle dit que le serveur parle la version
    /// récente, il l'est : il mettait seulement longtemps à démarrer, et son mode d'emploi est pris là. Une erreur, ou
    /// une autre version, le laisse ancien.
    fn sonde_tardive_recente(&mut self, message: &Value) -> bool {
        let Some(numero) = self.sonde_perdue else {
            return false;
        };
        if message.get("id") != Some(&json!(numero)) {
            return false;
        }
        self.sonde_perdue = None;
        let resultat = message.get("result").filter(|r| {
            r.get("supportedVersions")
                .and_then(Value::as_array)
                .is_some_and(|v| v.iter().any(|v| v == MODERNE))
        });
        if let Some(resultat) = resultat {
            self.instructions = instructions_de(resultat);
        }
        self.moderne = resultat.is_some();
        self.moderne
    }

    /// Les serveurs d'avant peuvent interroger le client : seul « ping » a une réponse. Les notifications sont lues et
    /// laissées.
    fn repondre_au_serveur(&mut self, methode: &str, numero: Option<&Value>) -> Result<(), Echec> {
        let Some(numero) = numero.filter(|_| !self.moderne) else {
            return Ok(());
        };
        let reponse = if methode == "ping" {
            json!({ "jsonrpc": "2.0", "id": numero, "result": {} })
        } else {
            json!({ "jsonrpc": "2.0", "id": numero, "error": { "code": -32601, "message": "Method not found" } })
        };
        self.envoyer(&reponse)
    }

    fn lister(&mut self) -> Result<Vec<Outil>, String> {
        let mut outils = Vec::new();
        let mut suite: Option<String> = None;
        for _ in 0..20 {
            let parametres = suite.take().map_or_else(|| json!({}), |c| json!({ "cursor": c }));
            let page = self
                .demander("tools/list", parametres, REPONSE, &|| false)
                .map_err(|e| e.dit())?;
            for outil in page.get("tools").and_then(Value::as_array).into_iter().flatten() {
                let texte = |cle: &str| outil.get(cle).and_then(Value::as_str).unwrap_or_default();
                if texte("name").is_empty() || outils.len() == OUTILS_MAX {
                    continue;
                }
                outils.push(Outil {
                    nom: texte("name").to_owned(),
                    description: texte("description").chars().take(1_000).collect(),
                    schema: outil
                        .get("inputSchema")
                        .filter(|s| s.is_object())
                        .cloned()
                        .unwrap_or_else(|| json!({ "type": "object" })),
                });
            }
            // Une marque vide reste une marque : seule son absence dit la fin.
            suite = page.get("nextCursor").and_then(Value::as_str).map(str::to_owned);
            if suite.is_none() {
                break;
            }
        }
        Ok(outils)
    }

    /// Le serveur parle-t-il la version de juillet 2026 ?
    #[cfg(test)]
    pub fn recent(&self) -> bool {
        self.moderne
    }

    /// Appelle un outil et rend ce qu'il a donné, en texte.
    pub fn appeler(
        &mut self,
        outil: &str,
        arguments: Value,
        arreter: &dyn Fn() -> bool,
    ) -> Result<String, String> {
        let parametres = json!({ "name": outil, "arguments": arguments });
        self.images.clear();
        let resultat = self
            .demander("tools/call", parametres, APPEL, arreter)
            .map_err(|e| e.dit())?;
        if resultat.get("resultType") == Some(&json!("input_required")) {
            return Err(
                "cet outil demande une saisie en cours de route, ce qu'Atrium ne gère pas".to_owned(),
            );
        }
        let texte = en_texte(&resultat);
        self.images = images_de(&resultat);
        if resultat.get("isError") == Some(&json!(true)) {
            Err(texte)
        } else {
            Ok(texte)
        }
    }
}

/// Le mode d'emploi d'un serveur : sans caractère de contrôle autre que la fin de ligne et la tabulation, et coupé
/// s'il est trop long.
fn instructions_de(resultat: &Value) -> String {
    let texte = resultat
        .get("instructions")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut propre: String = texte
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .take(INSTRUCTIONS_MAX)
        .collect();
    if texte.chars().nth(INSTRUCTIONS_MAX).is_some() {
        propre.push_str("\n[mode d'emploi coupé : trop long]");
    }
    propre.trim().to_owned()
}

/// Les images d'un résultat, décodées. Ce qui n'est pas vraiment une image, ou trop gros, est laissé.
fn images_de(resultat: &Value) -> Vec<Vec<u8>> {
    resultat
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|bloc| bloc.get("type") == Some(&json!("image")))
        .filter_map(|bloc| bloc.get("data")?.as_str())
        .filter_map(pieces::image_recue)
        .take(IMAGES_MAX)
        .collect()
}

fn en_texte(resultat: &Value) -> String {
    let mut morceaux = Vec::new();
    for bloc in resultat
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let texte = |chemin: &str| bloc.pointer(chemin).and_then(Value::as_str);
        morceaux.push(match texte("/type") {
            Some("text") => texte("/text").unwrap_or_default().to_owned(),
            Some("resource") => texte("/resource/text")
                .or_else(|| texte("/resource/uri"))
                .unwrap_or("[ressource]")
                .to_owned(),
            Some("resource_link") => format!("[lien : {}]", texte("/uri").unwrap_or_default()),
            Some("image") => "[image renvoyée par l'outil]".to_owned(),
            Some(autre) => format!("[contenu « {autre} » non lu]"),
            None => continue,
        });
    }
    let mut texte = morceaux.join("\n");
    if texte.is_empty() {
        texte = resultat
            .get("structuredContent")
            .map_or_else(|| "(rien)".to_owned(), Value::to_string);
    }
    if let Some((coupe, _)) = texte.char_indices().nth(RESULTAT_MAX) {
        texte.truncate(coupe);
        texte.push_str("\n[résultat coupé : trop long]");
    }
    texte
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_mode_d_emploi_trop_long_est_coupe_et_le_dit() {
        let long = json!({ "instructions": "é".repeat(INSTRUCTIONS_MAX + 10) });
        let coupe = instructions_de(&long);
        assert!(coupe.starts_with(&"é".repeat(INSTRUCTIONS_MAX)));
        assert!(coupe.ends_with("[mode d'emploi coupé : trop long]"));
        assert_eq!(instructions_de(&json!({})), "");
        assert_eq!(instructions_de(&json!({ "instructions": 3 })), "");
    }
}
