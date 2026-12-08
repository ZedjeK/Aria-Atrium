//! Les conversations et leur classement : épinglées, sections, archives. Tout tient dans
//! `conversations\index.json` du dossier de données. La 0.27 range les siennes dans `data\conversations\`, qui n'est
//! pas touché. Rien n'est supprimé : une conversation s'archive.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use serde::{Deserialize, Serialize};

/// Le numéro du format de l'index : un fichier d'un format plus récent n'est ni lu ni réécrit.
const FORMAT: u32 = 1;
const TITRE_NEUF: &str = "Nouvelle conversation";
const TITRE_MAX: usize = 120;
const SECTION_MAX: usize = 60;

/// Une conversation, telle que l'interface la reçoit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: u64,
    pub titre: String,
    pub section: Option<String>,
    pub epinglee: bool,
    pub archivee: bool,
    /// Millisecondes depuis 1970, UTC.
    pub creee: u64,
    /// Le dossier de travail de l'agent.
    #[serde(default)]
    pub dossier: Option<String>,
    /// La carte d'agent choisie ; absente : celle d'office.
    #[serde(default)]
    pub agent: Option<String>,
    /// La commande PowerShell qui vérifie le travail, donnée par l'utilisateur.
    #[serde(default)]
    pub verification: Option<String>,
}

/// Un geste de classement.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Changement {
    Epingler { valeur: bool },
    Archiver { valeur: bool },
    Renommer { titre: String },
    Ranger { section: Option<String> },
    Agent { nom: Option<String> },
    Verification { commande: Option<String> },
}

#[derive(Debug, Serialize, Deserialize)]
struct Index {
    format: u32,
    /// L'identifiant de la prochaine conversation : un identifiant n'est jamais repris.
    prochain: u64,
    conversations: Vec<Conversation>,
}

fn chemin(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("conversations").join("index.json")
}

fn lire(dossier: &Dossier) -> Result<Index, String> {
    let chemin = chemin(dossier);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Index {
                format: FORMAT,
                prochain: 1,
                conversations: Vec::new(),
            });
        }
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    let index: Index = serde_json::from_str(&texte)
        .map_err(|e| format!("{} est illisible, rien n'a été modifié : {e}", chemin.display()))?;
    if index.format != FORMAT {
        return Err(format!(
            "{} vient d'une autre version de l'appli (format {}), rien n'a été modifié",
            chemin.display(),
            index.format
        ));
    }
    Ok(index)
}

fn ecrire(dossier: &Dossier, index: &Index) -> Result<(), String> {
    let texte = serde_json::to_vec_pretty(index).map_err(|e| format!("conversations illisibles : {e}"))?;
    ecrire_entier(&chemin(dossier), &texte).map_err(|e| e.to_string())
}

/// Un texte saisi : sans caractère de contrôle ni espaces autour, coupé à `max` caractères.
fn nettoyer(texte: &str, max: usize) -> String {
    let propre: String = texte.chars().filter(|c| !c.is_control()).collect();
    let coupe: String = propre.trim().chars().take(max).collect();
    coupe.trim_end().to_owned()
}

pub fn lister(dossier: &Dossier) -> Result<Vec<Conversation>, String> {
    Ok(lire(dossier)?.conversations)
}

/// Crée une conversation vide ; `maintenant` en millisecondes depuis 1970.
pub fn creer(dossier: &Dossier, maintenant: u64) -> Result<Conversation, String> {
    let mut index = lire(dossier)?;
    let conversation = Conversation {
        id: index.prochain,
        titre: TITRE_NEUF.to_owned(),
        section: None,
        epinglee: false,
        archivee: false,
        creee: maintenant,
        dossier: None,
        agent: None,
        verification: None,
    };
    index.prochain += 1;
    index.conversations.push(conversation.clone());
    ecrire(dossier, &index)?;
    Ok(conversation)
}

