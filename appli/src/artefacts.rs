//! Les artefacts : des pages que le modèle fabrique, gardées dans `artefacts\` et montrées dans un cadre isolé.
//!
//! L'isolation vient de trois choses : le cadre `sandbox="allow-scripts"` (origine propre, sans accès à l'appli),
//! la politique écrite en tête de chaque fichier (aucune requête réseau) et la politique de la fenêtre, qui n'autorise
//! le cadre à naviguer que vers ces fichiers. Elle ne ferme pas tout : WebRTC n'obéit pas à ces politiques.

use std::fs;
use std::io::ErrorKind;
use std::num::NonZeroUsize;
use std::path::PathBuf;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};

const FORMAT: u32 = 1;
const TITRE_MAX: usize = 80;
const CONTENU_MAX: usize = 500_000;
const COPIES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(4);

/// Écrit avant la page du modèle : la politique s'applique à tout ce qui la suit, et rien ne peut la desserrer.
const PREAMBULE: &str = "<!doctype html><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; script-src 'unsafe-inline'; \
style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; form-action 'none'; \
base-uri 'none'\">\
<meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">\
<script>delete window.RTCPeerConnection;delete window.webkitRTCPeerConnection;</script>\n";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artefact {
    pub numero: u64,
    pub conversation: u64,
    pub titre: String,
    /// Dernière écriture, en millisecondes depuis 1970.
    pub date: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct Index {
    format: u32,
    /// Un numéro n'est jamais repris.
    prochain: u64,
    artefacts: Vec<Artefact>,
}

pub fn base(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("artefacts")
}

pub fn fichier(dossier: &Dossier, numero: u64) -> PathBuf {
    base(dossier).join(format!("{numero}.html"))
}

fn lire_index(dossier: &Dossier) -> Result<Index, String> {
    let chemin = base(dossier).join("index.json");
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Index {
                format: FORMAT,
                prochain: 1,
                artefacts: Vec::new(),
            });
        }
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    let index: Index = serde_json::from_str(&texte)
        .map_err(|e| format!("{} est illisible, rien n'a été modifié : {e}", chemin.display()))?;
    if index.format != FORMAT {
        return Err("les artefacts viennent d'une version plus récente de Pilote".to_owned());
    }
    Ok(index)
}

fn ecrire_index(dossier: &Dossier, index: &Index) -> Result<(), String> {
    let texte = serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?;
    ecrire_entier(&base(dossier).join("index.json"), &texte).map_err(|e| e.to_string())
}

pub fn lister(dossier: &Dossier) -> Result<Vec<Artefact>, String> {
    Ok(lire_index(dossier)?.artefacts)
}

/// Crée une page, ou remplace celle de `numero` si elle est de cette conversation. Rend son numéro.
pub fn ecrire(
    dossier: &Dossier,
    conversation: u64,
    titre: &str,
    contenu: &str,
    numero: Option<u64>,
    date: u64,
) -> Result<u64, String> {
    let titre: String = titre
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(TITRE_MAX)
        .collect();
    if titre.is_empty() || contenu.trim().is_empty() {
        return Err("il faut un titre et une page".to_owned());
    }
    if contenu.len() > CONTENU_MAX {
        return Err("page trop grosse".to_owned());
    }
    let mut index = lire_index(dossier)?;
    let numero = match numero {
        Some(numero) => {
            let ancien = index
                .artefacts
                .iter_mut()
                .find(|a| a.numero == numero && a.conversation == conversation)
                .ok_or_else(|| format!("pas d'artefact n° {numero} dans cette conversation"))?;
            ancien.titre = titre;
            ancien.date = date;
            sauvegardes::sauvegarder(dossier, &fichier(dossier, numero)).map_err(|e| e.to_string())?;
            numero
        }
        None => {
            let numero = index.prochain;
            index.prochain += 1;
            index.artefacts.push(Artefact {
                numero,
                conversation,
                titre,
                date,
            });
            numero
        }
    };
    let cible = fichier(dossier, numero);
    ecrire_entier(&cible, format!("{PREAMBULE}{contenu}").as_bytes()).map_err(|e| e.to_string())?;
    ecrire_index(dossier, &index)?;
    sauvegardes::elaguer(dossier, &cible, COPIES);
    Ok(numero)
}

/// La page telle que le modèle l'a écrite.
pub fn source(dossier: &Dossier, numero: u64) -> Result<String, String> {
    let texte =
        fs::read_to_string(fichier(dossier, numero)).map_err(|e| format!("lecture impossible : {e}"))?;
    Ok(texte.strip_prefix(PREAMBULE).unwrap_or(&texte).to_owned())
}

/// Retire un artefact, après en avoir gardé une copie.
pub fn supprimer(dossier: &Dossier, numero: u64) -> Result<(), String> {
    let mut index = lire_index(dossier)?;
    let avant = index.artefacts.len();
    index.artefacts.retain(|a| a.numero != numero);
    if index.artefacts.len() == avant {
        return Err("cet artefact n'existe plus".to_owned());
    }
    let cible = fichier(dossier, numero);
    if cible.is_file() {
        sauvegardes::sauvegarder(dossier, &cible).map_err(|e| e.to_string())?;
        fs::remove_file(&cible).map_err(|e| format!("suppression impossible : {e}"))?;
    }
    ecrire_index(dossier, &index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_politique_precede_toujours_la_page_du_modele() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let piege = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\"><p>x</p>";
        let numero = ecrire(&dossier, 1, "  Un \n titre ", piege, None, 5).unwrap();
        let ecrit = fs::read_to_string(fichier(&dossier, numero)).unwrap();
        assert!(ecrit.starts_with("<!doctype html>"));
        assert!(ecrit.find("default-src 'none'").unwrap() < ecrit.find("default-src *").unwrap());
        assert_eq!(source(&dossier, numero).unwrap(), piege);
        assert_eq!(lister(&dossier).unwrap()[0].titre, "Un titre");
    }

    #[test]
    fn on_ne_remplace_que_les_pages_de_sa_conversation() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let numero = ecrire(&dossier, 1, "a", "v1", None, 1).unwrap();
        assert!(ecrire(&dossier, 2, "a", "v2", Some(numero), 2).is_err());
        assert_eq!(ecrire(&dossier, 1, "b", "v2", Some(numero), 3).unwrap(), numero);
        assert_eq!(source(&dossier, numero).unwrap(), "v2");
        assert_eq!(sauvegardes::lister(&dossier).len(), 1);
    }

    #[test]
    fn supprimer_garde_une_copie_et_le_numero_ne_revient_pas() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let premier = ecrire(&dossier, 1, "a", "x", None, 1).unwrap();
        supprimer(&dossier, premier).unwrap();
        assert!(!fichier(&dossier, premier).exists() && lister(&dossier).unwrap().is_empty());
        assert!(supprimer(&dossier, premier).is_err());
        assert!(ecrire(&dossier, 1, "b", "y", None, 2).unwrap() > premier);
    }
}
