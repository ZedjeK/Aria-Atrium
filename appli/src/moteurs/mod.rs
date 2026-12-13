//! Les moteurs locaux d'Atrium (docs\FICHE.md, « Mise à jour des moteurs ») : llama.cpp et le fork de PrismML, rangés
//! dans le dossier commun des applis Aria, une version par dossier. Rien n'est supprimé : une version écartée reste
//! sur le disque.

pub mod installation;
pub mod publication;

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::commun::Commun;
use aria_coeur::donnees::ecrire_entier;
use aria_coeur::journal;
use aria_coeur::mises_a_jour::{Version, ecrire_version, lire_version};
use aria_coeur::moteurs::{self as socle, Issue, Plage};
use aria_coeur::telechargement::telecharger;
use serde::{Deserialize, Serialize};

use self::publication::{MAJEURE_ACCEPTEE, Moteur, Publication, afficher};

const FORMAT: u32 = 1;
/// Le nom sous lequel Atrium se déclare dans le registre du dossier commun.
pub(crate) const APPLI: &str = "Aria-Atrium";

/// Les versions que cette version d'Atrium accepte de lancer.
pub const PLAGE: Plage = Plage {
    minimum: (0, 0, 0),
    maximum: (MAJEURE_ACCEPTEE + 1, 0, 0),
};

/// Les choix de l'utilisateur sur les moteurs, dans `moteurs.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choix {
    format: u32,
    /// « Mettre à jour les moteurs au lancement ».
    pub maj_au_lancement: bool,
    /// Les versions que l'utilisateur a quittées : ni lancées, ni réinstallées d'elles-mêmes.
    ecartees: BTreeMap<String, Vec<String>>,
}

impl Default for Choix {
    fn default() -> Self {
        Self {
            format: FORMAT,
            maj_au_lancement: true,
            ecartees: BTreeMap::new(),
        }
    }
}

impl Choix {
    pub fn ecartees(&self, moteur: Moteur) -> Vec<Version> {
        self.ecartees
            .get(moteur.id)
            .into_iter()
            .flatten()
            .filter_map(|v| lire_version(v))
            .collect()
    }

    pub fn ecarter(&mut self, moteur: Moteur, version: Version) {
        let liste = self.ecartees.entry(moteur.id.to_owned()).or_default();
        let texte = ecrire_version(version);
        if !liste.contains(&texte) {
            liste.push(texte);
        }
    }

    /// Remet en service les versions écartées d'un moteur.
    pub fn reprendre(&mut self, moteur: Moteur) {
        self.ecartees.remove(moteur.id);
    }
}

fn chemin(dossier: &Dossier) -> PathBuf {
    dossier.racine().join("moteurs.json")
}

pub fn lire_choix(dossier: &Dossier) -> Result<Choix, String> {
    let chemin = chemin(dossier);
    let texte = match fs::read_to_string(&chemin) {
        Ok(texte) => texte,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Choix::default()),
        Err(e) => return Err(format!("lecture impossible de {} : {e}", chemin.display())),
    };
    serde_json::from_str::<Choix>(&texte)
        .ok()
        .filter(|c| c.format == FORMAT)
        .ok_or_else(|| format!("{} est illisible, rien n'a été modifié", chemin.display()))
}

pub fn ecrire_choix(dossier: &Dossier, choix: &Choix) -> Result<(), String> {
    let texte = serde_json::to_vec_pretty(choix).map_err(|e| e.to_string())?;
    ecrire_entier(&chemin(dossier), &texte).map_err(|e| e.to_string())
}

/// La version à lancer : la plus récente installée, acceptée et non écartée.
pub fn en_service(installees: &[Version], ecartees: &[Version]) -> Option<Version> {
    installees
        .iter()
        .copied()
        .filter(|v| PLAGE.contient(*v) && !ecartees.contains(v))
        .max()
}

