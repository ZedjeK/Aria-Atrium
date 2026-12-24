//! Les messages d'une conversation, dans `conversations\<id>.json` du dossier de données.

use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::pieces::Piece;
use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};

const FORMAT: u32 = 1;
/// Les copies gardées d'une conversation réécrite.
const COPIES: NonZeroUsize = NonZeroUsize::new(5).unwrap();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
    /// La vérification lancée par l'appli après des écritures.
    Verification,
    /// Le résumé qui remplace, pour le modèle, tout ce qui le précède.
    Resume,
}

/// Un outil demandé par le modèle, et ce qu'il a donné.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appel {
    pub id: String,
    pub nom: String,
    /// Les arguments, en JSON, tels que le modèle les a écrits.
    pub arguments: String,
    pub resultat: String,
    /// Le numéro de la modification faite, s'il y en a une.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modification: Option<u32>,
    #[serde(default)]
    pub refuse: bool,
    /// Pour un appel d'agent : les outils qu'il a lui-même appelés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sous: Vec<Appel>,
    /// Ce que « retenir » ou « oublier » a changé, pour pouvoir l'annuler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub souvenir: Option<crate::souvenirs::Trace>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub contenu: String,
    /// La réflexion du modèle, montrée repliée et jamais renvoyée au modèle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflexion: Option<String>,
    /// Millisecondes depuis 1970.
    pub date: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub appels: Vec<Appel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<Piece>,
    /// La réponse s'est arrêtée à la longueur maximale : elle est incomplète, parfois vide.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub coupee: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Fil {
    format: u32,
    /// Posé à la suppression : la copie gardée le porte, et le fil restauré retrouve son nom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    titre: Option<String>,
    messages: Vec<Message>,
}

/// Le titre noté dans un fil, s'il y en a un.
pub fn titre(dossier: &Dossier, id: u64) -> Option<String> {
    let texte = fs::read_to_string(chemin(dossier, id)).ok()?;
    serde_json::from_str::<Fil>(&texte).ok()?.titre
}

/// Le titre d'une copie de conversation, pour les sauvegardes de la page « Journal » : celui noté à la suppression, sinon
/// la première ligne de la première demande. `None` pour tout autre fichier, la liste des conversations comprise.
pub fn titre_de_sauvegarde(origine: &Path, contenu: &[u8]) -> Option<String> {
    if origine.parent()?.file_name()? != "conversations" {
        return None;
    }
    origine.file_stem()?.to_str()?.parse::<u64>().ok()?;
    let fil = serde_json::from_slice::<Fil>(contenu).ok()?;
    fil.titre.filter(|t| !t.trim().is_empty()).or_else(|| {
        let demande = fil.messages.iter().find(|m| m.role == Role::User)?;
        demande
            .contenu
            .lines()
            .find(|l| !l.trim().is_empty())
            .map(str::to_owned)
    })
}

/// Note le titre dans le fil, avant sa suppression.
///
/// # Errors
/// Le fil est illisible ou ne peut pas être écrit : il n'est pas modifié.
pub fn nommer(dossier: &Dossier, id: u64, titre: &str) -> Result<(), String> {
    let fil = Fil {
        format: FORMAT,
        titre: Some(titre.to_owned()),
        messages: lire(dossier, id)?,
    };
    let texte = serde_json::to_vec_pretty(&fil).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin(dossier, id), &texte).map_err(|e| e.to_string())
}

fn chemin(dossier: &Dossier, id: u64) -> PathBuf {
    dossier.racine().join("conversations").join(format!("{id}.json"))
}

pub fn lire(dossier: &Dossier, id: u64) -> Result<Vec<Message>, String> {
    let chemin = chemin(dossier, id);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    serde_json::from_str::<Fil>(&texte)
        .ok()
        .filter(|f| f.format == FORMAT)
        .map(|f| f.messages)
        .ok_or_else(|| format!("{} est illisible, rien n'a été modifié", chemin.display()))
}

/// Écrit le fil d'une conversation en entier.
pub fn remplacer(dossier: &Dossier, id: u64, messages: Vec<Message>) -> Result<(), String> {
    let fil = Fil {
        format: FORMAT,
        titre: None,
        messages,
    };
    let texte = serde_json::to_vec_pretty(&fil).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin(dossier, id), &texte).map_err(|e| e.to_string())
}

/// Réécrit un fil dont des messages disparaissent : une copie est gardée d'abord, sans quoi rien ne change.
pub fn reecrire(dossier: &Dossier, id: u64, messages: Vec<Message>) -> Result<(), String> {
    let fichier = chemin(dossier, id);
    sauvegardes::sauvegarder(dossier, &fichier).map_err(|e| e.to_string())?;
    remplacer(dossier, id, messages)?;
    sauvegardes::elaguer(dossier, &fichier, COPIES);
    Ok(())
}

