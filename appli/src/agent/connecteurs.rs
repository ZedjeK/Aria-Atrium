//! Les connecteurs chargés à la demande. Tant que les outils des extensions pèsent peu, le modèle les a tous. Au-delà,
//! il ne voit que la liste des connecteurs et charge celui dont la demande a besoin : un modèle local se perd devant
//! des dizaines d'outils, et leurs descriptions prennent son contexte.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::OutilExterne;
use crate::messages::Message;

/// Le nom de l'outil qui charge un connecteur.
pub const CHARGER: &str = "charger_connecteur";
/// Au-delà de ce nombre de caractères de descriptions (environ 2 000 jetons), on charge à la demande.
const SEUIL: usize = 8_000;

/// Un outil d'extension tel que le moteur le reçoit.
pub fn definition(outil: &OutilExterne) -> Value {
    json!({ "type": "function", "function": {
        "name": outil.nom, "description": outil.description, "parameters": outil.schema,
    }})
}

pub fn a_la_demande(externes: &[OutilExterne]) -> bool {
    externes
        .iter()
        .map(|o| definition(o).to_string().len())
        .sum::<usize>()
        > SEUIL
}

/// Les connecteurs et leur résumé ; sans résumé, les premiers noms de leurs outils.
pub fn liste(externes: &[OutilExterne]) -> BTreeMap<&str, String> {
    let mut connecteurs: BTreeMap<&str, Vec<&OutilExterne>> = BTreeMap::new();
    for outil in externes {
        connecteurs.entry(&outil.connecteur).or_default().push(outil);
    }
    connecteurs
        .into_iter()
        .map(|(nom, outils)| {
            let resume = outils
                .iter()
                .find(|o| !o.resume.is_empty())
                .map(|o| o.resume.clone());
            let resume = resume.unwrap_or_else(|| {
                let noms: Vec<&str> = outils
                    .iter()
                    .take(8)
                    .filter_map(|o| o.nom.rsplit("__").next())
                    .collect();
                format!("outils {}", noms.join(", "))
            });
            (nom, resume)
        })
        .collect()
}

/// La consigne qui annonce les connecteurs à charger.
pub fn annonce(externes: &[OutilExterne]) -> String {
    let mut dite = format!(
        "\n\nConnecteurs branchés par l'utilisateur. Quand la demande concerne l'un d'eux, charge-le avec {CHARGER} \
         avant tout autre geste : ses outils apparaissent ensuite."
    );
    for (nom, resume) in liste(externes) {
        dite.push_str(&format!("\n- {nom} : {resume}"));
    }
    dite
}

pub fn outil_de_chargement(externes: &[OutilExterne]) -> Value {
    let noms: Vec<&str> = liste(externes).into_keys().collect();
    json!({ "type": "function", "function": {
        "name": CHARGER,
        "description": "Donne les outils d'un connecteur branché, à utiliser ensuite pour la demande.",
        "parameters": {
            "type": "object",
            "properties": { "nom": { "type": "string", "enum": noms } },
            "required": ["nom"],
        },
    }})
}

fn demande(arguments: &str) -> Option<String> {
    let arguments: Value = serde_json::from_str(arguments).ok()?;
    arguments.get("nom")?.as_str().map(|n| n.trim().to_owned())
}

/// Ce que le modèle lit après avoir chargé un connecteur.
pub fn charger(externes: &[OutilExterne], arguments: &str) -> Result<String, String> {
    let nom = demande(arguments).ok_or_else(|| "il manque « nom »".to_owned())?;
    let outils: Vec<&str> = externes
        .iter()
        .filter(|o| o.connecteur == nom)
        .map(|o| o.nom.as_str())
        .collect();
    if outils.is_empty() {
        return Err(format!("pas de connecteur « {nom} » dans la liste"));
    }
    let mut dit = format!("Connecteur chargé. Ses outils : {}.", outils.join(", "));
    if let Some(mode) = mode_de(externes, &nom) {
        dit.push_str("\n\n");
        dit.push_str(mode);
    }
    Ok(dit)
}