/// Les versions que le ménage peut retirer : plus anciennes que la précédente. La version en service, celle à laquelle
/// « Revenir » ramène et toute version plus récente (écartée, donc reprenable) restent.
pub fn anciennes(installees: &[Version], ecartees: &[Version]) -> Vec<Version> {
    let Some(actuelle) = en_service(installees, ecartees) else {
        return Vec::new();
    };
    let plus_vieilles: Vec<Version> = installees.iter().copied().filter(|v| *v < actuelle).collect();
    let garde = en_service(&plus_vieilles, ecartees).unwrap_or(actuelle);
    plus_vieilles.into_iter().filter(|v| *v < garde).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Situation {
    /// Aucune version utilisable sur ce PC.
    Absent,
    AJour,
    MiseAJour,
    /// La dernière version est écartée par l'utilisateur.
    Ecartee,
    /// Une majeure qu'Atrium n'a pas validée : ni téléchargée ni lancée.
    VersionMajeure,
    /// Installé, sans nouvelles des publications (hors ligne, ou pas encore vérifié).
    Inconnue,
}

/// Un moteur tel que l'interface le montre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatMoteur {
    pub id: &'static str,
    pub nom: &'static str,
    pub en_service: Option<String>,
    /// La version à laquelle « Revenir » ramène.
    pub precedente: Option<String>,
    pub publiee: Option<String>,
    /// Ce qu'il faudrait télécharger, en octets.
    pub taille: Option<u64>,
    pub situation: Situation,
    /// Les versions que le ménage retirerait.
    pub anciennes: Vec<String>,
}

pub fn etat(
    moteur: Moteur,
    installees: &[Version],
    ecartees: &[Version],
    publiee: Option<&Publication>,
) -> EtatMoteur {
    let service = en_service(installees, ecartees);
    let precedente = service.and_then(|actuelle| {
        let anciennes: Vec<Version> = installees.iter().copied().filter(|v| *v < actuelle).collect();
        en_service(&anciennes, ecartees)
    });
    let situation = match publiee {
        Some(p) if p.version.0 > MAJEURE_ACCEPTEE => Situation::VersionMajeure,
        Some(p) if ecartees.contains(&p.version) => Situation::Ecartee,
        _ if service.is_none() => Situation::Absent,
        Some(p) if service.is_some_and(|s| s < p.version) => Situation::MiseAJour,
        Some(_) => Situation::AJour,
        None => Situation::Inconnue,
    };
    EtatMoteur {
        id: moteur.id,
        nom: moteur.nom,
        en_service: service.map(|v| afficher(moteur, v)),
        precedente: precedente.map(|v| afficher(moteur, v)),
        publiee: publiee.map(|p| afficher(moteur, p.version)),
        taille: publiee
            .filter(|p| !p.fichiers.is_empty())
            .map(|p| p.fichiers.iter().map(|f| f.taille).sum()),
        situation,
        anciennes: anciennes(installees, ecartees)
            .into_iter()
            .map(|v| afficher(moteur, v))
            .collect(),
    }
}

/// Note au journal ce qui a empêché de connaître la dernière version d'un moteur ; l'écran le dit aussi.
pub fn noter_echecs(dossier: &Dossier, erreurs: &[String]) {
    if !erreurs.is_empty() {
        let bilan = format!("vérification des moteurs ratée : {}", erreurs.join(" · "));
        journal::consigner(dossier, "moteur", &bilan);
    }
}

