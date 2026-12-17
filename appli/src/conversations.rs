//! Les conversations et leur classement : épinglées, sections, archives. Tout tient dans
//! `conversations\index.json` du dossier de données. La 0.27 range les siennes dans `data\conversations\`, qui n'est
//! pas touché. Rien n'est supprimé : une conversation s'archive.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::messages;
use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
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
    /// « Écrire sans demander » dans le dossier de travail. Remis à zéro quand le dossier change.
    #[serde(default)]
    pub sans_demander: bool,
    /// « Livrer sur GitHub » depuis le dossier de travail. Remis à zéro quand le dossier change.
    #[serde(default)]
    pub livrer: bool,
    /// La commande PowerShell qui vérifie le travail, donnée par l'utilisateur.
    #[serde(default)]
    pub verification: Option<String>,
    /// « Plan d'abord » : le modèle lit et propose, sans rien écrire ni exécuter, tant que le plan n'est pas validé.
    #[serde(default)]
    pub plan_d_abord: bool,
    /// Conversation privée : elle ne lit ni n'écrit aucun souvenir, ni la fiche « Toi ».
    #[serde(default)]
    pub privee: bool,
}

/// Un geste de classement.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Changement {
    Epingler {
        valeur: bool,
    },
    Archiver {
        valeur: bool,
    },
    Renommer {
        titre: String,
    },
    Ranger {
        section: Option<String>,
    },
    /// Les droits donnés au dossier de travail.
    #[serde(rename_all = "camelCase")]
    Droits {
        sans_demander: bool,
        livrer: bool,
    },
    Verification {
        commande: Option<String>,
    },
    /// « Plan d'abord » ; valider le plan l'éteint.
    Plan {
        valeur: bool,
    },
    Privee {
        valeur: bool,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct Index {
    format: u32,
    /// L'identifiant de la prochaine conversation : un identifiant n'est jamais repris.
    prochain: u64,
    conversations: Vec<Conversation>,
    /// Les sections créées par l'utilisateur, même vides.
    #[serde(default)]
    sections: Vec<String>,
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
                sections: Vec::new(),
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

/// Les conversations. Un fil restauré depuis les sauvegardes, qui n'est plus dans la liste, y revient.
pub fn lister(dossier: &Dossier) -> Result<Vec<Conversation>, String> {
    let mut index = lire(dossier)?;
    let orphelins: Vec<u64> = fs::read_dir(dossier.racine().join("conversations"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
        .filter(|id| !index.conversations.iter().any(|c| c.id == *id))
        .collect();
    let mut repris = false;
    for id in orphelins {
        let Ok(fil) = messages::lire(dossier, id) else {
            continue;
        };
        let Some(premier) = fil.first() else { continue };
        let titre = messages::titre(dossier, id)
            .map(|t| nettoyer(&t, TITRE_MAX))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| nettoyer(premier.contenu.lines().next().unwrap_or_default(), 60));
        index.conversations.push(Conversation {
            id,
            titre: if titre.is_empty() {
                TITRE_NEUF.to_owned()
            } else {
                titre
            },
            section: None,
            epinglee: false,
            archivee: false,
            creee: premier.date,
            dossier: None,
            sans_demander: false,
            livrer: false,
            verification: None,
            plan_d_abord: false,
            privee: false,
        });
        index.prochain = index.prochain.max(id + 1);
        repris = true;
    }
    if repris {
        ecrire(dossier, &index)?;
    }
    Ok(index.conversations)
}

/// Supprime une conversation, son fil et ses pièces jointes, après une copie de la liste et du fil. Les fichiers que
/// l'agent a écrits, et ses artefacts, restent.
pub fn supprimer(dossier: &Dossier, id: u64) -> Result<Vec<Conversation>, String> {
    let mut index = lire(dossier)?;
    let Some(titre) = index
        .conversations
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.titre.clone())
    else {
        return Err("cette conversation n'existe plus".to_owned());
    };
    let base = dossier.racine().join("conversations");
    let fil = base.join(format!("{id}.json"));
    if fil.is_file() {
        // Un fil illisible reste tel quel : ne pas pouvoir le nommer n'empêche pas de le supprimer.
        let _ = messages::nommer(dossier, id, &titre);
    }
    for fichier in [chemin(dossier), fil.clone()] {
        if fichier.is_file() {
            sauvegardes::sauvegarder(dossier, &fichier).map_err(|e| e.to_string())?;
        }
    }
    index.conversations.retain(|c| c.id != id);
    ecrire(dossier, &index)?;
    if fil.is_file() {
        fs::remove_file(&fil).map_err(|e| format!("suppression impossible : {e}"))?;
    }
    // Le reste n'est que du rangement : une erreur ne ramène pas la conversation.
    let _ = fs::remove_file(base.join(format!("{id}-modifications.json")));
    let _ = fs::remove_dir_all(base.join(id.to_string()));
    Ok(index.conversations)
}

/// Les sections créées et celles en usage, par ordre alphabétique.
pub fn sections(dossier: &Dossier) -> Result<Vec<String>, String> {
    let index = lire(dossier)?;
    let mut noms = index.sections.clone();
    for nom in index.conversations.iter().filter_map(|c| c.section.as_ref()) {
        if !noms.contains(nom) {
            noms.push(nom.clone());
        }
    }
    noms.sort_by_key(|n| n.to_lowercase());
    Ok(noms)
}

/// Un geste sur une section.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum ChangementSection {
    Creer {
        nom: String,
    },
    Renommer {
        ancien: String,
        nom: String,
    },
    /// Les conversations qu'elle contient ne sont pas touchées : elles n'ont plus de section.
    Retirer {
        nom: String,
    },
}

pub fn changer_section(dossier: &Dossier, changement: ChangementSection) -> Result<(), String> {
    let toutes = sections(dossier)?;
    let mut index = lire(dossier)?;
    let propre = |nom: &str| {
        let nom = nettoyer(nom, SECTION_MAX);
        if nom.is_empty() {
            return Err("donne un nom à la section".to_owned());
        }
        // « homelab » rejoint la section « Homelab » déjà là.
        Ok(toutes
            .iter()
            .find(|s| s.to_lowercase() == nom.to_lowercase())
            .cloned()
            .unwrap_or(nom))
    };
    match changement {
        ChangementSection::Creer { nom } => {
            let nom = propre(&nom)?;
            if !index.sections.contains(&nom) {
                index.sections.push(nom);
            }
        }
        ChangementSection::Renommer { ancien, nom } => {
            // Changer seulement la casse reste un renommage.
            let nom = if nom.to_lowercase() == ancien.to_lowercase() {
                nettoyer(&nom, SECTION_MAX)
            } else {
                propre(&nom)?
            };
            index.sections.retain(|s| *s != ancien && *s != nom);
            index.sections.push(nom.clone());
            for c in &mut index.conversations {
                if c.section.as_deref() == Some(ancien.as_str()) {
                    c.section = Some(nom.clone());
                }
            }
        }
        ChangementSection::Retirer { nom } => {
            index.sections.retain(|s| *s != nom);
            for c in &mut index.conversations {
                if c.section.as_deref() == Some(nom.as_str()) {
                    c.section = None;
                }
            }
        }
    }
    ecrire(dossier, &index)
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
        sans_demander: false,
        livrer: false,
        verification: None,
        plan_d_abord: false,
        privee: false,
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
    let conversation = index
        .conversations
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| "cette conversation n'existe plus".to_owned())?;
    // Les droits se donnent à un dossier : un autre dossier repart sans.
    if conversation.dossier != travail {
        conversation.sans_demander = false;
        conversation.livrer = false;
    }
    conversation.dossier = travail;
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
                    .chain(&index.sections)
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
    // Les sections quittée et rejointe restent, même vides : seul « Retirer la section » en enlève une.
    let mut a_garder = Vec::new();
    match changement {
        Changement::Epingler { valeur } => conversation.epinglee = valeur,
        Changement::Archiver { valeur } => conversation.archivee = valeur,
        Changement::Ranger { section } => {
            a_garder.extend(conversation.section.take());
            a_garder.extend(section.clone());
            conversation.section = section;
        }
        Changement::Droits {
            sans_demander,
            livrer,
        } => {
            if conversation.dossier.is_none() {
                return Err("choisis d'abord un dossier de travail".to_owned());
            }
            conversation.sans_demander = sans_demander;
            conversation.livrer = livrer;
        }
        Changement::Plan { valeur } => conversation.plan_d_abord = valeur,
        Changement::Privee { valeur } => conversation.privee = valeur,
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
    for nom in a_garder {
        if !index.sections.contains(&nom) {
            index.sections.push(nom);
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
    fn une_section_vide_existe_se_renomme_et_se_retire_sans_perdre_de_conversation() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let id = creer(&dossier, 1).unwrap().id;
        changer_section(
            &dossier,
            ChangementSection::Creer {
                nom: "  Homelab ".into(),
            },
        )
        .unwrap();
        changer_section(
            &dossier,
            ChangementSection::Creer {
                nom: "homelab".into(),
            },
        )
        .unwrap();
        assert_eq!(sections(&dossier).unwrap(), ["Homelab"]);
        classer(
            &dossier,
            id,
            Changement::Ranger {
                section: Some("homelab".into()),
            },
        )
        .unwrap();
        let renommer = ChangementSection::Renommer {
            ancien: "Homelab".into(),
            nom: "Maison".into(),
        };
        changer_section(&dossier, renommer).unwrap();
        assert_eq!(lister(&dossier).unwrap()[0].section.as_deref(), Some("Maison"));
        changer_section(&dossier, ChangementSection::Retirer { nom: "Maison".into() }).unwrap();
        assert!(sections(&dossier).unwrap().is_empty());
        assert_eq!(lister(&dossier).unwrap().len(), 1);
    }

    #[test]
    fn les_droits_se_perdent_quand_le_dossier_change() {
        let (_temp, dossier) = dossier();
        let id = creer(&dossier, 1).unwrap().id;
        let cocher = || Changement::Droits {
            sans_demander: true,
            livrer: true,
        };
        assert!(classer(&dossier, id, cocher()).is_err());
        definir_dossier(&dossier, id, Some("/a".into())).unwrap();
        classer(&dossier, id, cocher()).unwrap();
        let garde = definir_dossier(&dossier, id, Some("/a".into())).unwrap();
        assert!(garde[0].sans_demander && garde[0].livrer);
        let autre = definir_dossier(&dossier, id, Some("/b".into())).unwrap();
        assert!(!autre[0].sans_demander && !autre[0].livrer);
    }

    #[test]
    fn une_section_videe_reste_la() {
        let (_temp, dossier) = dossier();
        let id = creer(&dossier, 1).unwrap().id;
        classer(
            &dossier,
            id,
            Changement::Ranger {
                section: Some("Maison".into()),
            },
        )
        .unwrap();
        classer(&dossier, id, Changement::Ranger { section: None }).unwrap();
        assert_eq!(sections(&dossier).unwrap(), ["Maison"]);
    }

    #[test]
    fn une_conversation_supprimee_revient_quand_son_fil_est_restaure() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let id = creer(&dossier, 1).unwrap().id;
        let fil = dossier.racine().join("conversations").join(format!("{id}.json"));
        fs::write(
            &fil,
            r#"{"format":1,"messages":[{"role":"user","contenu":"mon serveur","date":5}]}"#,
        )
        .unwrap();
        classer(
            &dossier,
            id,
            Changement::Renommer {
                titre: "VLAN 20".into(),
            },
        )
        .unwrap();
        assert!(supprimer(&dossier, id).unwrap().is_empty());
        assert!(!fil.exists() && lister(&dossier).unwrap().is_empty());
        let copie = sauvegardes::lister(&dossier)
            .into_iter()
            .find(|c| {
                c.origine
                    .as_deref()
                    .is_some_and(|o| o.ends_with(&format!("{id}.json")))
            })
            .unwrap();
        sauvegardes::restaurer(&dossier, &copie.nom).unwrap();
        let revenue = lister(&dossier).unwrap();
        assert_eq!((revenue[0].id, revenue[0].titre.as_str()), (id, "VLAN 20"));
        assert!(creer(&dossier, 2).unwrap().id > id);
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
