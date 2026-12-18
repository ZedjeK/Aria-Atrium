//! Découper une dictée aux silences, avant de la donner au modèle.
//!
//! Le modèle se dégrade sur un long enregistrement d'un seul tenant (sa fiche le dit : erreurs et mémoire qui
//! montent) : il lui faut des morceaux de 15 à 20 s, coupés aux silences et jamais à intervalle fixe. Ici, une
//! énergie par image de 30 ms suffit : pas de modèle de plus à télécharger. Le calcul est pur, donc testable sans moteur.

use std::ops::Range;

use super::TAUX;

/// 30 ms à 16 kHz.
const IMAGE: usize = (TAUX as usize) * 30 / 1000;
/// Un peu de silence gardé avant et après la parole, pour ne pas manger un début de mot.
const MARGE_IMAGES: usize = 3;
/// Un morceau ne dépasse pas 18 s.
const MORCEAU_MAX: usize = 18 * TAUX as usize;
/// On ne coupe pas avant 4 s : un morceau trop court prive le modèle de contexte.
const MORCEAU_MIN: usize = 4 * TAUX as usize;
/// Faute de silence, on coupe à l'image la plus calme des 6 dernières secondes avant la limite.
const FENETRE_COUPE: usize = 6 * TAUX as usize;
/// Un silence net dure au moins 240 ms (8 images).
const SILENCE_NET: usize = 8;
/// Sous cette énergie (environ -48 dB), rien n'est de la parole, même dans une pièce très silencieuse.
const SEUIL_MIN: f32 = 0.004;
/// Le seuil de parole est quatre fois le bruit de fond de l'enregistrement.
const FACTEUR_BRUIT: f32 = 4.0;
/// ... sans dépasser cette part de l'énergie la plus forte.
const PLAFOND_CRETE: f32 = 0.3;
/// Un son plus faible que ça est remonté avant le modèle (sa fiche : un son très faible le trompe).
const CRETE_FAIBLE: f32 = 0.2;
const CRETE_VISEE: f32 = 0.5;
const GAIN_MAX: f32 = 20.0;

/// L'énergie (valeur efficace) de chaque image ; la dernière peut être plus courte.
fn energies(pcm: &[f32]) -> Vec<f32> {
    pcm.chunks(IMAGE)
        .map(|image| (image.iter().map(|x| x * x).sum::<f32>() / image.len() as f32).sqrt())
        .collect()
}

/// Le seuil au-dessus duquel une image est de la parole : quatre fois le bruit de fond (le dixième centile des
/// énergies), jamais moins que [`SEUIL_MIN`] et jamais plus que 30 % de la crête. Ce plafond compte : dans un
/// enregistrement presque sans silence, le « bruit de fond » est de la parole, et sans plafond le seuil la dépasserait
/// et toute la dictée serait jetée. Mieux vaut garder un peu de bruit que perdre une phrase.
fn seuil(energies: &[f32]) -> f32 {
    let mut triees = energies.to_vec();
    triees.sort_by(f32::total_cmp);
    let plancher = triees.get(triees.len() / 10).copied().unwrap_or(0.0);
    let crete = triees.last().copied().unwrap_or(0.0);
    (plancher * FACTEUR_BRUIT)
        .min(crete * PLAFOND_CRETE)
        .max(SEUIL_MIN)
}

