//! Les pièces jointes d'une demande : des images, pour un modèle qui voit, des fichiers texte et des PDF dont le texte
//! est lu en local. Chacune est copiée dans `conversations\<id>\pieces\` : la conversation reste lisible même si
//! l'original disparaît. Un PDF est gardé sous la forme de son texte.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use aria_coeur::Dossier;
use aria_coeur::donnees::ecrire_entier;
use serde::{Deserialize, Serialize};

use crate::agent::powershell::base64;
use crate::messages::Message;
use crate::pdf;

const NOMBRE_MAX: usize = 5;
const IMAGE_MAX: u64 = 10 * 1024 * 1024;
const TEXTE_MAX: u64 = 100 * 1024;
/// Un PDF peut peser lourd pour peu de texte (des images, des polices) ; son texte, lui, a la limite d'un fichier texte.
const PDF_MAX: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Texte,
    Image,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    pub nom: String,
    pub genre: Genre,
    /// Le nom de la copie, dans le dossier des pièces de la conversation.
    pub fichier: String,
    pub taille: u64,
    /// Ce qui part au modèle (texte, ou adresse `data:`), lu au moment d'envoyer et jamais enregistré.
    #[serde(skip)]
    pub donnees: Option<String>,
}

fn dossier_des_pieces(dossier: &Dossier, conversation: u64) -> PathBuf {
    dossier
        .racine()
        .join("conversations")
        .join(conversation.to_string())
        .join("pieces")
}

/// Une image reçue en base64 d'un outil : décodée, et gardée seulement si c'en est une, de taille raisonnable.
pub fn image_recue(texte: &str) -> Option<Vec<u8>> {
    if texte.len() as u64 > IMAGE_MAX / 3 * 4 + 4 {
        return None;
    }
    let octets = debase64(texte)?;
    type_image(&octets).map(|_| octets)
}

/// Une image qu'un outil a écrite sur le disque : lue dans la limite de taille, et gardée seulement si c'en est une.
pub fn image_du_disque(chemin: &Path) -> Option<Vec<u8>> {
    let octets = lire_borne(chemin, IMAGE_MAX).ok()?;
    (octets.len() as u64 <= IMAGE_MAX && type_image(&octets).is_some()).then_some(octets)
}

fn debase64(texte: &str) -> Option<Vec<u8>> {
    let mut octets = Vec::with_capacity(texte.len() / 4 * 3);
    let (mut tampon, mut bits) = (0u32, 0u32);
    for c in texte.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let valeur = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        tampon = (tampon << 6) | u32::from(valeur);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            octets.push(u8::try_from(tampon >> bits).ok()?);
            tampon &= (1 << bits) - 1;
        }
    }
    Some(octets)
}

/// Range une image rendue par un outil avec les pièces de la conversation, prête à partir au modèle.
pub fn garder_image(
    dossier: &Dossier,
    conversation: u64,
    nom: &str,
    octets: &[u8],
    date: u64,
) -> Result<Piece, String> {
    let genre = type_image(octets).ok_or_else(|| "ce n'est pas une image".to_owned())?;
    let base = dossier_des_pieces(dossier, conversation);
    fs::create_dir_all(&base).map_err(|e| format!("{} : {e}", base.display()))?;
    // Des chiffres et un tiret seulement, comme les autres pièces : `charger` refuse tout autre nom. La taille évite
    // d'écraser une autre image du même instant.
    let fichier = format!("{date}-{}", octets.len());
    ecrire_entier(&base.join(&fichier), octets).map_err(|e| e.to_string())?;
    Ok(Piece {
        nom: nom.to_owned(),
        genre: Genre::Image,
        fichier,
        taille: octets.len() as u64,
        donnees: Some(format!("data:{genre};base64,{}", base64(octets))),
    })
}