/// Ajoute une conversation reprise d'une ancienne version et rend son identifiant.
pub fn importer(dossier: &Dossier, titre: &str, creee: u64) -> Result<u64, String> {
    let id = creer(dossier, creee)?.id;
    if !nettoyer(titre, TITRE_MAX).is_empty() {
        classer(
            dossier,
            id,
            Changement::Renommer {
                titre: titre.to_owned(),
            },
        )?;
    }
    Ok(id)
}

/// Le dossier de travail d'une conversation ; `None` le retire. Le chemin est vérifié par l'appelant.
pub fn definir_dossier(
    dossier: &Dossier,
    id: u64,
    travail: Option<String>,
) -> Result<Vec<Conversation>, String> {
    let mut index = lire(dossier)?;
    index
        .conversations
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| "cette conversation n'existe plus".to_owned())?
        .dossier = travail;
    ecrire(dossier, &index)?;
    Ok(index.conversations)
}

/// Une conversation neuve prend pour titre le début de sa première demande. Rend vrai si le titre a changé ; une
/// conversation inconnue est une erreur.
pub fn titrer_si_neuve(dossier: &Dossier, id: u64, demande: &str) -> Result<bool, String> {
    let mut index = lire(dossier)?;
    let conversation = index
        .conversations
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| "cette conversation n'existe plus".to_owned())?;
    let titre = nettoyer(demande.lines().next().unwrap_or_default(), 60);
    if conversation.titre != TITRE_NEUF || titre.is_empty() {
        return Ok(false);
    }
    conversation.titre = titre;
    ecrire(dossier, &index)?;
    Ok(true)
}

