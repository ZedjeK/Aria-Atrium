//! L'en-tête d'un fichier GGUF : juste de quoi dire quel modèle c'est et quel moteur il lui faut. Le fichier vient
//! d'ailleurs : chaque longueur annoncée est bornée, rien n'est cru sur parole.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;

/// Au-delà, les types de poids sont ceux du fork de PrismML (PQ2_0, PTQ1_0) : llama.cpp en compte moins de cent.
const PREMIER_TYPE_DU_FORK: u32 = 100;
const ENTREES_MAX: u64 = 100_000;
const ELEMENTS_MAX: u64 = 10_000_000;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EnTete {
    /// `general.type` : « model », « mmproj »…
    pub genre: Option<String>,
    pub contexte: Option<u64>,
    /// Des poids que seul le fork de PrismML sait lire.
    pub propre_au_fork: bool,
}

pub fn lire(chemin: &Path) -> Result<EnTete, String> {
    let fichier = File::open(chemin).map_err(|e| e.to_string())?;
    analyser(&mut BufReader::new(fichier)).map_err(|e| format!("fichier GGUF illisible : {e}"))
}

fn refus(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

fn octets<const N: usize>(flux: &mut impl Read) -> io::Result<[u8; N]> {
    let mut tampon = [0u8; N];
    flux.read_exact(&mut tampon)?;
    Ok(tampon)
}

fn u32_(flux: &mut impl Read) -> io::Result<u32> {
    Ok(u32::from_le_bytes(octets(flux)?))
}

fn u64_(flux: &mut impl Read) -> io::Result<u64> {
    Ok(u64::from_le_bytes(octets(flux)?))
}

fn sauter(flux: &mut impl Seek, longueur: u64) -> io::Result<()> {
    let pas = i64::try_from(longueur).map_err(|_| refus("longueur impossible"))?;
    flux.seek_relative(pas)
}

fn chaine(flux: &mut impl Read, max: u64) -> io::Result<String> {
    let longueur = u64_(flux)?;
    if longueur > max {
        return Err(refus("texte trop long"));
    }
    let mut texte = Vec::new();
    flux.take(longueur).read_to_end(&mut texte)?;
    if texte.len() as u64 != longueur {
        return Err(refus("fichier coupé"));
    }
    Ok(String::from_utf8_lossy(&texte).into_owned())
}

/// La taille d'une valeur de longueur fixe, d'après son type.
fn taille_fixe(genre: u32) -> Option<u64> {
    match genre {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    }
}

/// Passe une valeur sans la lire.
fn passer(flux: &mut (impl Read + Seek), genre: u32) -> io::Result<()> {
    if let Some(taille) = taille_fixe(genre) {
        return sauter(flux, taille);
    }
    match genre {
        8 => {
            let longueur = u64_(flux)?;
            sauter(flux, longueur)
        }
        9 => {
            let element = u32_(flux)?;
            let nombre = u64_(flux)?;
            if nombre > ELEMENTS_MAX {
                return Err(refus("liste trop longue"));
            }
            match taille_fixe(element) {
                Some(taille) => sauter(flux, taille * nombre),
                None if element == 8 => {
                    for _ in 0..nombre {
                        passer(flux, 8)?;
                    }
                    Ok(())
                }
                None => Err(refus("liste d'un type inconnu")),
            }
        }
        _ => Err(refus("type de valeur inconnu")),
    }
}

fn analyser(flux: &mut (impl Read + Seek)) -> io::Result<EnTete> {
    if &octets::<4>(flux)? != b"GGUF" {
        return Err(refus("ce n'est pas un GGUF"));
    }
    if !matches!(u32_(flux)?, 2 | 3) {
        return Err(refus("version de GGUF inconnue"));
    }
    let tenseurs = u64_(flux)?;
    let cles = u64_(flux)?;
    if tenseurs > ENTREES_MAX || cles > ENTREES_MAX {
        return Err(refus("en-tête anormal"));
    }
    let mut entete = EnTete::default();
    for _ in 0..cles {
        let cle = chaine(flux, 65_535)?;
        let genre = u32_(flux)?;
        if cle == "general.type" && genre == 8 {
            entete.genre = Some(chaine(flux, 1_000)?);
        } else if cle.ends_with(".context_length") && genre == 4 {
            entete.contexte = Some(u64::from(u32_(flux)?));
        } else if cle.ends_with(".context_length") && genre == 10 {
            entete.contexte = Some(u64_(flux)?);
        } else {
            passer(flux, genre)?;
        }
    }
    for _ in 0..tenseurs {
        passer(flux, 8)?;
        let dimensions = u32_(flux)?;
        if dimensions > 8 {
            return Err(refus("tenseur anormal"));
        }
        sauter(flux, u64::from(dimensions) * 8)?;
        entete.propre_au_fork |= u32_(flux)? >= PREMIER_TYPE_DU_FORK;
        sauter(flux, 8)?;
    }
    Ok(entete)
}

/// De quoi fabriquer de petits GGUF dans les tests.
#[cfg(test)]
pub mod exemple {
    fn texte(sortie: &mut Vec<u8>, t: &str) {
        sortie.extend((t.len() as u64).to_le_bytes());
        sortie.extend(t.as_bytes());
    }

    /// Un GGUF avec un contexte, un type, un tableau de textes à sauter, et un tenseur du type donné.
    pub fn gguf(type_tenseur: u32) -> Vec<u8> {
        let mut s = b"GGUF".to_vec();
        s.extend(3u32.to_le_bytes());
        s.extend(1u64.to_le_bytes());
        s.extend(3u64.to_le_bytes());
        texte(&mut s, "general.type");
        s.extend(8u32.to_le_bytes());
        texte(&mut s, "model");
        texte(&mut s, "tokenizer.ggml.tokens");
        s.extend(9u32.to_le_bytes());
        s.extend(8u32.to_le_bytes());
        s.extend(2u64.to_le_bytes());
        texte(&mut s, "a");
        texte(&mut s, "bb");
        texte(&mut s, "qwen35.context_length");
        s.extend(4u32.to_le_bytes());
        s.extend(8192u32.to_le_bytes());
        texte(&mut s, "poids");
        s.extend(1u32.to_le_bytes());
        s.extend(4u64.to_le_bytes());
        s.extend(type_tenseur.to_le_bytes());
        s.extend(0u64.to_le_bytes());
        s
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn lire_octets(octets: Vec<u8>) -> io::Result<EnTete> {
        analyser(&mut Cursor::new(octets))
    }

    #[test]
    fn l_en_tete_donne_le_type_le_contexte_et_le_moteur() {
        let entete = lire_octets(exemple::gguf(1)).unwrap();
        assert_eq!(entete.genre.as_deref(), Some("model"));
        assert_eq!(entete.contexte, Some(8192));
        assert!(!entete.propre_au_fork);
        assert!(lire_octets(exemple::gguf(142)).unwrap().propre_au_fork);
    }

    #[test]
    fn un_fichier_coupe_ou_menteur_est_refuse_sans_paniquer() {
        let complet = exemple::gguf(1);
        for taille in [0, 3, 10, 30, complet.len() - 20] {
            assert!(lire_octets(complet[..taille].to_vec()).is_err(), "{taille}");
        }
        let mut menteur = b"GGUF".to_vec();
        menteur.extend(3u32.to_le_bytes());
        menteur.extend(0u64.to_le_bytes());
        menteur.extend(1u64.to_le_bytes());
        menteur.extend(u64::MAX.to_le_bytes());
        assert!(lire_octets(menteur).is_err());
    }
}
