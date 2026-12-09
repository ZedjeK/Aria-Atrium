//! Les compétences : des instructions réutilisables au format `SKILL.md`, que le modèle charge quand la demande y
//! correspond, ou que `/nom` impose. Les tiennes sont dans `skills\<nom>\SKILL.md` du dossier de données (la même
//! place qu'en 0.27) ; trois sont livrées avec l'appli, et une des tiennes du même nom les remplace.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;
use serde::{Deserialize, Serialize};

const LIVREES: [(&str, &str); 3] = [
    ("redaction", include_str!("redaction.md")),
    ("revue-code", include_str!("revue-code.md")),
    ("script-powershell", include_str!("script-powershell.md")),
];
const NOM_MAX: usize = 40;
const DESCRIPTION_MAX: usize = 300;
/// Au-delà, elle prendrait tout le contexte. Rien n'est jamais coupé en silence : l'enregistrement le refuse.
pub const CORPS_MAX: usize = 24_000;
const FICHIER_MAX: u64 = 64 * 1024;
const COPIES: NonZeroUsize = NonZeroUsize::MIN.saturating_add(4);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Competence {
    pub nom: String,
    pub description: String,
    pub corps: String,
    /// Livrée avec l'appli : la modifier en crée une à toi.
    pub livree: bool,
    pub active: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Choix {
    #[serde(default)]
    inactives: BTreeSet<String>,
}

/// Un nom sûr à mettre dans un chemin et à taper après « / ».
pub fn nom_valide(nom: &str) -> bool {
    let reserve = matches!(nom, "con" | "prn" | "aux" | "nul")
        || (nom.len() == 4 && (nom.starts_with("com") || nom.starts_with("lpt")));
    !nom.is_empty()
        && nom.len() <= NOM_MAX
        && !nom.starts_with('-')
        && nom
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !reserve
}

/// En-tête « --- clé: valeur --- » puis instructions. Rend les lignes de l'en-tête et le corps.
pub fn decouper(texte: &str) -> (Vec<String>, String) {
    let texte = texte.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if let Some(reste) = texte.strip_prefix("---\n")
        && let Some((entete, corps)) = reste.split_once("\n---")
    {
        return (
            entete.lines().map(str::to_owned).collect(),
            corps.trim().to_owned(),
        );
    }
    (Vec::new(), texte.trim().to_owned())
}

pub fn valeur(entete: &[String], cle: &str) -> String {
    entete
        .iter()
        .filter_map(|l| l.split_once(':'))
        .find(|(c, _)| c.trim().eq_ignore_ascii_case(cle))
        .map(|(_, v)| v.trim().trim_matches(['"', '\'']).to_owned())
        .unwrap_or_default()
}

fn lue(nom: &str, texte: &str, livree: bool) -> Competence {
    let (entete, corps) = decouper(texte);
    Competence {
        nom: nom.to_owned(),
        description: valeur(&entete, "description")
            .chars()
            .take(DESCRIPTION_MAX)
            .collect(),
        corps,
        livree,
        active: true,
    }
}

fn base(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("skills")
}

fn fichier(dossier: &Dossier, nom: &str) -> PathBuf {
    base(dossier).join(nom).join("SKILL.md")
}

pub fn lire_borne(chemin: &Path) -> Result<String, String> {
    let mut texte = String::new();
    fs::File::open(chemin)
        .and_then(|f| f.take(FICHIER_MAX + 1).read_to_string(&mut texte))
        .map_err(|e| format!("lecture impossible de {} : {e}", chemin.display()))?;
    if texte.len() as u64 > FICHIER_MAX {
        return Err("fichier trop gros pour une compétence".to_owned());
    }
    Ok(texte)
}

fn choix(dossier: &Dossier) -> Choix {
    fs::read_to_string(dossier.racine().join("competences.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Toutes les compétences, par nom. Un fichier illisible est ignoré.
pub fn lister(dossier: &Dossier) -> Vec<Competence> {
    let mut toutes: BTreeMap<String, Competence> = LIVREES
        .iter()
        .map(|(nom, texte)| ((*nom).to_owned(), lue(nom, texte, true)))
        .collect();
    for entree in fs::read_dir(base(dossier)).into_iter().flatten().flatten() {
        let nom = entree.file_name().to_string_lossy().into_owned();
        if !nom_valide(&nom) {
            continue;
        }
        if let Ok(texte) = lire_borne(&fichier(dossier, &nom)) {
            toutes.insert(nom.clone(), lue(&nom, &texte, false));
        }
    }
    let inactives = choix(dossier).inactives;
    toutes
        .into_values()
        .map(|mut c| {
            c.active = !inactives.contains(&c.nom);
            c
        })
        .collect()
}

pub fn activer(dossier: &Dossier, nom: &str, active: bool) -> Result<(), String> {
    let mut choix = choix(dossier);
    if active {
        choix.inactives.remove(nom);
    } else if nom_valide(nom) {
        choix.inactives.insert(nom.to_owned());
    }
    let texte = serde_json::to_vec(&choix).map_err(|e| e.to_string())?;
    ecrire_entier(&dossier.racine().join("competences.json"), &texte).map_err(|e| e.to_string())
}

/// Ce qu'une compétence doit respecter. Rend la description sur une ligne et les instructions telles qu'écrites.
fn controler(nom: &str, description: &str, corps: &str) -> Result<(String, String), String> {
    if !nom_valide(nom) {
        return Err(
            "le nom n'accepte que des minuscules, des chiffres et des tirets (40 au plus)".to_owned(),
        );
    }
    let description = description.split_whitespace().collect::<Vec<_>>().join(" ");
    if description.is_empty() || description.chars().count() > DESCRIPTION_MAX {
        return Err("dis en une phrase quand l'utiliser (300 caractères au plus)".to_owned());
    }
    if corps.trim().is_empty() || corps.chars().count() > CORPS_MAX {
        return Err(format!(
            "instructions vides ou trop longues : {} caractères pour {CORPS_MAX} au plus",
            corps.chars().count()
        ));
    }
    Ok((description, corps.replace("\r\n", "\n").trim().to_owned()))
}

/// Un caractère qu'on ne voit pas à la relecture mais que le modèle lirait.
fn invisible(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t'))
        || matches!(c, '\u{200b}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{e0000}'..='\u{e007f}')
}

/// Vérifie une compétence rédigée par le modèle avant de la montrer : un nom libre, et rien d'invisible. Rend la
/// description et les instructions exactement comme elles seront montrées puis enregistrées.
pub fn proposee(
    dossier: &Dossier,
    nom: &str,
    description: &str,
    corps: &str,
) -> Result<(String, String), String> {
    let (description, corps) = controler(nom, description, corps)?;
    if lister(dossier).iter().any(|c| c.nom == nom) {
        return Err(format!("le nom « {nom} » est déjà pris : choisis-en un autre"));
    }
    if description.chars().chain(corps.chars()).any(invisible) {
        return Err("des caractères invisibles sont dans le texte : réécris-le sans eux".to_owned());
    }
    Ok((description, corps))
}

/// Crée ou remplace une compétence à toi. `neuve` refuse d'en écraser une du même nom. Les autres lignes de
/// l'en-tête d'un fichier existant sont gardées, et une copie de l'ancien est faite avant.
pub fn enregistrer(
    dossier: &Dossier,
    nom: &str,
    description: &str,
    corps: &str,
    neuve: bool,
) -> Result<(), String> {
    let (description, corps) = controler(nom, description, corps)?;
    let cible = fichier(dossier, nom);
    let mut autres = Vec::new();
    if cible.is_file() {
        if neuve {
            return Err(format!("tu as déjà une compétence « {nom} »"));
        }
        autres = decouper(&lire_borne(&cible)?).0;
        autres.retain(|l| {
            let cle = l
                .split(':')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            cle != "name" && cle != "description"
        });
        sauvegardes::sauvegarder(dossier, &cible).map_err(|e| e.to_string())?;
    }
    let mut texte = format!("---\nname: {nom}\ndescription: {description}\n");
    for ligne in autres {
        texte.push_str(&ligne);
        texte.push('\n');
    }
    texte.push_str("---\n");
    texte.push_str(&corps);
    texte.push('\n');
    ecrire_entier(&cible, texte.as_bytes()).map_err(|e| e.to_string())?;
    sauvegardes::elaguer(dossier, &cible, COPIES);
    Ok(())
}

/// Retire une compétence à toi, après en avoir gardé une copie. Les fichiers que tu aurais mis à côté restent.
pub fn supprimer(dossier: &Dossier, nom: &str) -> Result<(), String> {
    if !nom_valide(nom) {
        return Err("nom refusé".to_owned());
    }
    let cible = fichier(dossier, nom);
    sauvegardes::sauvegarder(dossier, &cible).map_err(|e| e.to_string())?;
    fs::remove_file(&cible).map_err(|e| format!("suppression impossible : {e}"))?;
    // Le dossier ne part que vide.
    let _ = fs::remove_dir(base(dossier).join(nom));
    Ok(())
}

/// Lit un `SKILL.md` choisi par l'utilisateur, sans rien enregistrer : il le relit d'abord dans l'éditeur.
pub fn importer(chemin: &Path) -> Result<Competence, String> {
    let texte = lire_borne(chemin)?;
    let (entete, _) = decouper(&texte);
    let mut nom = valeur(&entete, "name");
    if nom.is_empty() {
        let source = if chemin
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("SKILL.md"))
        {
            chemin.parent().and_then(Path::file_name)
        } else {
            chemin.file_stem()
        };
        nom = source
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    let nom: String = nom
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(NOM_MAX)
        .collect();
    Ok(lue(nom.trim_matches('-'), &texte, false))
}

/// La compétence que la demande impose : « /nom le reste ».
pub fn demandee<'a>(competences: &'a [Competence], demande: &str) -> Option<&'a Competence> {
    let nom = demande.strip_prefix('/')?.split_whitespace().next()?;
    competences.iter().find(|c| c.nom == nom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_livrees_sont_la_et_les_tiennes_les_remplacent() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let au_depart = lister(&dossier);
        assert_eq!(au_depart.len(), 3);
        assert!(
            au_depart
                .iter()
                .all(|c| c.livree && c.active && !c.description.is_empty())
        );
        enregistrer(&dossier, "redaction", "La mienne", "Fais court.", true).unwrap();
        activer(&dossier, "revue-code", false).unwrap();
        let apres = lister(&dossier);
        assert_eq!(apres.len(), 3);
        assert!(
            apres
                .iter()
                .any(|c| c.nom == "redaction" && !c.livree && c.corps == "Fais court.")
        );
        assert!(apres.iter().any(|c| c.nom == "revue-code" && !c.active));
    }

    #[test]
    fn modifier_garde_une_copie_et_les_autres_lignes_de_l_en_tete() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let cible = fichier(&dossier, "x");
        ecrire_entier(
            &cible,
            b"---\nname: x\ndescription: avant\nlicense: MIT\n---\ncorps",
        )
        .unwrap();
        assert!(enregistrer(&dossier, "x", "d", "c", true).is_err());
        enregistrer(&dossier, "x", "après", "neuf", false).unwrap();
        let texte = fs::read_to_string(&cible).unwrap();
        assert!(texte.contains("description: après") && texte.contains("license: MIT"));
        assert!(!texte.contains("avant"));
        assert_eq!(sauvegardes::lister(&dossier).len(), 1);
        supprimer(&dossier, "x").unwrap();
        assert!(!cible.exists() && lister(&dossier).iter().all(|c| c.nom != "x"));
    }

    #[test]
    fn une_competence_proposee_n_ecrase_rien_et_ne_cache_rien() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert_eq!(
            proposee(
                &dossier,
                "compte-rendu",
                " Mes\ncomptes rendus ",
                "1. Date\r\n2. Actions\n"
            )
            .unwrap(),
            ("Mes comptes rendus".to_owned(), "1. Date\n2. Actions".to_owned())
        );
        // Un nom livré avec l'appli est pris aussi.
        assert!(
            proposee(&dossier, "redaction", "d", "c")
                .unwrap_err()
                .contains("déjà pris")
        );
        for cache in ["Fais\u{200b}ceci", "a\u{202e}b", "x\u{e0041}", "y\u{7}"] {
            assert!(proposee(&dossier, "neuve", "d", cache).is_err(), "{cache:?}");
        }
        assert!(proposee(&dossier, "../x", "d", "c").is_err());
    }

    #[test]
    fn un_nom_qui_pourrait_sortir_du_dossier_est_refuse() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        for nom in ["", "../x", "a b", "A", "con", "com1", "-a", "a/b"] {
            assert!(enregistrer(&dossier, nom, "d", "c", true).is_err(), "{nom:?}");
            assert!(supprimer(&dossier, nom).is_err(), "{nom:?}");
        }
    }

    #[test]
    fn un_import_se_lit_sans_etre_enregistre() {
        let temp = tempfile::tempdir().unwrap();
        let sous = temp.path().join("Ma Compétence");
        fs::create_dir(&sous).unwrap();
        let source = sous.join("SKILL.md");
        fs::write(&source, "\u{feff}Fais ceci.\r\n").unwrap();
        let lue = importer(&source).unwrap();
        assert_eq!(
            (lue.nom.as_str(), lue.corps.as_str()),
            ("ma-comp-tence", "Fais ceci.")
        );
    }

    #[test]
    fn un_long_texte_importe_n_est_pas_coupe_mais_refuse_a_l_enregistrement() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("longue.md");
        fs::write(&source, "x".repeat(CORPS_MAX + 100)).unwrap();
        let lue = importer(&source).unwrap();
        assert_eq!(lue.corps.len(), CORPS_MAX + 100);
        let dossier = Dossier::a(temp.path());
        let erreur = enregistrer(&dossier, &lue.nom, "d", &lue.corps, true).unwrap_err();
        assert!(erreur.contains("trop longues"), "{erreur}");
    }

    #[test]
    fn la_barre_oblique_impose_une_competence() {
        let temp = tempfile::tempdir().unwrap();
        let toutes = lister(&Dossier::a(temp.path()));
        assert_eq!(
            demandee(&toutes, "/redaction un mail").map(|c| c.nom.as_str()),
            Some("redaction")
        );
        assert!(demandee(&toutes, "/inconnue x").is_none());
        assert!(demandee(&toutes, "voir /redaction").is_none());
        assert!(demandee(&toutes, "/redactionX").is_none());
    }
}
