//! La lecture du texte d'un PDF joint : en local, sans réseau, jamais de rendu ni de reconnaissance de caractères.
//!
//! L'appli lit le texte que le PDF contient. Un PDF scanné (des images, sans texte), protégé par un mot de passe,
//! malformé ou trop long est refusé avec un message qui dit pourquoi. La bibliothèque lit un fichier venu d'ailleurs :
//! elle tourne sur son propre fil, avec un délai, et une panique sur un fichier malformé est rattrapée sans rien
//! noter comme un plantage de l'appli.

use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::sync::Once;
use std::sync::mpsc;
use std::time::Duration;

use pdf_oxide::PdfDocument;

/// Le temps laissé à la lecture d'un PDF : au-delà, il est abandonné.
const DELAI: Duration = Duration::from_secs(30);

/// Le nom du fil de lecture : le crochet de panique le reconnaît.
const FIL: &str = "lecture-pdf";

/// Le fichier commence-t-il comme un PDF ? Le repère `%PDF-` est au tout début : un fichier texte qui parle des PDF
/// (une page de documentation, un README) n'est pas pris pour l'un d'eux.
pub fn est_un_pdf(octets: &[u8]) -> bool {
    octets.starts_with(b"%PDF-")
}

/// Une panique de la bibliothèque sur un fichier malformé ne doit pas passer pour un plantage de l'appli : le crochet
/// du socle la noterait au Journal et la montrerait dans une boîte de Windows. Celui-ci s'intercale une fois, et ne
/// se tait que sur le fil de lecture.
fn taire_les_paniques_de_la_lecture() {
    static UNE_FOIS: Once = Once::new();
    UNE_FOIS.call_once(|| {
        let precedent = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if std::thread::current().name() != Some(FIL) {
                precedent(info);
            }
        }));
    });
}

/// Le texte d'un PDF, page après page, sans dépasser `maximum` octets.
///
/// # Errors
/// Un message en français quand le fichier n'est pas un PDF lisible, quand il demande un mot de passe, quand il n'a
/// pas de texte, quand son texte dépasse `maximum`, ou quand sa lecture dure plus de 30 secondes.
pub fn texte(octets: Vec<u8>, maximum: usize) -> Result<String, String> {
    if !est_un_pdf(&octets) {
        return Err("ce fichier n'est pas un PDF".to_owned());
    }
    taire_les_paniques_de_la_lecture();
    let (envoi, reception) = mpsc::channel();
    let lancement = std::thread::Builder::new().name(FIL.to_owned()).spawn(move || {
        let resultat = catch_unwind(AssertUnwindSafe(|| lire(octets, maximum)))
            .unwrap_or_else(|_| Err("ce PDF est malformé : sa lecture a échoué".to_owned()));
        // Personne n'attend plus la réponse si le délai est passé : l'envoi échoue, sans conséquence.
        let _ = envoi.send(resultat);
    });
    if lancement.is_err() {
        return Err("la lecture du PDF n'a pas pu démarrer".to_owned());
    }
    reception
        .recv_timeout(DELAI)
        .unwrap_or_else(|_| Err("la lecture de ce PDF prend trop de temps : il est abandonné".to_owned()))
}

fn lire(octets: Vec<u8>, maximum: usize) -> Result<String, String> {
    let doc = PdfDocument::from_bytes(octets).map_err(|_| "ce PDF est illisible ou abîmé".to_owned())?;
    if doc.is_encrypted() && !doc.authenticate(b"").unwrap_or(false) {
        return Err("ce PDF est protégé par un mot de passe : l'appli ne peut pas le lire".to_owned());
    }
    let pages = doc
        .page_count()
        .map_err(|_| "ce PDF est illisible ou abîmé".to_owned())?;
    let mut texte = String::new();
    for page in 0..pages {
        // Une page qui ne se lit pas ne fait pas perdre les autres.
        let Ok(brut) = doc.extract_text(page) else {
            continue;
        };
        let brut = brut.trim();
        if brut.is_empty() {
            continue;
        }
        if !texte.is_empty() {
            texte.push_str("\n\n");
        }
        texte.push_str(&format!("[page {}]\n{brut}", page + 1));
        if texte.len() > maximum {
            return Err(format!(
                "le texte de ce PDF est trop long ({} Ko lus au moins, {} Ko au plus) : joins-en un extrait",
                texte.len() / 1024,
                maximum / 1024
            ));
        }
    }
    if texte.trim().is_empty() {
        return Err(
            "ce PDF n'a pas de texte à lire (un scan ou un fichier abîmé, sans doute) : l'appli ne lit pas les images d'un PDF"
                .to_owned(),
        );
    }
    Ok(texte)
}