/// Où couper un morceau qui commence à l'image `debut` et qui ne doit pas dépasser [`MORCEAU_MAX`] : au milieu du
/// dernier silence net (240 ms au moins) entre 4 et 18 s ; à défaut, du plus long silence ; à défaut, de l'image la
/// plus calme des 6 dernières secondes.
fn coupe(energies: &[f32], parole: &[bool], debut: usize) -> usize {
    let limite = (debut + MORCEAU_MAX / IMAGE).min(energies.len());
    let depart = (debut + MORCEAU_MIN / IMAGE).min(limite);
    // Les silences de la fenêtre, en (première image, nombre d'images).
    let mut silences: Vec<(usize, usize)> = Vec::new();
    let mut ouvert: Option<usize> = None;
    for i in depart..limite {
        match (parole.get(i).copied().unwrap_or(true), ouvert) {
            (false, None) => ouvert = Some(i),
            (true, Some(d)) => {
                silences.push((d, i - d));
                ouvert = None;
            }
            _ => {}
        }
    }
    if let Some(d) = ouvert {
        silences.push((d, limite - d));
    }
    let choisi = silences
        .iter()
        .rev()
        .find(|(_, longueur)| *longueur >= SILENCE_NET)
        .or_else(|| silences.iter().max_by_key(|(_, longueur)| *longueur));
    let image = match choisi {
        Some((d, longueur)) => d + longueur / 2,
        None => {
            let de = limite.saturating_sub(FENETRE_COUPE / IMAGE).max(debut + 1);
            (de..limite)
                .min_by(|a, b| energies[*a].total_cmp(&energies[*b]))
                .unwrap_or(limite)
        }
    };
    image.clamp(debut + 1, limite.max(debut + 1))
}

/// Les morceaux de parole de `pcm` (16 kHz, un canal), en indices d'échantillons : rien avant la première parole ni
/// après la dernière, aucun morceau au-delà de 18 s, aucun morceau sans parole. Rien du tout pour un son sans parole.
pub fn decouper(pcm: &[f32]) -> Vec<Range<usize>> {
    let energies = energies(pcm);
    if energies.is_empty() {
        return Vec::new();
    }
    let seuil = seuil(&energies);
    let parole: Vec<bool> = energies.iter().map(|&e| e > seuil).collect();
    let Some(premiere) = parole.iter().position(|&p| p) else {
        return Vec::new();
    };
    let derniere = parole.iter().rposition(|&p| p).unwrap_or(premiere);
    let debut = premiere.saturating_sub(MARGE_IMAGES);
    let fin = (derniere + 1 + MARGE_IMAGES).min(energies.len());

    let a_de_la_parole = |de: usize, a: usize| parole[de..a].iter().any(|&p| p);
    let mut morceaux = Vec::new();
    let mut courant = debut;
    while (fin - courant) * IMAGE > MORCEAU_MAX {
        let coupe = coupe(&energies, &parole, courant);
        if a_de_la_parole(courant, coupe) {
            morceaux.push(courant * IMAGE..(coupe * IMAGE).min(pcm.len()));
        }
        courant = coupe;
    }
    if a_de_la_parole(courant, fin) {
        morceaux.push(courant * IMAGE..(fin * IMAGE).min(pcm.len()));
    }
    morceaux
}

