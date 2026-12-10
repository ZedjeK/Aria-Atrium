//! La reprise de la 0.27 (docs\FICHE.md). La 0.27 (Aria Pilote) range tout dans `%USERPROFILE%\.Aria-Pilote`, un
//! dossier qui n'est plus celui de l'appli : le socle copie d'abord son `data\`, on y ajoute `config.json`, et tout se
//! lit depuis cette copie. La reprise ne modifie aucun fichier de la 0.27 ; son programme et ses raccourcis ne se
//! rangent qu'à la demande, depuis les Paramètres (voir [`restes`]).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::ancienne_version::Restes;
use aria_coeur::reprise::Bilan;
use serde_json::Value;
use sha1::{Digest, Sha1};
use time::PrimitiveDateTime;
use time::macros::format_description;

use crate::messages::{self, Message, Role};
use crate::presets::{self, Preset, Presets};
use crate::{conversations, modeles};

/// Le nom du dossier de données de la 0.27 : l'appli s'appelait Aria Pilote, et celui d'aujourd'hui porte son nom actuel.
pub const ANCIEN_DOSSIER: &str = ".Aria-Pilote";

/// Le dossier de la 0.27, dans le dossier de l'utilisateur : ses données, ses modèles et son `config.json`.
pub fn ancien_dossier(profil: &Path) -> PathBuf {
    profil.join(ANCIEN_DOSSIER)
}

/// Le programme de la 0.27 dans son dossier : ce que son lanceur remplace à chaque mise à jour, le lanceur lui-même et
/// son numéro de version. Ses données (modèles, `data\`, `config.json`, moteurs) n'y sont pas.
const PROGRAMME_027: [&str; 8] = [
    "Aria-Pilote.exe",
    "python",
    "aria_pilote",
    "tools",
    "services",
    "chromium",
    "requirements.txt",
    ".version",
];

/// Le raccourci que la 0.27 pose sur le Bureau et dans le menu Démarrer.
const RACCOURCI_027: &str = "Aria Pilote.lnk";

/// Ce que la 0.27 laisse une fois reprise, que les Paramètres proposent de ranger : son programme et ses raccourcis.
/// Elle note dans `.raccourcis` les dossiers où elle a posé les siens ; elle n'a pas d'entrée de démarrage.
pub fn restes(profil: &Path) -> Restes {
    let ancien = ancien_dossier(profil);
    let mut ailleurs: Vec<PathBuf> = PROGRAMME_027.iter().map(|nom| ancien.join(nom)).collect();
    let notes = fs::read_to_string(ancien.join(".raccourcis")).unwrap_or_default();
    ailleurs.extend(
        notes
            .lines()
            .map(|ligne| Path::new(ligne.trim()))
            .filter(|dossier| dossier.is_absolute())
            .map(|dossier| dossier.join(RACCOURCI_027)),
    );
    Restes {
        ailleurs,
        ..Restes::default()
    }
}

/// `copie` est la copie de `data\` faite par le socle ; `profil`, le dossier de l'utilisateur.
pub fn reprendre(copie: &Path, dossier: &Dossier, profil: &Path, bilan: &mut Bilan) {
    let ancien = ancien_dossier(profil);
    let config = lire_config(copie, &ancien, bilan);
    reprendre_conversations(copie, dossier, bilan);
    reprendre_presets(copie, dossier, &config, bilan);
    reprendre_modeles(dossier, &ancien, profil, &config, bilan);
    signaler_le_reste(copie, &config, bilan);
}

fn lire_json(chemin: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(chemin).ok()?).ok()
}

/// `config.json` est à côté de `data\`, dans le dossier de la 0.27 : il rejoint la copie avant d'être lu.
fn lire_config(copie: &Path, ancien: &Path, bilan: &mut Bilan) -> Value {
    let original = ancien.join("config.json");
    if !original.is_file() {
        return Value::Null;
    }
    let garde = copie.join("config.json");
    if let Err(e) = fs::copy(&original, &garde) {
        bilan
            .non_repris
            .push(format!("réglages : config.json n'a pas pu être copié ({e})"));
        return Value::Null;
    }
    lire_json(&garde).unwrap_or_else(|| {
        bilan
            .non_repris
            .push("réglages : config.json est illisible".to_owned());
        Value::Null
    })
}

/// « 2026-11-07T13:20:00 », heure locale de la 0.27, en millisecondes. Pris comme UTC : seul l'ordre compte.
fn millisecondes(texte: Option<&str>) -> u64 {
    let format = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
    texte
        .and_then(|t| PrimitiveDateTime::parse(t, &format).ok())
        .and_then(|d| u64::try_from(d.assume_utc().unix_timestamp()).ok())
        .map_or(0, |s| s * 1000)
}

