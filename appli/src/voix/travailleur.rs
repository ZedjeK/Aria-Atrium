//! Le processus de dictée : l'exe lancé avec `--voix`, sans fenêtre. Il charge les DLL de sherpa-onnx et le modèle,
//! puis répond à l'appli par des tubes (son entrée et sa sortie standard), sans jamais ouvrir un port réseau.
//!
//! Protocole, simple et borné :
//!
//! 1. l'appli écrit une ligne JSON, `{"fils": 4}` : le nombre de fils de calcul. Aucun chemin : le travailleur
//!    retrouve lui-même le dossier commun et n'accepte que ce qu'il y vérifie ;
//! 2. il répond `{"etat":"pret","version":"2.0.4","ms":N}`, ou `{"erreur":"…"}` puis s'arrête ;
//! 3. ensuite, pour chaque morceau de son : un entier de 4 octets (petit-boutiste, le nombre d'échantillons), puis
//!    les échantillons en `f32` petit-boutiste (16 kHz, un canal). Il répond une ligne `{"texte":"…","ms":N}` ou
//!    `{"erreur":"…"}`. Zéro échantillon : il s'arrête.
//!
//! Quand l'appli ferme le tube (ou meurt), la lecture échoue et le travailleur s'arrête : il ne survit pas à l'appli.

use std::io::{self, BufRead, Read, Write};
use std::time::Instant;

use aria_coeur::commun::Commun;
use aria_coeur::mises_a_jour::ecrire_version;
use serde::Deserialize;
use serde_json::{Value, json};

use super::ECHANTILLONS_MAX;
use super::MOTEUR_VERSION;
use super::installation;

/// Ce que l'appli demande au démarrage.
#[derive(Debug, Deserialize)]
pub struct Demande {
    pub fils: u32,
}

/// Une réponse : une ligne JSON.
fn repondre(sortie: &mut impl Write, valeur: &Value) -> io::Result<()> {
    writeln!(sortie, "{valeur}")?;
    sortie.flush()
}

/// La boucle du travailleur, une fois le reconnaisseur prêt : lit des morceaux de son, rend leur texte. S'arrête
/// sur un morceau vide ou quand le tube se ferme.
///
/// # Errors
/// Le tube se casse, ou un morceau annonce plus d'échantillons que [`ECHANTILLONS_MAX`] (le flux serait alors
/// perdu : on s'arrête plutôt que de deviner).
pub fn servir(
    entree: &mut impl Read,
    sortie: &mut impl Write,
    mut transcrire: impl FnMut(&[f32]) -> Result<String, String>,
) -> io::Result<()> {
    loop {
        let mut taille = [0u8; 4];
        match entree.read_exact(&mut taille) {
            Ok(()) => {}
            // L'appli a fermé le tube : fin normale.
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e),
        }
        let n = u32::from_le_bytes(taille) as usize;
        if n == 0 {
            return Ok(());
        }
        if n > ECHANTILLONS_MAX {
            repondre(sortie, &json!({"erreur": "morceau de son trop long"}))?;
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "morceau de son trop long",
            ));
        }
        let mut octets = vec![0u8; n * 4];
        entree.read_exact(&mut octets)?;
        // Un échantillon qui n'est pas un nombre fini ne sert à rien et pourrait troubler le calcul.
        let echantillons = super::echantillons_depuis(&octets);
        let debut = Instant::now();
        let reponse = match transcrire(&echantillons) {
            Ok(texte) => json!({"texte": texte, "ms": debut.elapsed().as_millis() as u64}),
            Err(e) => json!({"erreur": e}),
        };
        repondre(sortie, &reponse)?;
    }
}

/// Prépare le vrai reconnaisseur : DLL et modèle du dossier commun, vérifiés avant tout chargement.
#[cfg(windows)]
fn reconnaisseur_reel(fils: u32) -> Result<super::ffi::Reconnaisseur, String> {
    if super::ffi::processus_eleve() {
        return Err(
            "la dictée ne se lance pas avec des droits d'administrateur : relance Atrium normalement"
                .to_owned(),
        );
    }
    let commun = Commun::du_profil()?;
    let dossier_dll = installation::dossier_moteur(&commun)
        .ok_or_else(|| "le moteur de dictée n'est pas installé".to_owned())?;
    let dossier_modele = installation::dossier_modele(&commun);
    installation::verifier_moteur(&dossier_dll)?;
    installation::verifier_modele(&dossier_modele)?;
    let sherpa = super::ffi::Sherpa::charger(&dossier_dll)?;
    sherpa.creer_reconnaisseur(&dossier_modele, fils)
}

