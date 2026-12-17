//! Les règles des outils GitHub, sans réseau ni programme : elles se testent seules.

use serde_json::Value;

/// « auteur/nom » d'une adresse `origin` de github.com.
pub fn depot_github(adresse: &str) -> Option<String> {
    let adresse = adresse.trim();
    let reste = ["https://github.com/", "git@github.com:", "ssh://git@github.com/"]
        .iter()
        .find_map(|debut| adresse.strip_prefix(debut))?;
    let reste = reste.trim_end_matches('/').trim_end_matches(".git");
    crate::decouvrir::depot_valide(reste).then(|| reste.to_owned())
}

pub fn branche_valide(nom: &str) -> bool {
    !nom.is_empty()
        && nom.len() <= 80
        && !nom.starts_with(['-', '/'])
        && !nom.ends_with('/')
        && !nom.contains("//")
        && nom
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'/'))
}

/// Un fichier que l'agent peut mettre dans un commit : relatif, hors `.git`, et pas une clé ni un fichier d'environnement.
pub fn fichier_commitable(nom: &str) -> Result<(), String> {
    let refus = |raison: &str| Err(format!("« {nom} » : {raison}"));
    let parties: Vec<&str> = nom.split(['/', '\\']).collect();
    if nom.starts_with(['/', '\\', '-', ':'])
        || nom.contains(':')
        || parties.iter().any(|p| p.is_empty() || *p == "..")
    {
        return refus("il faut un chemin de fichier relatif, sans « .. »");
    }
    if parties.iter().any(|p| p.eq_ignore_ascii_case(".git")) || nom == "." || nom.contains('*') {
        return refus("nomme les fichiers un par un");
    }
    let dernier = parties.last().map(|p| p.to_ascii_lowercase()).unwrap_or_default();
    let exemple = dernier.ends_with(".example") || dernier.ends_with(".sample");
    let cle = dernier == ".env"
        || (dernier.starts_with(".env.") && !exemple)
        || [".pem", ".pfx", ".p12", ".key", ".ppk"]
            .iter()
            .any(|e| dernier.ends_with(e))
        || matches!(dernier.as_str(), "id_rsa" | "id_ed25519" | "credentials.json");
    if cle {
        return refus("ce genre de fichier garde des secrets, il ne se commite pas");
    }
    Ok(())
}

/// Un secret reconnaissable dans les lignes ajoutées d'un `git diff`. Rend son genre, jamais sa valeur.
pub fn secret(differences: &str) -> Option<&'static str> {
    differences
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .find_map(jeton)
}

/// Une clé ou un jeton reconnaissable à son début, dans une ligne de texte.
pub fn jeton(ligne: &str) -> Option<&'static str> {
    const DEBUTS: [(&str, usize, &str); 8] = [
        ("ghp_", 30, "jeton GitHub"),
        ("gho_", 30, "jeton GitHub"),
        ("ghs_", 30, "jeton GitHub"),
        ("github_pat_", 30, "jeton GitHub"),
        ("sk-", 32, "clé d'API"),
        ("AKIA", 16, "clé AWS"),
        ("xoxb-", 20, "jeton Slack"),
        ("hf_", 30, "jeton Hugging Face"),
    ];
    if ligne.contains("PRIVATE KEY-----") {
        return Some("clé privée");
    }
    for (debut, longueur, genre) in DEBUTS {
        for (place, _) in ligne.match_indices(debut) {
            let suite = ligne.get(place + debut.len()..).unwrap_or_default();
            let valeur = suite
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
                .count();
            if valeur >= longueur {
                return Some(genre);
            }
        }
    }
    None
}

/// Les vérifications d'un commit, des deux sortes que GitHub connaît : (nom, terminée, réussie).
pub fn verifications(courses: &Value, statuts: &Value) -> Vec<(String, bool, bool)> {
    let mot = |v: &Value, cle: &str| v.get(cle).and_then(Value::as_str).unwrap_or_default().to_owned();
    let de_courses = courses
        .get("check_runs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|c| {
            let conclusion = mot(c, "conclusion");
            (
                mot(c, "name"),
                mot(c, "status") == "completed",
                matches!(conclusion.as_str(), "success" | "neutral" | "skipped"),
            )
        });
    let de_statuts = statuts
        .get("statuses")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|s| {
            let etat = mot(s, "state");
            (mot(s, "context"), etat != "pending", etat == "success")
        });
    de_courses.chain(de_statuts).collect()
}