fn messages_de(conversation: &Value) -> Vec<Message> {
    let texte = |m: &Value, cle: &str| m.get(cle).and_then(Value::as_str).unwrap_or_default().to_owned();
    conversation
        .get("messages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| {
            // Les appels d'outils de l'agent n'ont pas encore de place ici.
            let role = match m.get("role").and_then(Value::as_str)? {
                "user" => Role::User,
                "assistant" => Role::Assistant,
                _ => return None,
            };
            let contenu = texte(m, "content");
            let reflexion = Some(texte(m, "reasoning")).filter(|r| !r.is_empty());
            if contenu.is_empty() && reflexion.is_none() {
                return None;
            }
            Some(Message {
                role,
                contenu,
                reflexion,
                date: millisecondes(m.get("created_at").and_then(Value::as_str)),
                appels: Vec::new(),
                pieces: Vec::new(),
                coupee: false,
            })
        })
        .collect()
}

fn reprendre_conversations(copie: &Path, dossier: &Dossier, bilan: &mut Bilan) {
    let (mut reprises, mut ratees) = (0, 0);
    let entrees = fs::read_dir(copie.join("conversations"))
        .into_iter()
        .flatten()
        .flatten();
    for chemin in entrees.map(|e| e.path()) {
        if !chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
            continue;
        }
        let reprise = lire_json(&chemin).and_then(|c| {
            let titre = c.get("title").and_then(Value::as_str).unwrap_or_default();
            let creee = millisecondes(c.get("created_at").and_then(Value::as_str));
            let id = conversations::importer(dossier, titre, creee).ok()?;
            messages::remplacer(dossier, id, messages_de(&c)).ok()
        });
        match reprise {
            Some(()) => reprises += 1,
            None => ratees += 1,
        }
    }
    if reprises > 0 {
        bilan
            .repris
            .push(format!("{reprises} conversation(s), texte et réflexion"));
        bilan
            .non_repris
            .push("images, pièces jointes et appels d'outils des conversations".to_owned());
    } else if ratees == 0 {
        bilan.repris.push("aucune conversation à reprendre".to_owned());
    }
    if ratees > 0 {
        bilan
            .non_repris
            .push(format!("{ratees} conversation(s) illisible(s)"));
    }
}

fn preset_de(valeur: &Value) -> Option<Preset> {
    let nombre = |cle: &str| valeur.get(cle).and_then(Value::as_f64);
    let entier = |cle: &str| {
        valeur
            .get(cle)
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
    };
    Some(Preset {
        id: valeur.get("id")?.as_str()?.to_owned(),
        nom: valeur.get("name")?.as_str()?.to_owned(),
        temperature: nombre("temperature")?,
        top_p: nombre("top_p")?,
        top_k: entier("top_k")?,
        min_p: nombre("min_p")?,
        presence_penalty: nombre("presence_penalty")?,
        max_tokens: entier("max_tokens")?,
        reflexion: valeur.get("thinking").and_then(Value::as_bool),
        extras: Default::default(),
        repeat_penalty: nombre("repeat_penalty").unwrap_or(1.0),
        graine: None,
    })
}

fn reprendre_presets(copie: &Path, dossier: &Dossier, config: &Value, bilan: &mut Bilan) {
    let Some(anciens) = lire_json(&copie.join("presets.json")) else {
        return;
    };
    let liste: Vec<Preset> = anciens
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(preset_de)
        .collect();
    let Some(premier) = liste.first().map(|p| p.id.clone()) else {
        bilan.non_repris.push("presets : fichier illisible".to_owned());
        return;
    };
    let defaut = config
        .get("default_preset")
        .and_then(Value::as_str)
        .filter(|id| liste.iter().any(|p| p.id == *id))
        .map_or(premier, str::to_owned);
    let nombre = liste.len();
    let nouveaux = Presets {
        defaut,
        presets: liste,
        ..Presets::default()
    };
    match presets::ecrire(dossier, &nouveaux) {
        Ok(()) => bilan
            .repris
            .push(format!("{nombre} preset(s) et celui choisi d'office")),
        Err(e) => bilan.non_repris.push(format!("presets : {e}")),
    }
}

/// Un dossier de modèles tel que la 0.27 l'écrit : relatif à son dossier, ou « ~/… ».
fn resoudre(valeur: &str, racine: &Path, profil: &Path) -> PathBuf {
    match valeur.strip_prefix("~/").or_else(|| valeur.strip_prefix("~\\")) {
        Some(reste) => profil.join(reste),
        None => racine.join(valeur),
    }
}