/// Le type d'une image d'après ses premiers octets : l'extension ne suffit pas.
fn type_image(octets: &[u8]) -> Option<&'static str> {
    match octets {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

fn lire_borne(chemin: &Path, maximum: u64) -> Result<Vec<u8>, String> {
    let mut octets = Vec::new();
    fs::File::open(chemin)
        .and_then(|f| f.take(maximum + 1).read_to_end(&mut octets))
        .map_err(|e| format!("{} : {e}", chemin.display()))?;
    Ok(octets)
}

/// Lit et vérifie une pièce, sans rien écrire.
fn examiner(source: &Path) -> Result<(String, Genre, Vec<u8>), String> {
    let nom: String = source
        .file_name()
        .ok_or_else(|| "il faut un fichier".to_owned())?
        .to_string_lossy()
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect();
    let octets = lire_borne(source, PDF_MAX)?;
    if type_image(&octets).is_some() {
        if octets.len() as u64 > IMAGE_MAX {
            return Err(format!("{nom} : image trop grosse (10 Mo au plus)"));
        }
        return Ok((nom, Genre::Image, octets));
    }
    if pdf::est_un_pdf(&octets) {
        if octets.len() as u64 > PDF_MAX {
            return Err(format!("{nom} : PDF trop gros (20 Mo au plus)"));
        }
        // Le texte lu devient la pièce : il part au modèle comme un fichier texte, avec la même limite.
        let texte = pdf::texte(octets, TEXTE_MAX as usize).map_err(|e| format!("{nom} : {e}"))?;
        return Ok((nom, Genre::Texte, texte.into_bytes()));
    }
    if octets.len() as u64 > TEXTE_MAX {
        return Err(format!(
            "{nom} : trop gros (100 Ko au plus pour un fichier texte)"
        ));
    }
    if octets.contains(&0) || std::str::from_utf8(&octets).is_err() {
        return Err(format!("{nom} : ni une image, ni un PDF, ni un fichier texte"));
    }
    Ok((nom, Genre::Texte, octets))
}

/// Copie les fichiers choisis dans la conversation. Rien n'est copié si l'un d'eux est refusé.
pub fn ajouter(
    dossier: &Dossier,
    conversation: u64,
    sources: &[PathBuf],
    voit: bool,
    date: u64,
) -> Result<Vec<Piece>, String> {
    if sources.len() > NOMBRE_MAX {
        return Err(format!("{NOMBRE_MAX} pièces jointes au plus"));
    }
    let lues = sources
        .iter()
        .map(|s| examiner(s))
        .collect::<Result<Vec<_>, _>>()?;
    if !voit && lues.iter().any(|(_, genre, _)| *genre == Genre::Image) {
        return Err("ce modèle ne voit pas les images : charge un modèle avec vision".to_owned());
    }
    let cible = dossier_des_pieces(dossier, conversation);
    lues.into_iter()
        .enumerate()
        .map(|(rang, (nom, genre, octets))| {
            // Le nom de la copie ne vient pas du fichier : rien de ce nom ne peut sortir du dossier.
            let fichier = format!("{date}-{rang}");
            ecrire_entier(&cible.join(&fichier), &octets).map_err(|e| e.to_string())?;
            Ok(Piece {
                nom,
                genre,
                fichier,
                taille: octets.len() as u64,
                donnees: None,
            })
        })
        .collect()
}

/// Le nom d'une copie ne porte que des chiffres et des tirets : tout autre nom pourrait sortir du dossier.
fn nom_sain(fichier: &str) -> bool {
    !fichier.is_empty() && fichier.bytes().all(|c| c.is_ascii_digit() || c == b'-')
}

/// L'adresse `data:` d'une image gardée dans la conversation, pour la montrer à l'écran.
///
/// # Errors
/// Le nom n'est pas celui d'une copie, le fichier manque, est trop gros ou n'est pas une image.
pub fn adresse_image(dossier: &Dossier, conversation: u64, fichier: &str) -> Result<String, String> {
    let introuvable = || "image introuvable".to_owned();
    if !nom_sain(fichier) {
        return Err(introuvable());
    }
    let octets = lire_borne(
        &dossier_des_pieces(dossier, conversation).join(fichier),
        IMAGE_MAX,
    )
    .map_err(|_| introuvable())?;
    match type_image(&octets) {
        Some(genre) if octets.len() as u64 <= IMAGE_MAX => {
            Ok(format!("data:{genre};base64,{}", base64(&octets)))
        }
        _ => Err(introuvable()),
    }
}

/// Garde l'image rendue par un outil. Un modèle qui ne voit pas ne la reçoit pas : elle reste pour la personne.
///
/// # Errors
///
/// Les octets ne sont pas une image, ou le fichier ne s'écrit pas.
pub fn garder_image_d_outil(
    dossier: &Dossier,
    conversation: u64,
    nom: &str,
    octets: &[u8],
    voit: bool,
    date: u64,
) -> Result<Piece, String> {
    let mut piece = garder_image(dossier, conversation, nom, octets, date)?;
    if !voit {
        piece.donnees = None;
    }
    Ok(piece)
}

/// Remplit ce qui part au modèle. `voit` : le modèle chargé comprend les images.
pub fn charger(dossier: &Dossier, conversation: u64, fil: &mut [Message], voit: bool) {
    let base = dossier_des_pieces(dossier, conversation);
    for piece in fil.iter_mut().flat_map(|m| m.pieces.iter_mut()) {
        let lus = nom_sain(&piece.fichier)
            .then(|| lire_borne(&base.join(&piece.fichier), IMAGE_MAX).ok())
            .flatten();
        piece.donnees = Some(match (piece.genre, lus) {
            (_, None) => "(pièce jointe introuvable)".to_owned(),
            (Genre::Texte, Some(octets)) => String::from_utf8_lossy(&octets).into_owned(),
            (Genre::Image, Some(octets)) if voit => match type_image(&octets) {
                Some(genre) => format!("data:{genre};base64,{}", base64(&octets)),
                None => "(image illisible)".to_owned(),
            },
            (Genre::Image, Some(_)) => "(image jointe, que ce modèle ne voit pas)".to_owned(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::Role;

    fn fil(pieces: Vec<Piece>) -> Vec<Message> {
        vec![Message {
            role: Role::User,
            contenu: "regarde".into(),
            reflexion: None,
            date: 1,
            appels: Vec::new(),
            pieces,
            coupee: false,
        }]
    }

    #[test]
    fn l_image_d_un_outil_est_gardee_meme_sans_vision_mais_ne_part_pas() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let png = image_recue("iVBORwEC").unwrap();
        let piece = garder_image_d_outil(&dossier, 3, "capture", &png, false, 7).unwrap();
        assert!(piece.donnees.is_none());
        assert!(dossier_des_pieces(&dossier, 3).join(&piece.fichier).is_file());
        let piece = garder_image_d_outil(&dossier, 3, "capture", &png, true, 8).unwrap();
        assert!(piece.donnees.is_some_and(|d| d.starts_with("data:image/png")));
    }

    #[test]
    fn seule_une_vraie_image_rendue_par_un_outil_est_gardee() {
        // « ‰PNG » puis deux octets, et la même chose en texte ordinaire.
        let png = image_recue("iVBORwEC").unwrap();
        assert_eq!(png, [0x89, b'P', b'N', b'G', 1, 2]);
        assert!(image_recue("Ym9uam91cg==").is_none());
        assert!(image_recue("pas du base64 !").is_none());
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let piece = garder_image(&dossier, 3, "mcp__blender__capture", &png, 7).unwrap();
        assert_eq!(piece.donnees.as_deref(), Some("data:image/png;base64,iVBORwEC"));
        let mut messages = fil(vec![Piece {
            donnees: None,
            ..piece
        }]);
        charger(&dossier, 3, &mut messages, true);
        assert!(
            messages[0].pieces[0]
                .donnees
                .as_deref()
                .is_some_and(|d| d.starts_with("data:image/png"))
        );
    }

    #[test]
    fn seule_une_image_de_la_conversation_se_montre() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let png = [0x89, b'P', b'N', b'G', 1, 2];
        let piece = garder_image(&dossier, 3, "capture", &png, 7).unwrap();
        assert_eq!(
            adresse_image(&dossier, 3, &piece.fichier).unwrap(),
            "data:image/png;base64,iVBORwEC"
        );
        // Une autre conversation, un nom qui sort du dossier, un fichier qui n'est pas une image.
        assert!(adresse_image(&dossier, 4, &piece.fichier).is_err());
        assert!(adresse_image(&dossier, 3, "../3/pieces/7-6").is_err());
        assert!(adresse_image(&dossier, 3, "").is_err());
        fs::write(dossier_des_pieces(&dossier, 3).join("8-1"), "texte").unwrap();
        assert!(adresse_image(&dossier, 3, "8-1").is_err());
    }

    #[test]
    fn les_pieces_sont_copiees_puis_relues() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let texte = temp.path().join("notes é.md");
        fs::write(&texte, "bonjour").unwrap();
        let image = temp.path().join("capture.bin");
        fs::write(&image, [0x89, b'P', b'N', b'G', 1, 2]).unwrap();
        let pieces = ajouter(&dossier, 3, &[texte.clone(), image], true, 7).unwrap();
        assert_eq!((pieces[0].genre, pieces[1].genre), (Genre::Texte, Genre::Image));
        fs::remove_file(texte).unwrap();
        let mut f = fil(pieces);
        charger(&dossier, 3, &mut f, true);
        assert_eq!(f[0].pieces[0].donnees.as_deref(), Some("bonjour"));
        assert!(
            f[0].pieces[1]
                .donnees
                .as_deref()
                .unwrap()
                .starts_with("data:image/png;base64,iVBORw")
        );
        charger(&dossier, 3, &mut f, false);
        assert!(f[0].pieces[1].donnees.as_deref().unwrap().contains("ne voit pas"));
    }

    #[test]
    fn un_binaire_une_image_sans_vision_ou_un_nom_force_sont_refuses() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path());
        let binaire = temp.path().join("a.txt");
        fs::write(&binaire, [1, 0, 2]).unwrap();
        assert!(ajouter(&dossier, 1, &[binaire], true, 1).is_err());
        let image = temp.path().join("i.png");
        fs::write(&image, [0xFF, 0xD8, 0xFF, 0]).unwrap();
        assert!(
            ajouter(&dossier, 1, &[image], false, 1)
                .unwrap_err()
                .contains("ne voit pas")
        );
        // Un fil modifié à la main ne fait pas lire un autre fichier.
        let force = Piece {
            nom: "x".into(),
            genre: Genre::Texte,
            fichier: r"..\..\secret".into(),
            taille: 1,
            donnees: None,
        };
        let mut f = fil(vec![force]);
        charger(&dossier, 1, &mut f, true);
        assert_eq!(
            f[0].pieces[0].donnees.as_deref(),
            Some("(pièce jointe introuvable)")
        );
    }

    #[test]
    fn un_pdf_joint_est_garde_sous_la_forme_de_son_texte() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let source = temp.path().join("rapport.pdf");
        fs::write(&source, crate::pdf::essai::pdf_de(&["Budget : 800 euros"])).unwrap();
        let pieces = ajouter(&dossier, 4, &[source], false, 9).unwrap();
        let piece = pieces.first().unwrap();
        assert_eq!((piece.nom.as_str(), piece.genre), ("rapport.pdf", Genre::Texte));
        let gardee = fs::read_to_string(dossier_des_pieces(&dossier, 4).join(&piece.fichier)).unwrap();
        assert!(gardee.contains("Budget : 800 euros"), "{gardee}");
        let mut fil = fil(pieces);
        charger(&dossier, 4, &mut fil, false);
        let donnees = fil
            .first()
            .and_then(|m| m.pieces.first())
            .and_then(|p| p.donnees.clone());
        assert!(donnees.is_some_and(|d| d.contains("Budget : 800 euros")));
    }

    #[test]
    fn un_pdf_sans_texte_est_refuse_avec_son_nom_et_rien_n_est_copie() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let scan = temp.path().join("scan.pdf");
        fs::write(&scan, crate::pdf::essai::pdf_de(&[""])).unwrap();
        let erreur = ajouter(&dossier, 4, &[scan], false, 9).unwrap_err();
        assert!(
            erreur.starts_with("scan.pdf : ") && erreur.contains("pas de texte"),
            "{erreur}"
        );
        assert!(!dossier_des_pieces(&dossier, 4).exists());
    }

    #[test]
    fn un_fichier_texte_qui_parle_des_pdf_reste_un_fichier_texte() {
        let temp = tempfile::tempdir().unwrap();
        let dossier = Dossier::a(temp.path().join("donnees"));
        let source = temp.path().join("notes.md");
        fs::write(&source, "Un PDF commence par %PDF-1.7, dit la norme.").unwrap();
        let pieces = ajouter(&dossier, 4, &[source], false, 9).unwrap();
        assert_eq!(pieces.first().map(|p| p.genre), Some(Genre::Texte));
    }
}