/// Le mode d'emploi d'un connecteur, porté par chacun de ses outils.
fn mode_de<'a>(externes: &'a [OutilExterne], nom: &str) -> Option<&'a str> {
    externes
        .iter()
        .find(|o| o.connecteur == nom && !o.mode_d_emploi.is_empty())
        .map(|o| o.mode_d_emploi.as_str())
}

/// Les modes d'emploi de tous les connecteurs, pour la consigne quand leurs outils sont donnés d'office.
pub fn modes_d_emploi(externes: &[OutilExterne]) -> String {
    let mut dite = String::new();
    for nom in liste(externes).into_keys() {
        if let Some(mode) = mode_de(externes, nom) {
            dite.push_str(&format!("\n\nConnecteur {nom}. {mode}"));
        }
    }
    dite
}

/// Les connecteurs déjà chargés dans la conversation : demandés, ou dont un outil a servi.
pub fn charges(fil: &[Message], externes: &[OutilExterne]) -> BTreeSet<String> {
    fil.iter()
        .flat_map(|m| &m.appels)
        .filter_map(|appel| {
            if appel.nom == CHARGER {
                demande(&appel.arguments)
            } else {
                externes
                    .iter()
                    .find(|o| o.nom == appel.nom)
                    .map(|o| o.connecteur.clone())
            }
        })
        .filter(|nom| externes.iter().any(|o| &o.connecteur == nom))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::{Appel, Role};

    fn outil(connecteur: &str, nom: &str, description: &str) -> OutilExterne {
        OutilExterne {
            nom: format!("mcp__{connecteur}__{nom}"),
            description: description.to_owned(),
            schema: json!({ "type": "object" }),
            connecteur: connecteur.to_owned(),
            resume: String::new(),
            mode_d_emploi: String::new(),
        }
    }

    #[test]
    fn le_mode_d_emploi_arrive_avec_le_connecteur() {
        let mut externes = vec![
            outil("blender", "scene", "d"),
            outil("blender", "capture", "d"),
            outil("github", "issues", "d"),
        ];
        for o in externes.iter_mut().filter(|o| o.connecteur == "blender") {
            o.mode_d_emploi = "Cadre avec jump_to_view3d_object_by_name.".to_owned();
        }
        let charge = charger(&externes, r#"{"nom":"blender"}"#).unwrap();
        assert!(charge.ends_with("\n\nCadre avec jump_to_view3d_object_by_name."));
        assert_eq!(
            charger(&externes, r#"{"nom":"github"}"#).unwrap(),
            "Connecteur chargé. Ses outils : mcp__github__issues."
        );
        assert_eq!(
            modes_d_emploi(&externes),
            "\n\nConnecteur blender. Cadre avec jump_to_view3d_object_by_name."
        );
    }

    fn appel(nom: &str, arguments: &str) -> Message {
        Message {
            role: Role::Assistant,
            contenu: String::new(),
            reflexion: None,
            date: 0,
            appels: vec![Appel {
                nom: nom.to_owned(),
                arguments: arguments.to_owned(),
                ..Appel::default()
            }],
            pieces: Vec::new(),
            coupee: false,
        }
    }

    #[test]
    fn peu_d_outils_sont_donnes_d_office_beaucoup_a_la_demande() {
        assert!(!a_la_demande(&[outil("meteo", "prevision", "La météo")]));
        assert!(a_la_demande(&[outil("github", "issues", &"x".repeat(SEUIL))]));
    }

    #[test]
    fn un_connecteur_reste_charge_apres_avoir_servi() {
        let externes = [
            outil("github", "list_issues", "d"),
            outil("blender", "scene", "d"),
        ];
        assert!(charges(&[], &externes).is_empty());
        let fil = [
            appel(CHARGER, r#"{"nom":"blender"}"#),
            appel("mcp__github__list_issues", "{}"),
            appel(CHARGER, r#"{"nom":"inconnu"}"#),
        ];
        assert_eq!(
            charges(&fil, &externes).into_iter().collect::<Vec<_>>(),
            ["blender", "github"]
        );
        assert!(
            charger(&externes, r#"{"nom":"github"}"#)
                .unwrap()
                .contains("list_issues")
        );
        assert!(charger(&externes, r#"{"nom":"x"}"#).is_err());
        assert_eq!(
            liste(&externes).get("blender").map(String::as_str),
            Some("outils scene")
        );
    }
}
