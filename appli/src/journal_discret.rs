//! Le contrat : rien au journal qui dise quelque chose de l'utilisateur, l'export de diagnostic recopie ses lignes telles
//! quelles. Ce test relit chaque appel et refuse les noms qu'il choisit (site, compétence, extension, dépôt, fichier).

/// Ce qu'un appel à `consigner` ne doit pas reprendre.
const INTERDITS: [&str; 8] = [
    "{nom}",
    "{noms}",
    "{site}",
    "{depot}",
    "{depot.nom}",
    "extension.serveur",
    "extension.outil",
    "connecteur.id",
];

const SOURCES: [(&str, &str); 2] = [
    ("commandes.rs", include_str!("commandes.rs")),
    ("mcp/commandes.rs", include_str!("mcp/commandes.rs")),
];

/// Chaque appel à `consigner`, avec la construction de son bilan s'il est préparé juste avant.
fn appels(source: &str) -> Vec<String> {
    let lignes: Vec<&str> = source.lines().collect();
    let mut trouves = Vec::new();
    for (i, ligne) in lignes.iter().enumerate() {
        if !ligne.contains("consigner(") {
            continue;
        }
        let mut fin = i;
        let mut ouvertes = 0i32;
        while let Some(l) = lignes.get(fin) {
            ouvertes += l.matches('(').count() as i32 - l.matches(')').count() as i32;
            if ouvertes <= 0 {
                break;
            }
            fin += 1;
        }
        let debut = (i.saturating_sub(8)..i)
            .rev()
            .find(|&k| {
                lignes
                    .get(k)
                    .is_some_and(|l| l.contains("let bilan") || l.contains("let texte"))
            })
            .unwrap_or(i);
        trouves.push(lignes.get(debut..=fin).map(|l| l.join("\n")).unwrap_or_default());
    }
    trouves
}

#[test]
fn aucune_ligne_du_journal_ne_reprend_un_nom_choisi_par_l_utilisateur() {
    let fautifs: Vec<String> = SOURCES
        .iter()
        .flat_map(|(fichier, source)| appels(source).into_iter().map(move |a| (*fichier, a)))
        .filter(|(_, appel)| INTERDITS.iter().any(|i| appel.contains(i)))
        .map(|(fichier, appel)| {
            format!(
                "{fichier} : {}",
                appel.split_whitespace().collect::<Vec<_>>().join(" ")
            )
        })
        .collect();
    assert!(
        fautifs.is_empty(),
        "{} ligne(s) :\n{}",
        fautifs.len(),
        fautifs.join("\n")
    );
}

#[test]
fn les_fichiers_de_l_utilisateur_ne_s_ecrivent_pas_par_la_fonction_qui_nomme_leur_chemin() {
    // `aria_coeur::fichiers::reecrire` note le chemin dans le Journal : un fichier choisi par l'utilisateur s'écrit par
    // `sauvegardes::sauvegarder` puis `donnees::ecrire_entier`. Corrigé dans le socle après la 2.20.0
    // (ZedjeK/Aria-Modele#491) : à cette montée, ce test part et `reecrire` revient.
    for (fichier, source) in SOURCES {
        let code: String = source
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        assert!(
            !code.contains("fichiers::reecrire("),
            "{fichier} écrit par `fichiers::reecrire`, qui met le chemin de l'utilisateur au Journal"
        );
    }
}