/// Télécharge, vérifie, décompresse et essaie la version publiée, à côté des précédentes. `avancer` reçoit la part
/// faite et ce qui se passe ; une annulation garde le fichier partiel pour la reprise.
pub fn installer(
    commun: &Commun,
    telechargements: &Path,
    moteur: Moteur,
    publication: &Publication,
    avancer: impl Fn(f64, &str),
    annulee: impl Fn() -> bool,
) -> Result<String, String> {
    if publication.fichiers.is_empty() || !PLAGE.contient(publication.version) {
        return Err(
            "cette version majeure n'est pas validée par Atrium : elle n'est pas installée".to_owned(),
        );
    }
    let nom = afficher(moteur, publication.version);
    let total = publication.fichiers.iter().map(|f| f.taille).sum::<u64>().max(1);
    let issue = socle::mettre_a_jour(
        commun,
        APPLI,
        moteur.id,
        PLAGE,
        publication.version,
        |dossier| {
            let mut deja = 0;
            for (numero, attendu) in publication.fichiers.iter().enumerate() {
                let zip = telechargements.join(format!("{}-{nom}-{numero}.zip", moteur.id));
                // 95 % pour les fichiers, le reste pour l'essai.
                let part = |recu: u64| (deja + recu) as f64 / total as f64 * 0.95;
                telecharger(
                    attendu,
                    &zip,
                    |recu, _| avancer(part(recu), "téléchargement"),
                    &annulee,
                )?;
                avancer(part(attendu.taille), "décompression");
                installation::extraire(&zip, dossier)?;
                deja += attendu.taille;
                // Le zip a servi : s'il reste, le prochain téléchargement le remplace.
                let _ = fs::remove_file(&zip);
            }
            installation::remonter(dossier)
        },
        |dossier| {
            avancer(0.97, "essai du moteur");
            installation::essayer(dossier)
        },
    )?;
    match issue {
        Issue::Installee(_) | Issue::DejaLa(_) => {
            socle::declarer_moteur(commun, APPLI, moteur.id, publication.version)?;
            Ok(format!("{} {nom} installé", moteur.nom))
        }
        Issue::HorsPlage => Err(format!("{} {nom} : version non validée par Atrium", moteur.nom)),
        Issue::EssaiRate(raison) => Err(format!(
            "{} {nom} : essai raté ({raison}). La version d'avant reste en place.",
            moteur.nom
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::publication::LLAMA;
    use super::*;

    fn publiee(version: Version) -> Publication {
        Publication {
            version,
            fichiers: Vec::new(),
        }
    }

    fn situation(installees: &[Version], ecartees: &[Version], version: Option<Version>) -> Situation {
        let publication = version.map(publiee);
        etat(LLAMA, installees, ecartees, publication.as_ref()).situation
    }

    #[test]
    fn une_verification_ratee_est_notee_au_journal_et_pas_une_reussie() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        noter_echecs(&dossier, &[]);
        assert!(journal::lire(&dossier).is_empty());

        noter_echecs(
            &dossier,
            &[
                "GitHub injoignable".to_owned(),
                "fork PrismML non vérifié".to_owned(),
            ],
        );
        let lignes = journal::lire(&dossier);
        assert_eq!(lignes.len(), 1);
        assert_eq!(
            lignes[0].bilan,
            "vérification des moteurs ratée : GitHub injoignable · fork PrismML non vérifié"
        );
    }

    #[test]
    fn la_situation_suit_ce_qui_est_installe_et_publie() {
        let v = (1, 1, 1);
        assert_eq!(situation(&[], &[], Some(v)), Situation::Absent);
        assert_eq!(situation(&[v], &[], Some(v)), Situation::AJour);
        assert_eq!(situation(&[(1, 0, 0)], &[], Some(v)), Situation::MiseAJour);
        assert_eq!(situation(&[v], &[], None), Situation::Inconnue);
        assert_eq!(situation(&[(1, 0, 0), v], &[v], Some(v)), Situation::Ecartee);
    }

    #[test]
    fn une_majeure_non_validee_n_est_ni_proposee_ni_lancee() {
        assert_eq!(
            situation(&[(1, 1, 1)], &[], Some((2, 0, 0))),
            Situation::VersionMajeure
        );
        assert_eq!(en_service(&[(1, 1, 1), (2, 0, 0)], &[]), Some((1, 1, 1)));
    }

    #[test]
    fn le_menage_garde_la_version_en_service_la_precedente_et_les_plus_recentes() {
        let installees = [(1, 0, 0), (1, 0, 5), (1, 1, 0), (1, 1, 1)];
        assert_eq!(anciennes(&installees, &[]), vec![(1, 0, 0), (1, 0, 5)]);
        // Après un retour en arrière, la version écartée reste, et la précédente de la précédente aussi.
        assert_eq!(anciennes(&installees, &[(1, 1, 1)]), vec![(1, 0, 0)]);
        assert!(anciennes(&[(1, 1, 1)], &[]).is_empty());
        assert!(anciennes(&[], &[]).is_empty());
    }

    #[test]
    fn revenir_ramene_a_la_precedente_et_reprendre_remet_la_derniere() {
        let installees = [(1, 0, 0), (1, 1, 1)];
        let mut choix = Choix::default();
        assert_eq!(
            etat(LLAMA, &installees, &choix.ecartees(LLAMA), None)
                .precedente
                .as_deref(),
            Some("v1.0.0")
        );
        choix.ecarter(LLAMA, (1, 1, 1));
        assert_eq!(en_service(&installees, &choix.ecartees(LLAMA)), Some((1, 0, 0)));
        choix.reprendre(LLAMA);
        assert_eq!(en_service(&installees, &choix.ecartees(LLAMA)), Some((1, 1, 1)));
    }

    #[test]
    fn les_choix_se_relisent_et_un_fichier_illisible_n_est_pas_ecrase() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        assert!(lire_choix(&dossier).unwrap().maj_au_lancement);
        let choix = Choix {
            maj_au_lancement: false,
            ..Choix::default()
        };
        ecrire_choix(&dossier, &choix).unwrap();
        assert_eq!(lire_choix(&dossier).unwrap(), choix);
        fs::write(chemin(&dossier), "pas du json").unwrap();
        assert!(lire_choix(&dossier).is_err());
    }
}