/// Remonte un morceau très faible : un son sous la crête visée est amplifié, sans dépasser le gain maximal.
pub fn normaliser(morceau: &mut [f32]) {
    let crete = morceau.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
    if crete > 1e-6 && crete < CRETE_FAIBLE {
        let gain = (CRETE_VISEE / crete).min(GAIN_MAX);
        for x in morceau.iter_mut() {
            *x *= gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = TAUX as usize;

    /// De la « parole » : un son de 200 Hz d'amplitude `a`, pendant `secondes`.
    fn son(secondes: f32, a: f32) -> Vec<f32> {
        (0..(secondes * S as f32) as usize)
            .map(|i| a * (2.0 * std::f32::consts::PI * 200.0 * i as f32 / S as f32).sin())
            .collect()
    }

    fn silence(secondes: f32) -> Vec<f32> {
        vec![0.0; (secondes * S as f32) as usize]
    }

    fn colle(morceaux: &[Vec<f32>]) -> Vec<f32> {
        morceaux.concat()
    }

    #[test]
    fn un_silence_complet_ne_donne_rien() {
        assert!(decouper(&silence(5.0)).is_empty());
        assert!(decouper(&[]).is_empty());
    }

    #[test]
    fn un_bruit_tres_faible_n_est_pas_de_la_parole() {
        assert!(decouper(&son(3.0, 0.001)).is_empty());
    }

    #[test]
    fn une_phrase_courte_donne_un_seul_morceau_sans_les_silences_autour() {
        let pcm = colle(&[silence(2.0), son(4.0, 0.3), silence(2.0)]);
        let morceaux = decouper(&pcm);
        assert_eq!(morceaux.len(), 1);
        let m = &morceaux[0];
        // La parole va de 2 s à 6 s ; on garde une marge de 90 ms de part et d'autre, pas plus.
        assert!(
            m.start >= 2 * S - 3 * IMAGE - IMAGE && m.start <= 2 * S,
            "début {}",
            m.start
        );
        assert!(m.end >= 6 * S && m.end <= 6 * S + 4 * IMAGE, "fin {}", m.end);
    }

    #[test]
    fn une_longue_dictee_se_coupe_aux_silences() {
        // 3 phrases de 10 s séparées de 1 s de silence : 32 s au total.
        let pcm = colle(&[
            son(10.0, 0.3),
            silence(1.0),
            son(10.0, 0.3),
            silence(1.0),
            son(10.0, 0.3),
        ]);
        let morceaux = decouper(&pcm);
        assert!(morceaux.len() >= 2, "{morceaux:?}");
        for m in &morceaux {
            assert!(m.end - m.start <= MORCEAU_MAX + IMAGE, "trop long : {m:?}");
        }
        // Les coupes tombent dans un silence (1 s autour de 10 s ou de 21 s), pas au milieu d'une phrase.
        for m in &morceaux[..morceaux.len() - 1] {
            let fin = m.end as f32 / S as f32;
            assert!(
                (10.0..=11.0).contains(&fin) || (21.0..=22.0).contains(&fin),
                "coupe à {fin} s"
            );
        }
    }

    #[test]
    fn sans_aucun_silence_on_coupe_quand_meme_et_on_ne_perd_rien() {
        let pcm = son(40.0, 0.3);
        let morceaux = decouper(&pcm);
        assert!(morceaux.len() >= 3);
        for m in &morceaux {
            assert!(m.end - m.start <= MORCEAU_MAX + IMAGE, "trop long : {m:?}");
        }
        // Les morceaux se suivent sans trou ni chevauchement.
        for deux in morceaux.windows(2) {
            assert_eq!(deux[0].end, deux[1].start);
        }
    }

    #[test]
    fn un_morceau_ne_depasse_jamais_les_limites_de_l_enregistrement() {
        let pcm = colle(&[son(1.0, 0.3), silence(0.01)]);
        for m in decouper(&pcm) {
            assert!(m.end <= pcm.len() && m.start < m.end);
        }
    }

    #[test]
    fn une_parole_sans_aucun_silence_n_est_pas_jetee() {
        // Le cas qui aurait tout jeté : un enregistrement qui commence et finit en pleine parole.
        let pcm = son(3.0, 0.3);
        let morceaux = decouper(&pcm);
        assert_eq!(morceaux.len(), 1);
        assert_eq!(morceaux[0].start, 0);
        assert_eq!(morceaux[0].end, pcm.len());
    }

    #[test]
    fn un_peu_de_silence_ne_fait_pas_monter_le_seuil_au_dessus_de_la_parole() {
        // 1 s de silence sur 33 s : moins de 10 % des images, donc le dixième centile est de la parole.
        let pcm = colle(&[son(10.0, 0.3), silence(1.0), son(22.0, 0.3)]);
        assert!(!decouper(&pcm).is_empty());
    }

    #[test]
    fn un_son_faible_est_remonte_et_un_son_fort_reste_tel_quel() {
        let mut faible = son(1.0, 0.05);
        normaliser(&mut faible);
        let crete = faible.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!((crete - CRETE_VISEE).abs() < 0.01, "crête {crete}");

        let mut fort = son(1.0, 0.6);
        let avant = fort.clone();
        normaliser(&mut fort);
        assert_eq!(fort, avant);
    }

    #[test]
    fn le_gain_est_plafonne_et_le_silence_n_est_pas_amplifie() {
        let mut presque_rien = son(1.0, 0.0005);
        normaliser(&mut presque_rien);
        let crete = presque_rien.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
        assert!(crete <= 0.0005 * GAIN_MAX + 1e-6);
        let mut vide = silence(1.0);
        normaliser(&mut vide);
        assert!(vide.iter().all(|x| *x == 0.0));
    }
}