/// La fusion n'a lieu que si tout est vert sur le commit que le dépôt local vient de pousser.
pub fn fusionnable(
    fiche: &Value,
    verifications: &[(String, bool, bool)],
    commit_local: &str,
) -> Result<(), String> {
    if fiche.get("state").and_then(Value::as_str) != Some("open")
        || fiche.get("draft").and_then(Value::as_bool) == Some(true)
    {
        return Err("la demande de fusion n'est pas ouverte, ou c'est un brouillon".to_owned());
    }
    if fiche.pointer("/head/sha").and_then(Value::as_str) != Some(commit_local) {
        return Err(
            "la demande de fusion ne porte pas ton dernier commit : repousse avec github_pr".to_owned(),
        );
    }
    if verifications.is_empty() {
        return Err("aucune vérification sur ce dépôt : laisse l'utilisateur fusionner".to_owned());
    }
    if verifications.iter().any(|v| !v.1 || !v.2) {
        return Err("toutes les vérifications ne sont pas réussies : attends avec github_ci".to_owned());
    }
    if fiche.get("mergeable_state").and_then(Value::as_str) != Some("clean") {
        return Err(
            "GitHub ne la dit pas prête (conflit ou règle du dépôt) : explique à l'utilisateur".to_owned(),
        );
    }
    Ok(())
}

/// La méthode de fusion que le dépôt autorise.
pub fn methode(infos: &Value) -> &'static str {
    let permis = |cle: &str| infos.get(cle).and_then(Value::as_bool) != Some(false);
    if permis("allow_merge_commit") {
        "merge"
    } else if permis("allow_squash_merge") {
        "squash"
    } else {
        "rebase"
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn seul_un_depot_de_github_com_est_reconnu() {
        for adresse in [
            "https://github.com/a/b.git",
            "git@github.com:a/b",
            "ssh://git@github.com/a/b.git/",
        ] {
            assert_eq!(depot_github(adresse).as_deref(), Some("a/b"), "{adresse}");
        }
        for adresse in [
            "https://github.com.evil.net/a/b",
            "https://gitlab.com/a/b",
            "C:/depot",
            "https://github.com/a",
        ] {
            assert!(depot_github(adresse).is_none(), "{adresse}");
        }
    }

    #[test]
    fn les_noms_dangereux_sont_refuses() {
        assert!(branche_valide("fix/moyenne-2"));
        for nom in ["", "-f", "/x", "a b", "a..b", "x/", "main:main"] {
            assert!(!branche_valide(nom), "{nom}");
        }
        for bon in ["src/a.py", ".gitignore", ".env.example", "docs/clef.md"] {
            assert!(fichier_commitable(bon).is_ok(), "{bon}");
        }
        for mauvais in [
            ".",
            "*",
            "../x",
            "/etc",
            "-A",
            ".git/config",
            "a/.GIT/b",
            ".env",
            "cle.pem",
            "d/id_rsa",
        ] {
            assert!(fichier_commitable(mauvais).is_err(), "{mauvais}");
        }
    }

    #[test]
    fn un_secret_ajoute_est_reconnu_sans_etre_repris() {
        let jeton = format!("+TOKEN = \"ghp_{}\"", "a".repeat(36));
        assert_eq!(secret(&jeton), Some("jeton GitHub"));
        assert_eq!(secret("+-----BEGIN OPENSSH PRIVATE KEY-----"), Some("clé privée"));
        // Une ligne retirée, ou un mot court, ne sont pas un secret.
        assert!(secret(&jeton.replacen('+', "-", 1)).is_none());
        assert!(secret("+task-list = sk-1 hf_x").is_none());
    }

    #[test]
    fn la_fusion_exige_tout_vert_sur_le_bon_commit() {
        let fiche = json!({ "state": "open", "head": { "sha": "abc" }, "mergeable_state": "clean" });
        let vert = [("tests".to_owned(), true, true)];
        assert!(fusionnable(&fiche, &vert, "abc").is_ok());
        assert!(fusionnable(&fiche, &vert, "def").is_err());
        assert!(fusionnable(&fiche, &[], "abc").is_err());
        assert!(fusionnable(&fiche, &[("tests".to_owned(), false, false)], "abc").is_err());
        assert!(fusionnable(&fiche, &[("tests".to_owned(), true, false)], "abc").is_err());
        let bloquee = json!({ "state": "open", "head": { "sha": "abc" }, "mergeable_state": "dirty" });
        assert!(fusionnable(&bloquee, &vert, "abc").is_err());
        let courses =
            json!({ "check_runs": [{ "name": "a", "status": "completed", "conclusion": "failure" }] });
        let statuts = json!({ "statuses": [{ "context": "b", "state": "pending" }] });
        assert_eq!(
            verifications(&courses, &statuts),
            [("a".to_owned(), true, false), ("b".to_owned(), false, false)]
        );
        assert_eq!(methode(&json!({ "allow_merge_commit": false })), "squash");
    }
}
