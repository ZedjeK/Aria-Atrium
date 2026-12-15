//! L'export d'une conversation en Markdown : ce qui s'est dit, lisible hors de l'appli.
//!
//! Le fichier garde les demandes, les réponses, les résumés et les vérifications, dans l'ordre. Il ne garde ni la
//! réflexion du modèle, ni les arguments et les résultats des outils (ils peuvent porter des chemins, des commandes ou
//! des secrets) : un appel n'y tient qu'en une ligne, par son nom. Les pièces jointes y sont citées par leur nom.

use std::path::Path;

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::sauvegardes;

use crate::messages::{Appel, Message, Role};

/// Le titre sur une seule ligne, sans rien qui casse un titre Markdown.
fn titre_propre(titre: &str) -> String {
    let une_ligne = titre.split_whitespace().collect::<Vec<_>>().join(" ");
    if une_ligne.is_empty() {
        "Conversation".to_owned()
    } else {
        une_ligne
    }
}

/// Un texte cité : chaque ligne précédée de `> `.
fn cite(texte: &str) -> String {
    texte
        .trim_end()
        .lines()
        .map(|l| {
            if l.is_empty() {
                ">".to_owned()
            } else {
                format!("> {l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Les appels d'outils, un par ligne ; ceux d'un agent, indentés dessous.
fn lignes_d_appels(appels: &[Appel], retrait: usize, sortie: &mut String) {
    for appel in appels {
        let refuse = if appel.refuse { " (refusé)" } else { "" };
        sortie.push_str(&format!(
            "{}- Outil : `{}`{refuse}\n",
            "  ".repeat(retrait),
            appel.nom
        ));
        lignes_d_appels(&appel.sous, retrait + 1, sortie);
    }
}

/// Une conversation de l'utilisateur, au format Markdown ; `None` s'il n'y a encore aucune demande.
pub fn en_markdown(titre: &str, messages: &[Message]) -> Option<String> {
    if !messages.iter().any(|m| m.role == Role::User) {
        return None;
    }
    let mut texte = format!("# {}\n", titre_propre(titre));
    for message in messages {
        match message.role {
            Role::User => {
                texte.push_str("\n## Toi\n\n");
                texte.push_str(message.contenu.trim_end());
                texte.push('\n');
                if !message.pieces.is_empty() {
                    let noms: Vec<&str> = message.pieces.iter().map(|p| p.nom.as_str()).collect();
                    texte.push_str(&format!("\nPièces jointes : {}\n", noms.join(", ")));
                }
            }
            Role::Assistant => {
                texte.push_str("\n## Assistant\n\n");
                if !message.appels.is_empty() {
                    lignes_d_appels(&message.appels, 0, &mut texte);
                    texte.push('\n');
                }
                if !message.contenu.trim().is_empty() {
                    texte.push_str(message.contenu.trim_end());
                    texte.push('\n');
                }
                if message.coupee {
                    texte.push_str("\n*La réponse s'est arrêtée à la longueur maximale.*\n");
                }
            }
            Role::Resume => {
                texte.push_str("\n## Résumé de la conversation\n\n");
                texte.push_str(&cite(&message.contenu));
                texte.push('\n');
            }
            Role::Verification => {
                texte.push_str("\n## Vérification\n\n");
                texte.push_str(&cite(&message.contenu));
                texte.push('\n');
            }
        }
    }
    Some(texte)
}

/// Écrit l'export dans le fichier que l'utilisateur a choisi. Un fichier qui existe déjà est copié d'abord dans
/// `sauvegardes\`, et rien n'est écrit si la copie échoue.
///
/// Pas `aria_coeur::fichiers::reecrire` : il note le chemin du fichier au Journal, ce qui désigne l'utilisateur.
pub fn ecrire(dossier: &Dossier, chemin: &Path, markdown: &str) -> Result<(), String> {
    if chemin.is_file() {
        sauvegardes::sauvegarder(dossier, chemin)
            .map_err(|e| format!("l'ancien fichier n'a pas pu être copié, rien n'est écrit : {e}"))?;
    }
    ecrire_entier(chemin, markdown.as_bytes()).map_err(|e| format!("le fichier n'a pas pu être écrit : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pieces::{Genre, Piece};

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
    fn une_conversation_sans_demande_ne_s_exporte_pas() {
        assert!(en_markdown("Vide", &[]).is_none());
        assert!(en_markdown("Vide", &[message(Role::Assistant, "bonjour")]).is_none());
    }

    #[test]
    fn les_demandes_et_les_reponses_gardent_leur_ordre() {
        let fil = [
            message(Role::User, "Quelle heure ?"),
            message(Role::Assistant, "Il est midi."),
        ];
        let md = en_markdown("L'heure", &fil).unwrap();
        assert_eq!(
            md,
            "# L'heure\n\n## Toi\n\nQuelle heure ?\n\n## Assistant\n\nIl est midi.\n"
        );
    }

    #[test]
    fn un_appel_d_outil_tient_en_une_ligne_sans_arguments_ni_resultat() {
        let mut reponse = message(Role::Assistant, "Fait.");
        reponse.appels = vec![Appel {
            nom: "ecrire_fichier".to_owned(),
            arguments: "{\"chemin\":\"secret.txt\",\"contenu\":\"jeton-123\"}".to_owned(),
            resultat: "écrit".to_owned(),
            sous: vec![Appel {
                nom: "lire_fichier".to_owned(),
                refuse: true,
                ..Appel::default()
            }],
            ..Appel::default()
        }];
        let md = en_markdown("Essai", &[message(Role::User, "écris"), reponse]).unwrap();
        assert!(md.contains("- Outil : `ecrire_fichier`\n  - Outil : `lire_fichier` (refusé)\n"));
        assert!(!md.contains("jeton-123") && !md.contains("secret.txt"));
    }

    #[test]
    fn la_reflexion_du_modele_n_est_pas_exportee() {
        let mut reponse = message(Role::Assistant, "Voilà.");
        reponse.reflexion = Some("pensée cachée".to_owned());
        let md = en_markdown("R", &[message(Role::User, "q"), reponse]).unwrap();
        assert!(!md.contains("pensée cachée"));
    }

    #[test]
    fn les_pieces_jointes_sont_citees_par_leur_nom() {
        let mut demande = message(Role::User, "regarde");
        demande.pieces = vec![Piece {
            nom: "photo.png".to_owned(),
            genre: Genre::Image,
            fichier: "abc.png".to_owned(),
            taille: 10,
            donnees: Some("data:image/png;base64,AAAA".to_owned()),
        }];
        let md = en_markdown("P", &[demande]).unwrap();
        assert!(md.contains("Pièces jointes : photo.png\n"));
        assert!(!md.contains("abc.png") && !md.contains("base64"));
    }

    #[test]
    fn un_resume_et_une_verification_sont_cites() {
        let fil = [
            message(Role::User, "q"),
            message(Role::Resume, "Le plan.\n\nLa suite."),
            message(Role::Verification, "tout passe"),
        ];
        let md = en_markdown("V", &fil).unwrap();
        assert!(md.contains("## Résumé de la conversation\n\n> Le plan.\n>\n> La suite.\n"));
        assert!(md.contains("## Vérification\n\n> tout passe\n"));
    }

    #[test]
    fn un_titre_sur_plusieurs_lignes_ou_vide_reste_un_titre() {
        let fil = [message(Role::User, "q")];
        assert!(
            en_markdown("Deux\n## lignes", &fil)
                .unwrap()
                .starts_with("# Deux ## lignes\n")
        );
        assert!(en_markdown("  ", &fil).unwrap().starts_with("# Conversation\n"));
    }

    #[test]
    fn une_reponse_coupee_le_dit() {
        let mut reponse = message(Role::Assistant, "Début");
        reponse.coupee = true;
        let md = en_markdown("C", &[message(Role::User, "q"), reponse]).unwrap();
        assert!(md.contains("*La réponse s'est arrêtée à la longueur maximale.*"));
    }

    #[test]
    fn un_fichier_neuf_est_cree_sans_copie() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let cible = temp.path().join("export.md");
        ecrire(&dossier, &cible, "# Neuf\n").unwrap();
        assert_eq!(std::fs::read_to_string(&cible).unwrap(), "# Neuf\n");
        assert!(!dossier.sauvegardes().exists());
    }

    #[test]
    fn un_fichier_existant_est_copie_avant_d_etre_remplace() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let cible = temp.path().join("export.md");
        std::fs::write(&cible, "ancien").unwrap();
        ecrire(&dossier, &cible, "nouveau").unwrap();
        assert_eq!(std::fs::read_to_string(&cible).unwrap(), "nouveau");
        let copies: Vec<_> = std::fs::read_dir(dossier.sauvegardes())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|f| f.path().extension().is_some_and(|e| e == "md"))
            .collect();
        assert_eq!(copies.len(), 1);
        assert_eq!(std::fs::read_to_string(copies[0].path()).unwrap(), "ancien");
    }

    #[test]
    fn une_ecriture_impossible_dit_pourquoi_et_ne_touche_pas_au_journal() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        // Une destination dont le « dossier parent » est un fichier : l'écriture échoue, avec un message.
        let fichier = temp.path().join("plat");
        std::fs::write(&fichier, "x").unwrap();
        let erreur = ecrire(&dossier, &fichier.join("export.md"), "x").unwrap_err();
        assert!(erreur.starts_with("le fichier n'a pas pu être écrit"));
        assert!(!dossier.racine().join("journal.json").exists());
    }
}
