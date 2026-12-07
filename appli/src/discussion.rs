//! La réponse du modèle, reçue au fil de l'eau depuis `llama-server` sur la boucle locale.

use std::io::{BufRead, BufReader, Read};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use ureq::Agent;

use crate::chargement::PORT;
use crate::messages::{Message, Role};

/// Les réglages d'échantillonnage proposés.
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub id: &'static str,
    temperature: f64,
    top_p: f64,
    top_k: u32,
    min_p: f64,
    presence_penalty: f64,
    max_tokens: u32,
    reflexion: Option<bool>,
}

const fn preset(
    id: &'static str,
    (temperature, top_p, top_k, min_p): (f64, f64, u32, f64),
    presence_penalty: f64,
    max_tokens: u32,
    reflexion: Option<bool>,
) -> Preset {
    Preset {
        id,
        temperature,
        top_p,
        top_k,
        min_p,
        presence_penalty,
        max_tokens,
        reflexion,
    }
}

/// Les trois presets de la 0.27.
pub const PRESETS: [Preset; 3] = [
    preset("defaut", (0.7, 0.95, 40, 0.05), 0.0, 4096, None),
    preset("reflexion", (1.0, 0.95, 20, 0.0), 1.0, 16384, Some(true)),
    preset("rapide", (0.7, 0.8, 20, 0.0), 1.5, 8192, Some(false)),
];

/// La demande envoyée au serveur : tout le fil, sans les réflexions passées.
pub fn demande(fil: &[Message], preset: Preset) -> Value {
    let messages: Vec<Value> = fil
        .iter()
        .filter(|m| !m.contenu.is_empty())
        .map(|m| {
            let role = match m.role {
                Role::User => "user",
                Role::Assistant => "assistant",
            };
            json!({ "role": role, "content": m.contenu })
        })
        .collect();
    let mut corps = json!({
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
        "temperature": preset.temperature,
        "top_p": preset.top_p,
        "top_k": preset.top_k,
        "min_p": preset.min_p,
        "presence_penalty": preset.presence_penalty,
        "max_tokens": preset.max_tokens,
    });
    if let (Some(reflexion), Some(objet)) = (preset.reflexion, corps.as_object_mut()) {
        objet.insert(
            "chat_template_kwargs".to_owned(),
            json!({ "enable_thinking": reflexion }),
        );
    }
    corps
}

/// Ce qui arrive pendant la réponse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "genre", rename_all = "camelCase")]
pub enum Morceau {
    Texte {
        texte: String,
    },
    Reflexion {
        texte: String,
    },
    /// Les tokens du contexte occupés après la réponse.
    Contexte {
        occupe: u64,
    },
}

/// Les morceaux d'une ligne du flux « data: {…} » ; `None` à la fin du flux.
pub fn lire_ligne(ligne: &str) -> Result<Option<Vec<Morceau>>, String> {
    let Some(donnees) = ligne.strip_prefix("data:").map(str::trim) else {
        return Ok(Some(Vec::new()));
    };
    if donnees == "[DONE]" {
        return Ok(None);
    }
    let valeur: Value = serde_json::from_str(donnees).map_err(|e| format!("réponse illisible : {e}"))?;
    if let Some(erreur) = valeur.pointer("/error/message").and_then(Value::as_str) {
        return Err(erreur.to_owned());
    }
    let mut morceaux = Vec::new();
    let texte = |chemin: &str| {
        valeur
            .pointer(chemin)
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    if let Some(texte) = texte("/choices/0/delta/reasoning_content") {
        morceaux.push(Morceau::Reflexion { texte });
    }
    if let Some(texte) = texte("/choices/0/delta/content") {
        morceaux.push(Morceau::Texte { texte });
    }
    let tokens = |chemin: &str| valeur.pointer(chemin).and_then(Value::as_u64);
    if let (Some(demande), Some(reponse)) =
        (tokens("/usage/prompt_tokens"), tokens("/usage/completion_tokens"))
    {
        morceaux.push(Morceau::Contexte {
            occupe: demande + reponse,
        });
    }
    Ok(Some(morceaux))
}

/// Envoie le fil au serveur et passe chaque morceau à `recevoir`, qui rend faux pour arrêter : la connexion se ferme
/// et le serveur cesse de produire.
pub fn repondre(
    cle: &str,
    corps: &Value,
    mut recevoir: impl FnMut(Option<Morceau>) -> bool,
) -> Result<(), String> {
    // La boucle locale, en HTTP. Pas de délai global : une réponse longue dure des minutes.
    let client: Agent = Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let mut reponse = client
        .post(format!("http://127.0.0.1:{PORT}/v1/chat/completions"))
        .header("Authorization", format!("Bearer {cle}"))
        .header("Content-Type", "application/json")
        .send(corps.to_string())
        .map_err(|e| format!("le moteur ne répond pas : {e}"))?;
    let statut = reponse.status();
    if !statut.is_success() {
        let mut texte = String::new();
        // Le détail de l'erreur aide, sans être indispensable.
        let _ = reponse
            .body_mut()
            .as_reader()
            .take(4096)
            .read_to_string(&mut texte);
        let detail = serde_json::from_str::<Value>(&texte).ok().and_then(|v| {
            v.pointer("/error/message")
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
        return Err(detail.unwrap_or_else(|| format!("le moteur refuse la demande ({statut})")));
    }
    for ligne in BufReader::new(reponse.body_mut().as_reader()).lines() {
        let ligne = ligne.map_err(|e| format!("réponse coupée : {e}"))?;
        let Some(morceaux) = lire_ligne(&ligne)? else {
            return Ok(());
        };
        // Même une ligne vide laisse l'occasion d'arrêter.
        if !recevoir(None) {
            return Ok(());
        }
        for morceau in morceaux {
            if !recevoir(Some(morceau)) {
                return Ok(());
            }
        }
    }
    Err("réponse coupée avant la fin".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: Role, contenu: &str, reflexion: Option<&str>) -> Message {
        Message {
            role,
            contenu: contenu.into(),
            reflexion: reflexion.map(str::to_owned),
            date: 0,
        }
    }

    #[test]
    fn la_demande_porte_le_fil_sans_les_reflexions() {
        let fil = [
            message(Role::User, "a", None),
            message(Role::Assistant, "b", Some("secret")),
            message(Role::Assistant, "", None),
        ];
        let corps = demande(&fil, PRESETS[0]);
        assert_eq!(corps["messages"].as_array().map(Vec::len), Some(2));
        assert!(!corps.to_string().contains("secret"));
        assert!(corps.get("chat_template_kwargs").is_none());
        assert_eq!(
            demande(&fil, PRESETS[2])["chat_template_kwargs"]["enable_thinking"],
            false
        );
    }

    #[test]
    fn le_flux_donne_le_texte_la_reflexion_et_le_contexte() {
        let ligne = r#"data: {"choices":[{"delta":{"reasoning_content":"hm","content":"Oui"}}]}"#;
        assert_eq!(
            lire_ligne(ligne).unwrap(),
            Some(vec![
                Morceau::Reflexion { texte: "hm".into() },
                Morceau::Texte { texte: "Oui".into() }
            ])
        );
        let fin = r#"data: {"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":5}}"#;
        assert_eq!(
            lire_ligne(fin).unwrap(),
            Some(vec![Morceau::Contexte { occupe: 15 }])
        );
        assert_eq!(lire_ligne("data: [DONE]").unwrap(), None);
        assert_eq!(lire_ligne("").unwrap(), Some(vec![]));
        assert!(lire_ligne(r#"data: {"error":{"message":"contexte plein"}}"#).is_err());
    }
}
