//! Supprimer un modèle, sur demande : ses fichiers partent à la Corbeille de Windows, d'où ils se restaurent. Les
//! réglages du modèle sont gardés, pour le cas où il revient.

use std::fs;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::corbeille::{self, Issue};

use super::morceau;

fn nom_de(fichier: &Path) -> String {
    fichier
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// La vision et les brouillons d'accélération accompagnent un modèle : ce n'en sont pas.
fn accompagne(nom: &str) -> bool {
    let nom = nom.to_lowercase();
    nom.contains("mmproj") || nom.starts_with("mtp-")
}

/// Le nom sans numéro de morceau.
fn base(nom: &str) -> String {
    morceau(nom).map_or_else(|| nom.to_owned(), |(base, ..)| base.to_owned())
}

/// Les fichiers d'un modèle : tous ses morceaux, et ce qui l'accompagne s'il était le dernier modèle de son dossier.
pub fn fichiers(premier: &Path) -> Result<Vec<PathBuf>, String> {
    let dossier = premier
        .parent()
        .ok_or_else(|| "chemin du modèle inattendu".to_owned())?;
    let lui = base(&nom_de(premier));
    let entrees = fs::read_dir(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    let (mut siens, mut autour, mut un_autre) = (Vec::new(), Vec::new(), false);
    for chemin in entrees.flatten().map(|e| e.path()) {
        let est_gguf = chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("gguf"));
        if !est_gguf || !chemin.is_file() {
            continue;
        }
        let nom = nom_de(&chemin);
        if accompagne(&nom) {
            autour.push(chemin);
        } else if base(&nom) == lui {
            siens.push(chemin);
        } else {
            un_autre = true;
        }
    }
    if !un_autre {
        siens.append(&mut autour);
    }
    siens.sort();
    if siens.is_empty() {
        return Err("ce modèle n'est plus là : actualise la liste".to_owned());
    }
    Ok(siens)
}

/// Retire les dossiers laissés vides, sans jamais retirer `racine`. `remove_dir` refuse un dossier qui a du contenu.
pub fn retirer_dossiers_vides(depart: &Path, racine: &Path) {
    let mut ici = depart;
    while ici != racine && ici.starts_with(racine) && fs::remove_dir(ici).is_ok() {
        let Some(parent) = ici.parent() else { return };
        ici = parent;
    }
}

/// L'ordre du départ. Un modèle découpé dont un morceau est refusé doit rester dans la liste, d'où il se supprime à
/// nouveau : son premier morceau, celui que la liste montre, part après les autres. Ce qui l'accompagne part en dernier :
/// un modèle refusé garde sa vision.
fn dans_l_ordre(premier: &Path, mut fichiers: Vec<PathBuf>) -> Vec<PathBuf> {
    fichiers.sort_by_key(|f| (accompagne(&nom_de(f)), f == premier));
    fichiers
}

/// Ce qu'une suppression a donné.
#[derive(Debug, PartialEq, Eq)]
pub struct Bilan {
    /// Le nombre de fichiers partis à la Corbeille.
    pub partis: usize,
    /// Ce qui est resté et pourquoi, pour l'utilisateur ; `None` si tout est parti.
    pub reste: Option<String>,
}

/// Met les fichiers d'un modèle à la Corbeille, par le socle, qui refuse ce qu'elle effacerait pour de bon (décision
/// 0023). S'arrête au premier refus : le moins possible est parti.
///
/// # Errors
/// Le premier fichier est refusé : rien n'a bougé, et le message dit pourquoi.
pub fn a_la_corbeille(dossier: &Dossier, premier: &Path, fichiers: Vec<PathBuf>) -> Result<Bilan, String> {
    envoyer_un_par_un(premier, fichiers, |fichier| {
        corbeille::envoyer(dossier, &[fichier.to_path_buf()])
            .pop()
            .map_or_else(
                || Issue::Refuse("Windows n'a rien répondu".to_owned()),
                |e| e.issue,
            )
    })
}

fn envoyer_un_par_un(
    premier: &Path,
    fichiers: Vec<PathBuf>,
    mut envoyer: impl FnMut(&Path) -> Issue,
) -> Result<Bilan, String> {
    let total = fichiers.len();
    let mut perdus: Vec<String> = Vec::new();
    for (partis, fichier) in dans_l_ordre(premier, fichiers).iter().enumerate() {
        let nom = fichier
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match envoyer(fichier) {
            Issue::EnCorbeille => {}
            Issue::Perdu => perdus.push(nom),
            Issue::Refuse(raison) => {
                let ou = fichier.parent().unwrap_or(fichier).display();
                let refus = format!("« {nom} » reste à sa place : {raison}.");
                if partis == 0 {
                    return Err(format!(
                        "Rien n'a été supprimé. {refus} Tu peux aussi le supprimer toi-même dans l'Explorateur : {ou}"
                    ));
                }
                let suite = if accompagne(&nom_de(fichier)) {
                    "Le modèle, lui, est parti.".to_owned()
                } else {
                    format!(
                        "{partis} fichier(s) sur {total} sont déjà partis, le modèle est incomplet : supprime-le à \
                         nouveau, ou restaure-les depuis la Corbeille."
                    )
                };
                return Ok(Bilan {
                    partis: partis - perdus.len(),
                    reste: Some(format!(
                        "{refus} {suite} Son dossier : {ou}{}",
                        des_perdus(&perdus)
                    )),
                });
            }
        }
    }
    let reste = (!perdus.is_empty()).then(|| format!("Le modèle est supprimé.{}", des_perdus(&perdus)));
    Ok(Bilan {
        partis: total - perdus.len(),
        reste,
    })
}

/// Ce que Windows a effacé sans le garder : tout est fait pour que cela n'arrive pas, mais l'utilisateur doit le savoir.
fn des_perdus(perdus: &[String]) -> String {
    if perdus.is_empty() {
        return String::new();
    }
    format!(
        " Windows a effacé pour de bon, sans le mettre à la Corbeille : {}.",
        perdus.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poser(dossier: &Path, noms: &[&str]) {
        fs::create_dir_all(dossier).unwrap();
        for nom in noms {
            fs::write(dossier.join(nom), b"x").unwrap();
        }
    }

    fn noms(fichiers: &[PathBuf]) -> Vec<String> {
        fichiers
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn tous_les_morceaux_partent_et_la_vision_seulement_avec_le_dernier_modele() {
        let temp = tempfile::tempdir().unwrap();
        let ici = temp.path();
        poser(
            ici,
            &[
                "m-00001-of-00002.gguf",
                "m-00002-of-00002.gguf",
                "mmproj-m.gguf",
                "mtp-m.gguf",
                "note.txt",
            ],
        );
        let premier = ici.join("m-00001-of-00002.gguf");
        assert_eq!(
            noms(&fichiers(&premier).unwrap()),
            [
                "m-00001-of-00002.gguf",
                "m-00002-of-00002.gguf",
                "mmproj-m.gguf",
                "mtp-m.gguf"
            ]
        );
        // Un second modèle à côté peut encore se servir de la vision.
        poser(ici, &["m-q8.gguf"]);
        assert_eq!(
            noms(&fichiers(&premier).unwrap()),
            ["m-00001-of-00002.gguf", "m-00002-of-00002.gguf"]
        );
        assert_eq!(noms(&fichiers(&ici.join("m-q8.gguf")).unwrap()), ["m-q8.gguf"]);
        assert!(fichiers(&ici.join("parti.gguf")).is_err());
    }

    #[test]
    fn les_dossiers_vides_partent_sans_la_racine_ni_ce_qui_sert() {
        let temp = tempfile::tempdir().unwrap();
        let racine = temp.path().join("modeles");
        let depot = racine.join("auteur").join("depot");
        fs::create_dir_all(&depot).unwrap();
        poser(&racine.join("autre"), &["a.gguf"]);
        retirer_dossiers_vides(&depot, &racine);
        assert!(!racine.join("auteur").exists());
        assert!(racine.join("autre").join("a.gguf").is_file());
        let seul = temp.path().join("vide");
        fs::create_dir_all(&seul).unwrap();
        retirer_dossiers_vides(&seul, &seul);
        assert!(seul.is_dir());
    }

    /// Joue un envoi où `refuse` reste à sa place et `perdu` est effacé ; rend l'ordre des essais et le bilan.
    fn jouer(noms: &[&str], refuse: &str, perdu: &str) -> (Vec<String>, Result<Bilan, String>) {
        let ici = Path::new("modeles");
        let premier = ici.join(noms[0]);
        let mut vus = Vec::new();
        let bilan = envoyer_un_par_un(&premier, noms.iter().map(|n| ici.join(n)).collect(), |f| {
            let nom = f.file_name().unwrap().to_string_lossy().into_owned();
            vus.push(nom.clone());
            if nom == refuse {
                Issue::Refuse("il est ouvert dans un autre programme".to_owned())
            } else if nom == perdu {
                Issue::Perdu
            } else {
                Issue::EnCorbeille
            }
        });
        (vus, bilan)
    }

    const DECOUPE: [&str; 4] = [
        "m-00001-of-00003.gguf",
        "m-00002-of-00003.gguf",
        "m-00003-of-00003.gguf",
        "mmproj-m.gguf",
    ];

    #[test]
    fn le_morceau_que_montre_la_liste_part_apres_les_autres_et_la_vision_en_dernier() {
        let (vus, bilan) = jouer(&DECOUPE, "", "");
        assert_eq!(vus, [DECOUPE[1], DECOUPE[2], DECOUPE[0], DECOUPE[3]]);
        assert_eq!(
            bilan,
            Ok(Bilan {
                partis: 4,
                reste: None
            })
        );
    }

    #[test]
    fn un_modele_refuse_ne_perd_rien_pas_meme_sa_vision() {
        let (vus, bilan) = jouer(&["m.gguf", "mmproj-m.gguf"], "m.gguf", "");
        assert_eq!(vus, ["m.gguf"]);
        let erreur = bilan.unwrap_err();
        assert!(erreur.starts_with("Rien n'a été supprimé."), "{erreur}");
        assert!(
            erreur.contains("« m.gguf » reste à sa place : il est ouvert"),
            "{erreur}"
        );
        assert!(erreur.contains("Explorateur : modeles"), "{erreur}");
    }

    #[test]
    fn un_morceau_refuse_en_route_arrete_l_envoi_et_se_dit() {
        let (vus, bilan) = jouer(&DECOUPE, DECOUPE[2], "");
        assert_eq!(
            vus,
            [DECOUPE[1], DECOUPE[2]],
            "le premier morceau reste dans la liste"
        );
        let bilan = bilan.unwrap();
        assert_eq!(bilan.partis, 1);
        let reste = bilan.reste.unwrap();
        assert!(reste.contains("1 fichier(s) sur 4 sont déjà partis"), "{reste}");
        assert!(
            reste.contains("supprime-le à nouveau, ou restaure-les"),
            "{reste}"
        );
    }

    #[test]
    fn une_vision_refusee_ne_fait_pas_croire_le_modele_encore_la() {
        let (_, bilan) = jouer(&["m.gguf", "mmproj-m.gguf"], "mmproj-m.gguf", "");
        let bilan = bilan.unwrap();
        assert_eq!(bilan.partis, 1);
        let reste = bilan.reste.unwrap();
        assert!(reste.contains("« mmproj-m.gguf » reste") && reste.contains("Le modèle, lui, est parti."));
    }

    #[test]
    fn un_fichier_efface_par_windows_se_dit() {
        let (_, bilan) = jouer(&["m.gguf", "mmproj-m.gguf"], "", "m.gguf");
        let bilan = bilan.unwrap();
        assert_eq!(bilan.partis, 1);
        assert!(
            bilan
                .reste
                .unwrap()
                .contains("effacé pour de bon, sans le mettre à la Corbeille : m.gguf.")
        );
    }
}