/// Le fil sans la dernière réponse.
pub fn sans_derniere_reponse(mut messages: Vec<Message>) -> Vec<Message> {
    while messages.last().is_some_and(|m| m.role != Role::User) {
        messages.pop();
    }
    messages
}

/// Le fil avant la demande numéro `index` : elle et tout ce qui la suit en sont retirés.
///
/// # Errors
/// Ce numéro n'est pas celui d'une demande du fil.
pub fn avant(mut messages: Vec<Message>, index: usize) -> Result<Vec<Message>, String> {
    if !messages.get(index).is_some_and(|m| m.role == Role::User) {
        return Err("cette demande n'est plus dans la conversation".to_owned());
    }
    messages.truncate(index);
    Ok(messages)
}

/// Ajoute un message et rend le fil complet.
pub fn ajouter(dossier: &Dossier, id: u64, message: Message) -> Result<Vec<Message>, String> {
    let mut messages = lire(dossier, id)?;
    messages.push(message);
    remplacer(dossier, id, messages.clone())?;
    Ok(messages)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: Role, contenu: &str) -> Message {
        Message {
            role,
            contenu: contenu.to_owned(),
            reflexion: None,
            date: 1,
            appels: Vec::new(),
            pieces: Vec::new(),
            coupee: false,
        }
    }

    #[test]
    fn les_messages_se_relisent_dans_l_ordre_par_conversation() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        ajouter(&dossier, 1, message(Role::User, "bonjour")).unwrap();
        ajouter(&dossier, 1, message(Role::Assistant, "salut")).unwrap();
        let fil = lire(&dossier, 1).unwrap();
        assert_eq!(fil.len(), 2);
        assert_eq!((fil[0].role, fil[1].contenu.as_str()), (Role::User, "salut"));
        assert!(lire(&dossier, 2).unwrap().is_empty());
    }

    #[test]
    fn retirer_la_reponse_laisse_le_debut_du_fil() {
        let fil = vec![
            message(Role::User, "a"),
            message(Role::Assistant, "b"),
            message(Role::User, "c"),
            message(Role::Assistant, "d"),
        ];
        assert_eq!(sans_derniere_reponse(fil.clone()).len(), 3);
    }

    #[test]
    fn couper_avant_une_demande_retire_elle_et_la_suite() {
        let fil = vec![
            message(Role::User, "a"),
            message(Role::Assistant, "b"),
            message(Role::User, "c"),
            message(Role::Assistant, "d"),
        ];
        assert!(avant(fil.clone(), 0).unwrap().is_empty());
        assert_eq!(avant(fil.clone(), 2).unwrap().len(), 2);
        // Une réponse ou un numéro hors du fil ne désignent pas une demande : rien n'est coupé.
        assert!(avant(fil.clone(), 1).is_err());
        assert!(avant(fil, 9).is_err());
    }

    #[test]
    fn reecrire_garde_une_copie_de_l_ancien_fil() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        ajouter(&dossier, 1, message(Role::User, "ancienne")).unwrap();
        reecrire(&dossier, 1, Vec::new()).unwrap();
        assert!(lire(&dossier, 1).unwrap().is_empty());
        let copies = sauvegardes::lister(&dossier);
        assert_eq!(copies.len(), 1);
    }

    #[test]
    fn une_copie_de_conversation_porte_son_titre_ou_sa_premiere_demande() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let fichier = chemin(&dossier, 7);
        ajouter(
            &dossier,
            7,
            message(Role::User, "\n  Une recette de cidre\nsans sucre"),
        )
        .unwrap();
        let lu = |f: &Path| titre_de_sauvegarde(f, &fs::read(&fichier).unwrap());
        assert_eq!(lu(&fichier).unwrap().trim(), "Une recette de cidre");
        nommer(&dossier, 7, "Cidre maison").unwrap();
        assert_eq!(lu(&fichier).as_deref(), Some("Cidre maison"));
        // Le même contenu ailleurs, ou sous un autre nom, n'est pas une conversation d'Atrium.
        for autre in ["conversations/index.json", "projet/7.json", "7.json"] {
            assert_eq!(lu(Path::new(autre)), None, "{autre}");
        }
    }

    #[test]
    fn une_copie_abimee_ou_vide_reste_sans_titre() {
        let origine = Path::new("conversations").join("7.json");
        for contenu in [
            &b"pas du json"[..],
            b"",
            br#"{"format":1,"messages":[]}"#,
            br#"{"format":1,"titre":" ","messages":[]}"#,
        ] {
            assert_eq!(titre_de_sauvegarde(&origine, contenu), None);
        }
    }

    #[test]
    fn un_fil_illisible_n_est_pas_ecrase() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        ecrire_entier(&chemin(&dossier, 1), b"pas du json").unwrap();
        assert!(ajouter(&dossier, 1, message(Role::User, "x")).is_err());
        assert_eq!(fs::read_to_string(chemin(&dossier, 1)).unwrap(), "pas du json");
    }
}