/// L'identifiant de la 0.27 : le début du SHA-1 du chemin relatif, en minuscules.
fn identifiant(cle: &str) -> String {
    Sha1::digest(cle.to_lowercase().as_bytes())
        .iter()
        .take(6)
        .map(|o| format!("{o:02x}"))
        .collect()
}

/// Les GGUF des dossiers, par leur chemin relatif écrit avec des « / » : la clé de la 0.27.
fn cles(dossiers: &[PathBuf]) -> BTreeMap<String, PathBuf> {
    let mut trouvees = BTreeMap::new();
    for racine in dossiers {
        let mut a_voir = vec![(racine.clone(), 0)];
        while let Some((courant, profondeur)) = a_voir.pop() {
            for entree in fs::read_dir(&courant).into_iter().flatten().flatten() {
                let chemin = entree.path();
                if entree.file_type().is_ok_and(|t| t.is_dir()) {
                    if profondeur < 5 {
                        a_voir.push((chemin, profondeur + 1));
                    }
                } else if chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
                    && let Ok(relatif) = chemin.strip_prefix(racine)
                {
                    let cle = relatif.to_string_lossy().replace('\\', "/");
                    trouvees.entry(cle).or_insert(chemin);
                }
            }
        }
    }
    trouvees
}

fn reprendre_modeles(dossier: &Dossier, ancien: &Path, profil: &Path, config: &Value, bilan: &mut Bilan) {
    let declares: Vec<PathBuf> = config
        .get("model_dirs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|v| resoudre(v, ancien, profil))
        .filter(|d| d.is_dir())
        .collect();
    // Les deux dossiers d'origine sont déjà cherchés par l'appli.
    let connus = [ancien.join("models"), profil.join(".lmstudio").join("models")];
    let mut ajoutes = 0;
    for autre in declares.iter().filter(|d| !connus.contains(d)) {
        if modeles::ajouter_dossier(dossier, &autre.display().to_string()).is_ok() {
            ajoutes += 1;
        }
    }
    if ajoutes > 0 {
        bilan.repris.push(format!("{ajoutes} dossier(s) de modèles"));
    }
    let fichiers = cles(&declares);
    let reglages = config.get("model_overrides").and_then(Value::as_object);
    let mut contextes = 0;
    for (cle, valeurs) in reglages.into_iter().flatten() {
        let contexte = valeurs
            .get("ctx_size")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok());
        if let (Some(fichier), Some(contexte)) = (fichiers.get(cle), contexte)
            && modeles::retenir_contexte(dossier, &fichier.display().to_string(), contexte).is_ok()
        {
            contextes += 1;
        }
    }
    if contextes > 0 {
        bilan
            .repris
            .push(format!("le contexte réglé de {contextes} modèle(s)"));
    }
    let voulu = config
        .get("default_model")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !voulu.is_empty() {
        match fichiers.iter().find(|(cle, _)| identifiant(cle) == voulu) {
            Some((_, fichier))
                if modeles::definir_defaut(dossier, &fichier.display().to_string()).is_ok() =>
            {
                bilan.repris.push("le modèle par défaut".to_owned());
            }
            _ => bilan
                .non_repris
                .push("le modèle par défaut : son fichier n'est plus là".to_owned()),
        }
    }
}

