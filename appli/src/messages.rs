//! Les messages d'une conversation, dans `conversations\<id>.json` du dossier de données.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use serde::{Deserialize, Serialize};

const FORMAT: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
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
}

#[derive(Debug, Serialize, Deserialize)]
struct Fil {
    format: u32,
    messages: Vec<Message>,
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

/// Ajoute un message et rend le fil complet.
pub fn ajouter(dossier: &Dossier, id: u64, message: Message) -> Result<Vec<Message>, String> {
    let mut fil = Fil {
        format: FORMAT,
        messages: lire(dossier, id)?,
    };
    fil.messages.push(message);
    let texte = serde_json::to_vec_pretty(&fil).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin(dossier, id), &texte).map_err(|e| e.to_string())?;
    Ok(fil.messages)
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
    fn un_fil_illisible_n_est_pas_ecrase() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        ecrire_entier(&chemin(&dossier, 1), b"pas du json").unwrap();
        assert!(ajouter(&dossier, 1, message(Role::User, "x")).is_err());
        assert_eq!(fs::read_to_string(chemin(&dossier, 1)).unwrap(), "pas du json");
    }
}