/// Applique un geste de classement et rend la liste à jour.
pub fn classer(dossier: &Dossier, id: u64, changement: Changement) -> Result<Vec<Conversation>, String> {
    let mut index = lire(dossier)?;
    // « homelab » rejoint la section « Homelab » déjà là, au lieu d'en créer une seconde.
    let changement = match changement {
        Changement::Ranger { section } => {
            let nom = section
                .map(|s| nettoyer(&s, SECTION_MAX))
                .filter(|s| !s.is_empty());
            let section = nom.map(|nom| {
                index
                    .conversations
                    .iter()
                    .filter_map(|c| c.section.as_ref())
                    .find(|s| s.to_lowercase() == nom.to_lowercase())
                    .cloned()
                    .unwrap_or(nom)
            });
            Changement::Ranger { section }
        }
        autre => autre,
    };
    let conversation = index
        .conversations
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| "cette conversation n'existe plus".to_owned())?;
    match changement {
        Changement::Epingler { valeur } => conversation.epinglee = valeur,
        Changement::Archiver { valeur } => conversation.archivee = valeur,
        Changement::Ranger { section } => conversation.section = section,
        Changement::Agent { nom } => conversation.agent = nom,
        Changement::Verification { commande } => {
            let commande = commande.map(|c| c.trim().to_owned()).filter(|c| !c.is_empty());
            if let Some(c) = &commande {
                crate::agent::powershell::verifier(c)?;
            }
            conversation.verification = commande;
        }
        Changement::Renommer { titre } => {
            let titre = nettoyer(&titre, TITRE_MAX);
            if titre.is_empty() {
                return Err("le titre ne peut pas être vide".to_owned());
            }
            conversation.titre = titre;
        }
    }
    ecrire(dossier, &index)?;
    Ok(index.conversations)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier() -> (tempfile::TempDir, Dossier) {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        (temp, dossier)
    }

    #[test]
    fn sans_fichier_la_liste_est_vide_et_rien_n_est_ecrit() {
        let (_temp, dossier) = dossier();
        assert!(lister(&dossier).unwrap().is_empty());
        assert!(!chemin(&dossier).exists());
    }

    #[test]
    fn une_conversation_creee_se_relit_avec_un_identifiant_neuf() {
        let (_temp, dossier) = dossier();
        let premiere = creer(&dossier, 10).unwrap();
        let seconde = creer(&dossier, 20).unwrap();
        assert_ne!(premiere.id, seconde.id);
        assert_eq!(lister(&dossier).unwrap(), vec![premiere, seconde]);
    }

    #[test]
    fn les_gestes_de_classement_sont_gardes() {
        let (_temp, dossier) = dossier();
        let id = creer(&dossier, 1).unwrap().id;
        classer(&dossier, id, Changement::Epingler { valeur: true }).unwrap();
        classer(&dossier, id, Changement::Archiver { valeur: true }).unwrap();
        classer(
            &dossier,
            id,
            Changement::Renommer {
                titre: "  VLAN\n ".into(),
            },
        )
        .unwrap();
        classer(
            &dossier,
            id,
            Changement::Ranger {
                section: Some("Homelab".into()),
            },
        )
        .unwrap();
        let relue = lister(&dossier).unwrap().remove(0);
        assert!(relue.epinglee && relue.archivee);
        assert_eq!(relue.titre, "VLAN");
        assert_eq!(relue.section.as_deref(), Some("Homelab"));
    }

    #[test]
    fn une_section_deja_la_est_reprise_quelle_que_soit_la_casse() {
        let (_temp, dossier) = dossier();
        let a = creer(&dossier, 1).unwrap().id;
        let b = creer(&dossier, 2).unwrap().id;
        classer(
            &dossier,
            a,
            Changement::Ranger {
                section: Some("Homelab".into()),
            },
        )
        .unwrap();
        let liste = classer(
            &dossier,
            b,
            Changement::Ranger {
                section: Some("homelab".into()),
            },
        )
        .unwrap();
        assert!(liste.iter().all(|c| c.section.as_deref() == Some("Homelab")));
    }

    #[test]
    fn un_nom_de_section_vide_retire_de_la_section() {
        let (_temp, dossier) = dossier();
        let id = creer(&dossier, 1).unwrap().id;
        classer(
            &dossier,
            id,
            Changement::Ranger {
                section: Some("Divers".into()),
            },
        )
        .unwrap();
        let liste = classer(
            &dossier,
            id,
            Changement::Ranger {
                section: Some("   ".into()),
            },
        )
        .unwrap();
        assert_eq!(liste.first().and_then(|c| c.section.clone()), None);
    }

    #[test]
    fn un_titre_vide_ou_une_conversation_inconnue_ne_changent_rien() {
        let (_temp, dossier) = dossier();
        let id = creer(&dossier, 1).unwrap().id;
        assert!(classer(&dossier, id, Changement::Renommer { titre: " ".into() }).is_err());
        assert!(classer(&dossier, id + 1, Changement::Epingler { valeur: true }).is_err());
        assert_eq!(lister(&dossier).unwrap()[0].titre, TITRE_NEUF);
    }

    #[test]
    fn la_premiere_demande_donne_son_titre_a_une_conversation_neuve_seulement() {
        let (_temp, dossier) = dossier();
        let id = creer(&dossier, 1).unwrap().id;
        assert!(titrer_si_neuve(&dossier, id, "  Mon réseau\ndétails").unwrap());
        assert!(!titrer_si_neuve(&dossier, id, "autre").unwrap());
        assert_eq!(lister(&dossier).unwrap()[0].titre, "Mon réseau");
        assert!(titrer_si_neuve(&dossier, id + 1, "x").is_err());
    }

    #[test]
    fn un_titre_trop_long_est_coupe() {
        assert_eq!(nettoyer(&"é".repeat(500), TITRE_MAX).chars().count(), TITRE_MAX);
    }

    #[test]
    fn un_index_illisible_ou_plus_recent_n_est_jamais_reecrit() {
        let (_temp, dossier) = dossier();
        for contenu in ["pas du json", r#"{"format":2,"prochain":1,"conversations":[]}"#] {
            ecrire_entier(&chemin(&dossier), contenu.as_bytes()).unwrap();
            assert!(creer(&dossier, 1).is_err());
            assert_eq!(fs::read_to_string(chemin(&dossier)).unwrap(), contenu);
        }
    }
}