/// De quoi fabriquer des PDF dans les tests de ce module et de ceux des pièces jointes.
#[cfg(test)]
pub(crate) mod essai {
    /// Un PDF d'une page par texte, écrit à la main : police Helvetica, codage WinAnsi (é = \351), table des
    /// références recalculée.
    pub fn pdf_de(pages: &[&str]) -> Vec<u8> {
        let mut objets: Vec<String> = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            String::new(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_owned(),
        ];
        let mut rangs = Vec::new();
        for texte in pages {
            let flux = if texte.is_empty() {
                String::new()
            } else {
                format!("BT /F1 12 Tf 72 700 Td ({texte}) Tj ET")
            };
            let contenu = objets.len() + 2;
            objets.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {contenu} 0 R >>"
            ));
            objets.push(format!("<< /Length {} >>\nstream\n{flux}\nendstream", flux.len()));
            rangs.push(objets.len() - 1);
        }
        let enfants: Vec<String> = rangs.iter().map(|r| format!("{} 0 R", r)).collect();
        objets[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            enfants.join(" "),
            pages.len()
        );
        let mut sortie = b"%PDF-1.4\n".to_vec();
        let mut positions = Vec::new();
        for (i, objet) in objets.iter().enumerate() {
            positions.push(sortie.len());
            sortie.extend(format!("{} 0 obj\n{objet}\nendobj\n", i + 1).as_bytes());
        }
        let xref = sortie.len();
        sortie.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objets.len() + 1).as_bytes());
        for p in positions {
            sortie.extend(format!("{p:010} 00000 n \n").as_bytes());
        }
        sortie.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objets.len() + 1
            )
            .as_bytes(),
        );
        sortie
    }
}

#[cfg(test)]
mod tests {
    use super::essai::pdf_de;
    use super::*;

    #[test]
    fn le_texte_d_un_pdf_avec_ses_accents_est_lu_page_par_page() {
        let pdf = pdf_de(&["R\\351union du 12 d\\351cembre", "Deuxi\\350me page"]);
        let texte = texte(pdf, 10_000).unwrap();
        assert!(texte.contains("[page 1]\nRéunion du 12 décembre"), "{texte}");
        assert!(texte.contains("[page 2]\nDeuxième page"), "{texte}");
    }

    #[test]
    fn un_pdf_sans_texte_est_refuse_en_disant_pourquoi() {
        let erreur = texte(pdf_de(&[""]), 10_000).unwrap_err();
        assert!(erreur.contains("pas de texte"), "{erreur}");
    }

    #[test]
    fn un_pdf_protege_par_un_mot_de_passe_est_refuse() {
        let erreur = texte(include_bytes!("pdf/chiffre.pdf").to_vec(), 10_000).unwrap_err();
        assert!(erreur.contains("mot de passe"), "{erreur}");
    }

    #[test]
    fn un_fichier_qui_n_est_pas_un_pdf_est_refuse() {
        assert!(est_un_pdf(b"%PDF-1.7\n..."));
        assert!(!est_un_pdf(b"un README qui cite %PDF-1.4 plus loin"));
        let erreur = texte(b"du texte simple".to_vec(), 10_000).unwrap_err();
        assert!(erreur.contains("pas un PDF"), "{erreur}");
    }

    #[test]
    fn un_pdf_coupe_en_deux_est_refuse_ou_vide_sans_paniquer() {
        let pdf = pdf_de(&["Bonjour"]);
        let coupe = pdf.get(..pdf.len() / 2).unwrap_or_default().to_vec();
        assert!(texte(coupe, 10_000).is_err());
    }

    #[test]
    fn un_texte_trop_long_est_refuse_sans_etre_coupe_en_silence() {
        let long = "mot ".repeat(400);
        let erreur = texte(pdf_de(&[&long]), 1024).unwrap_err();
        assert!(erreur.contains("trop long"), "{erreur}");
    }

    #[test]
    fn des_octets_au_hasard_derriere_un_en_tete_pdf_ne_font_pas_paniquer_l_appli() {
        let mut bruit = b"%PDF-1.7\n".to_vec();
        bruit.extend((0..2000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
        assert!(texte(bruit, 10_000).is_err());
    }
}
