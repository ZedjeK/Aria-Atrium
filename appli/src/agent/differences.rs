//! Les différences entre deux textes, ligne par ligne, pour montrer ce qu'une écriture va changer.

use serde::Serialize;
use similar::{ChangeTag, TextDiff};

/// Au-delà, l'écran ne montre que le début.
const LIGNES_MAX: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ligne {
    /// « + » ajoutée, « - » retirée, « » inchangée, « … » passage non montré.
    pub signe: char,
    pub texte: String,
}

/// Les lignes changées avec trois lignes de contexte autour.
pub fn lignes(avant: &str, apres: &str) -> Vec<Ligne> {
    let comparaison = TextDiff::from_lines(avant, apres);
    let mut sortie = Vec::new();
    for (numero, groupe) in comparaison.grouped_ops(3).iter().enumerate() {
        if numero > 0 {
            sortie.push(Ligne {
                signe: '…',
                texte: String::new(),
            });
        }
        for operation in groupe {
            for changement in comparaison.iter_changes(operation) {
                if sortie.len() >= LIGNES_MAX {
                    sortie.push(Ligne {
                        signe: '…',
                        texte: "suite non montrée".to_owned(),
                    });
                    return sortie;
                }
                let signe = match changement.tag() {
                    ChangeTag::Delete => '-',
                    ChangeTag::Insert => '+',
                    ChangeTag::Equal => ' ',
                };
                sortie.push(Ligne {
                    signe,
                    texte: changement.value().trim_end_matches(['\r', '\n']).to_owned(),
                });
            }
        }
    }
    sortie
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resume(l: &[Ligne]) -> Vec<String> {
        l.iter().map(|l| format!("{}{}", l.signe, l.texte)).collect()
    }

    #[test]
    fn une_ligne_changee_se_voit_avec_son_contexte() {
        assert_eq!(
            resume(&lignes("a\nb\nc\n", "a\nB\nc\n")),
            [" a", "-b", "+B", " c"]
        );
        assert!(lignes("a\n", "a\n").is_empty());
    }

    #[test]
    fn un_fichier_neuf_est_entierement_ajoute_et_borne() {
        let long = "x\n".repeat(1000);
        let l = lignes("", &long);
        assert_eq!(l.len(), LIGNES_MAX + 1);
        assert_eq!(l.last().map(|l| l.signe), Some('…'));
    }
}