/// Le point d'entrée de `Aria-Atrium.exe --voix`. Rend le code de sortie du processus.
#[cfg(windows)]
pub fn lancer() -> i32 {
    let entree = io::stdin();
    let mut sortie = io::stdout();
    let mut ligne = String::new();
    if entree.lock().read_line(&mut ligne).is_err() {
        return 2;
    }
    let Ok(demande) = serde_json::from_str::<Demande>(ligne.trim()) else {
        let _ = repondre(&mut sortie, &json!({"erreur": "demande illisible"}));
        return 2;
    };
    let debut = Instant::now();
    let reconnaisseur = match reconnaisseur_reel(demande.fils) {
        Ok(r) => r,
        Err(e) => {
            let _ = repondre(&mut sortie, &json!({"erreur": e}));
            return 1;
        }
    };
    let pret = json!({
        "etat": "pret",
        "version": ecrire_version(MOTEUR_VERSION),
        "ms": debut.elapsed().as_millis() as u64,
    });
    if repondre(&mut sortie, &pret).is_err() {
        return 1;
    }
    let mut lecteur = entree.lock();
    match servir(&mut lecteur, &mut sortie, |pcm| reconnaisseur.transcrire(pcm)) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trame(echantillons: &[f32]) -> Vec<u8> {
        let mut v = (echantillons.len() as u32).to_le_bytes().to_vec();
        for e in echantillons {
            v.extend_from_slice(&e.to_le_bytes());
        }
        v
    }

    fn lignes(sortie: &[u8]) -> Vec<Value> {
        String::from_utf8_lossy(sortie)
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn un_morceau_est_transcrit_puis_un_morceau_vide_arrete() {
        let mut entree = trame(&[0.1, 0.2, 0.3]);
        entree.extend(trame(&[]));
        let mut sortie = Vec::new();
        let mut vus = Vec::new();
        servir(&mut entree.as_slice(), &mut sortie, |pcm| {
            vus.push(pcm.to_vec());
            Ok("Bonjour.".to_owned())
        })
        .unwrap();
        assert_eq!(vus, vec![vec![0.1, 0.2, 0.3]]);
        let r = lignes(&sortie);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0]["texte"], "Bonjour.");
        assert!(r[0]["ms"].is_u64());
    }

    #[test]
    fn plusieurs_morceaux_se_suivent_dans_l_ordre() {
        let mut entree = trame(&[0.5]);
        entree.extend(trame(&[0.25, 0.25]));
        let mut sortie = Vec::new();
        let mut n = 0;
        servir(&mut entree.as_slice(), &mut sortie, |pcm| {
            n += 1;
            Ok(format!("{n}:{}", pcm.len()))
        })
        .unwrap();
        let textes: Vec<_> = lignes(&sortie)
            .iter()
            .map(|l| l["texte"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(textes, ["1:1", "2:2"]);
    }

    #[test]
    fn le_tube_ferme_est_une_fin_normale() {
        let mut sortie = Vec::new();
        assert!(servir(&mut [].as_slice(), &mut sortie, |_| Ok(String::new())).is_ok());
        assert!(sortie.is_empty());
    }

    #[test]
    fn une_erreur_du_moteur_se_rend_sans_arreter_le_travailleur() {
        let mut entree = trame(&[0.1]);
        entree.extend(trame(&[0.1]));
        let mut sortie = Vec::new();
        let mut premier = true;
        servir(&mut entree.as_slice(), &mut sortie, |_| {
            if std::mem::take(&mut premier) {
                Err("raté".to_owned())
            } else {
                Ok("ok".to_owned())
            }
        })
        .unwrap();
        let r = lignes(&sortie);
        assert_eq!(r[0]["erreur"], "raté");
        assert_eq!(r[1]["texte"], "ok");
    }

    #[test]
    fn un_morceau_trop_long_arrete_tout() {
        let entree = ((ECHANTILLONS_MAX as u32) + 1).to_le_bytes().to_vec();
        let mut sortie = Vec::new();
        let e = servir(&mut entree.as_slice(), &mut sortie, |_| Ok(String::new())).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidData);
        assert_eq!(lignes(&sortie)[0]["erreur"], "morceau de son trop long");
    }

    #[test]
    fn un_morceau_annonce_mais_coupe_est_une_erreur() {
        let mut entree = 4u32.to_le_bytes().to_vec();
        entree.extend_from_slice(&0.1_f32.to_le_bytes());
        let mut sortie = Vec::new();
        assert!(servir(&mut entree.as_slice(), &mut sortie, |_| Ok(String::new())).is_err());
    }

    #[test]
    fn les_valeurs_hors_norme_sont_ramenees_a_des_nombres_sains() {
        let mut entree = trame(&[f32::NAN, f32::INFINITY, 7.0, -7.0, 0.5]);
        entree.extend(trame(&[]));
        let mut sortie = Vec::new();
        let mut vus = Vec::new();
        servir(&mut entree.as_slice(), &mut sortie, |pcm| {
            vus = pcm.to_vec();
            Ok(String::new())
        })
        .unwrap();
        assert_eq!(vus, vec![0.0, 0.0, 1.0, -1.0, 0.5]);
    }

    #[test]
    fn la_demande_ne_porte_que_le_nombre_de_fils() {
        let d: Demande = serde_json::from_str(r#"{"fils": 4}"#).unwrap();
        assert_eq!(d.fils, 4);
        // Un chemin glissé dans la demande n'est lu nulle part : il est ignoré.
        let d: Demande = serde_json::from_str(r#"{"fils": 2, "moteur": "C:\\evil"}"#).unwrap();
        assert_eq!(d.fils, 2);
    }
}