/// Ce qui attend sa fonction reste dans la 0.27, intact.
fn signaler_le_reste(copie: &Path, config: &Value, bilan: &mut Bilan) {
    let mut reste = Vec::new();
    if copie.join("personas").is_dir() {
        reste.push("personas");
    }
    if copie.join("profil.json").is_file() {
        reste.push("fiche « Toi »");
    }
    if config.get("mcp").is_some() {
        reste.push("serveurs MCP");
    }
    if !reste.is_empty() {
        bilan.non_repris.push(format!(
            "{} : gardés tels quels, ils reviendront avec leur fonction",
            reste.join(", ")
        ));
    }
    if config.get("load_defaults").is_some() {
        bilan.non_repris.push(
            "les autres réglages de chargement (couches, flash attention) : le moteur les choisit".to_owned(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poser(chemin: &Path, contenu: &str) {
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, contenu).unwrap();
    }

    #[test]
    fn les_restes_sont_le_programme_de_la_0_27_et_ses_raccourcis() {
        let temp = tempfile::tempdir().unwrap();
        let racine = ancien_dossier(temp.path());
        let (bureau, menu) = (temp.path().join("Bureau"), temp.path().join("Menu"));
        poser(
            &racine.join(".raccourcis"),
            &format!("{}\n{}\n", bureau.display(), menu.display()),
        );
        let restes = restes(temp.path());
        for attendu in [
            racine.join("Aria-Pilote.exe"),
            racine.join("python"),
            bureau.join("Aria Pilote.lnk"),
            menu.join("Aria Pilote.lnk"),
        ] {
            assert!(restes.ailleurs.contains(&attendu), "{}", attendu.display());
        }
        assert!(restes.dans_le_dossier.is_empty() && restes.demarrage.is_empty());
        restes
            .verifier(&Dossier::a(temp.path().join(".Aria-Atrium")))
            .unwrap();
    }

    #[test]
    fn les_donnees_de_la_0_27_ne_sont_jamais_des_restes() {
        let temp = tempfile::tempdir().unwrap();
        let racine = ancien_dossier(temp.path());
        let restes = restes(temp.path());
        assert!(!restes.ailleurs.is_empty());
        for garde in [
            "data",
            "models",
            "engines",
            "config.json",
            "mcp.json",
            ".raccourcis",
        ] {
            let chemin = racine.join(garde);
            assert!(restes.ailleurs.iter().all(|r| !chemin.starts_with(r)), "{garde}");
        }
    }

    #[test]
    fn un_dossier_de_raccourci_relatif_est_ignore() {
        let temp = tempfile::tempdir().unwrap();
        poser(&ancien_dossier(temp.path()).join(".raccourcis"), "Bureau\n\n");
        assert!(
            restes(temp.path())
                .ailleurs
                .iter()
                .all(|r| !r.ends_with("Aria Pilote.lnk"))
        );
    }

    #[test]
    fn l_identifiant_est_celui_de_la_0_27() {
        assert_eq!(identifiant("abc"), "a9993e364706");
        assert_eq!(identifiant("ABC"), identifiant("abc"));
    }

    #[test]
    fn une_installation_0_27_est_reprise_sans_etre_modifiee() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join(".Aria-Atrium"));
        let racine = ancien_dossier(temp.path());
        let modele = racine.join("models").join("auteur").join("M.gguf");
        poser(&modele, "x");
        let config = format!(
            r#"{{"model_dirs":["models","~/ailleurs"],"default_model":"{}","default_preset":"b",
                "model_overrides":{{"auteur/M.gguf":{{"ctx_size":50176}}}},"mcp":{{}}}}"#,
            identifiant("auteur/M.gguf")
        );
        poser(&racine.join("config.json"), &config);
        let ailleurs = temp.path().join("ailleurs");
        fs::create_dir_all(&ailleurs).unwrap();
        // La copie de `data\` que fait le socle.
        let copie = temp.path().join("copie");
        poser(
            &copie.join("presets.json"),
            r#"[{"id":"b","name":"Mien","temperature":1.0,"top_p":0.9,"top_k":20,"min_p":0.0,
                "presence_penalty":1.0,"max_tokens":99,"thinking":true}]"#,
        );
        poser(
            &copie.join("conversations").join("0123456789ab.json"),
            r#"{"title":"VLAN","created_at":"2026-11-07T13:20:00","messages":[
                {"role":"user","content":"q"},{"role":"tool","content":"t"},
                {"role":"assistant","content":"r","reasoning":"hm"}]}"#,
        );
        let mut bilan = Bilan::default();
        reprendre(&copie, &dossier, temp.path(), &mut bilan);

        let liste = conversations::lister(&dossier).unwrap();
        assert_eq!(liste[0].titre, "VLAN");
        assert!(liste[0].creee > 0);
        let fil = messages::lire(&dossier, liste[0].id).unwrap();
        assert_eq!(fil.len(), 2);
        assert_eq!(fil[1].reflexion.as_deref(), Some("hm"));
        let presets = presets::lire(&dossier).unwrap();
        assert_eq!(
            (presets.defaut.as_str(), presets.presets[0].max_tokens),
            ("b", 99)
        );
        let reglages = modeles::reglages(&dossier).unwrap();
        let chemin = modele.display().to_string();
        assert_eq!(reglages.contexte(&chemin), Some(50176));
        assert_eq!(reglages.defaut(), Some(chemin.as_str()));
        assert_eq!(reglages.dossiers(), [ailleurs.display().to_string()]);
        assert_eq!(fs::read_to_string(racine.join("config.json")).unwrap(), config);
        assert!(copie.join("config.json").is_file());
    }
}
