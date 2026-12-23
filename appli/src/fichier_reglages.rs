//! Les petits fichiers de réglages d'Atrium, un par sujet (`voix.json`, `passerelle.json`, `agent.json`, `linux.json`).
//!
//! Même règle que `reglages.json` (docs\CONTRAT.md, « Réglages ») : la lecture est tolérante, valeur par valeur, et un
//! fichier qui ne se relisait pas tel quel est copié avant d'être réécrit. Les bornes de chaque valeur restent à celui
//! qui lit : ceci ne juge que la forme.

use std::io::ErrorKind;
use std::path::Path;

use aria_coeur::donnees::ecrire_entier;
use aria_coeur::{Dossier, journal, sauvegardes};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// Les réglages lus, et si le fichier se lisait tel quel. Une valeur illisible reprend celle d'office, seule.
fn lire_texte<T: Serialize + DeserializeOwned + Default>(texte: &str) -> (T, bool) {
    if let Ok(reglages) = serde_json::from_str(texte) {
        return (reglages, true);
    }
    let (Ok(Value::Object(lus)), Ok(Value::Object(mut gardes))) = (
        serde_json::from_str::<Value>(texte),
        serde_json::to_value(T::default()),
    ) else {
        return (T::default(), false);
    };
    for (cle, valeur) in lus {
        let Some(d_office) = gardes.get(&cle).cloned() else {
            continue;
        };
        gardes.insert(cle.clone(), valeur);
        if T::deserialize(Value::Object(gardes.clone())).is_err() {
            gardes.insert(cle, d_office);
        }
    }
    (T::deserialize(Value::Object(gardes)).unwrap_or_default(), false)
}

/// Lit `nom` dans le dossier de données. Absent ou illisible en entier : les valeurs d'office.
pub fn lire<T: Serialize + DeserializeOwned + Default>(dossier: &Dossier, nom: &str) -> T {
    std::fs::read_to_string(dossier.racine().join(nom))
        .map(|texte| lire_texte(&texte).0)
        .unwrap_or_default()
}

fn se_lit_tel_quel<T: Serialize + DeserializeOwned + Default>(chemin: &Path) -> bool {
    match std::fs::read_to_string(chemin) {
        Ok(texte) => lire_texte::<T>(&texte).1,
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

/// Écrit `nom` dans le dossier de données. S'il ne se relisait pas tel quel, il est d'abord copié dans `sauvegardes\` ;
/// si la copie échoue, rien n'est écrit.
pub fn ecrire<T: Serialize + DeserializeOwned + Default>(
    dossier: &Dossier,
    nom: &str,
    reglages: &T,
) -> Result<(), String> {
    let chemin = dossier.racine().join(nom);
    let texte = serde_json::to_vec_pretty(reglages).map_err(|e| e.to_string())?;
    if !se_lit_tel_quel::<T>(&chemin) {
        sauvegardes::sauvegarder(dossier, &chemin).map_err(|e| e.to_string())?;
        journal::consigner(
            dossier,
            "réglages",
            &format!("{nom} ne se relisait pas tel quel : copie gardée dans les sauvegardes"),
        );
    }
    ecrire_entier(&chemin, &texte).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    struct Essai {
        coche: bool,
        nombre_de_tours: u8,
        noms: Vec<String>,
    }

    impl Default for Essai {
        fn default() -> Self {
            Self {
                coche: true,
                nombre_de_tours: 3,
                noms: Vec::new(),
            }
        }
    }

    fn copies(dossier: &Dossier) -> usize {
        sauvegardes::lister(dossier).len()
    }

    #[test]
    fn seule_la_valeur_illisible_reprend_celle_d_office() {
        for illisible in ["\"six\"", "300", "-1", "null", "[]"] {
            let texte = format!(r#"{{"coche":false,"nombreDeTours":{illisible},"noms":["a"],"inconnue":1}}"#);
            let (lu, intact) = lire_texte::<Essai>(&texte);
            assert_eq!(
                (lu.coche, lu.nombre_de_tours, lu.noms.len()),
                (false, 3, 1),
                "{illisible}"
            );
            assert!(!intact);
        }
    }

    #[test]
    fn ce_qui_n_est_pas_un_objet_json_donne_les_valeurs_d_office() {
        for texte in ["", "pas du json", "[1]", "12", "{\"coche\":fal"] {
            assert_eq!(lire_texte::<Essai>(texte), (Essai::default(), false), "{texte}");
        }
    }

    #[test]
    fn un_fichier_abime_est_copie_avant_d_etre_reecrit_et_un_fichier_sain_ne_l_est_pas() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert_eq!(lire::<Essai>(&dossier, "essai.json"), Essai::default());
        ecrire(&dossier, "essai.json", &Essai::default()).unwrap();
        ecrire(&dossier, "essai.json", &Essai::default()).unwrap();
        assert_eq!(copies(&dossier), 0);

        let abime = r#"{"coche":false,"nombreDeTours":"six"}"#;
        std::fs::write(temp.path().join("essai.json"), abime).unwrap();
        ecrire(&dossier, "essai.json", &lire::<Essai>(&dossier, "essai.json")).unwrap();
        let copies = sauvegardes::lister(&dossier);
        assert_eq!(copies.len(), 1);
        let copie = dossier.sauvegardes().join(&copies[0].nom);
        assert_eq!(std::fs::read_to_string(copie).unwrap(), abime);
        assert!(!lire::<Essai>(&dossier, "essai.json").coche);
        assert!(se_lit_tel_quel::<Essai>(&temp.path().join("essai.json")));
    }
}
