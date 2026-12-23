//! La dictée (docs\FICHE.md, « Souvenirs et voix ») : parler au lieu de taper, sur le processeur.
//!
//! Trois pièces, qui ne se parlent que par des tubes (aucun port réseau, jamais) :
//!
//! - l'**interface** capte le micro quand l'utilisateur appuie sur le bouton (WebView2, avec l'autorisation de
//!   Windows), et envoie le son à Rust ;
//! - un **processus à part**, le même exe lancé avec `--voix` ([`travailleur`]), charge les DLL de sherpa-onnx et le
//!   modèle de reconnaissance (Parakeet TDT 0.6B v3, int8) et rend le texte. L'arrêter libère sa mémoire (de 0,7 à 1,3 Go) ;
//! - l'appli ([`client`]) le démarre à la demande, le garde tant qu'on dicte, et l'arrête après un temps d'inactivité.
//!
//! Le modèle et les DLL ne sont jamais dans l'exe : ils se téléchargent sur accord ([`installation`]), à des adresses
//! figées, taille et SHA-256 vérifiés, dans le dossier commun des applis Aria (décision 0009). Les DLL se revérifient
//! à chaque chargement : l'empreinte du téléchargement ne protège pas après coup.

mod c_api;
pub mod client;
pub mod commandes;
pub mod decoupage;
mod ffi;
pub mod installation;
pub mod modele;
pub mod premium;
pub mod travailleur;

use aria_coeur::mises_a_jour::Version;

/// Un fichier téléchargé : son nom, sa taille et son empreinte SHA-256, connus d'avance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Epingle {
    pub nom: &'static str,
    pub taille: u64,
    pub sha256: &'static str,
}

/// Le dossier du modèle sous `modeles\voix\` du dossier commun.
pub const MODELE_NOM: &str = "parakeet-tdt-0.6b-v3-int8";

/// Le dépôt Hugging Face du modèle (export de sherpa-onnx, poids de NVIDIA, CC BY 4.0), à une révision figée : les
/// quatre fichiers de cette révision ont les empreintes ci-dessous, relevées sur le paquet de la release GitHub.
pub const MODELE_DEPOT: &str = "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8";
pub const MODELE_REVISION: &str = "47ae16ffe8296c615b38407145d645adf5f9e8c0";

/// Les fichiers du modèle. Le premier est de loin le plus gros.
pub const MODELE: [Epingle; 4] = [
    Epingle {
        nom: "encoder.int8.onnx",
        taille: 653_312_901,
        sha256: "269c3819b33395c9a85b68afa6378d76cb52ccb2f38cb9e657285c23e0a1ebe8",
    },
    Epingle {
        nom: "decoder.int8.onnx",
        taille: 11_845_274,
        sha256: "0222a86147299d4dee90edf95b6d13827edb42ad8b7c9cf0b2582f030937c0b5",
    },
    Epingle {
        nom: "joiner.int8.onnx",
        taille: 6_355_277,
        sha256: "cbd02f3696e9944970111fb439d9c3fd365a80374565f13f2b9c7007d253fc98",
    },
    Epingle {
        nom: "tokens.txt",
        taille: 93_939,
        sha256: "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d",
    },
];

/// Où se télécharge un fichier du modèle (Hugging Face, révision figée).
pub fn adresse_modele(nom: &str) -> String {
    format!("https://huggingface.co/{MODELE_DEPOT}/resolve/{MODELE_REVISION}/{nom}")
}

/// Le nom du moteur dans `moteurs\` du dossier commun et dans le registre d'usage.
pub const MOTEUR_ID: &str = "sherpa-onnx";

/// La seule version acceptée : la configuration C du reconnaisseur a la disposition exacte de cette version.
pub const MOTEUR_VERSION: Version = (2, 0, 4);

/// L'archive de bibliothèques de la release GitHub (`k2-fsa/sherpa-onnx`, Apache-2.0), qui ne contient que `lib\`.
pub const MOTEUR_ARCHIVE: Epingle = Epingle {
    nom: "sherpa-onnx-v2.0.4-win-x64-shared-MT-Release-no-tts-lib.tar.bz2",
    taille: 8_477_986,
    sha256: "cb82aa455d4058ab68b64ba0db79f35aabc407c93b679608116555ea1b6a18ae",
};

/// Où se télécharge l'archive du moteur.
pub fn adresse_moteur() -> String {
    format!(
        "https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/{}",
        MOTEUR_ARCHIVE.nom
    )
}

/// Les trois DLL qu'on en tire, et seulement elles. Le dossier du moteur les contient côte à côte : `sherpa-onnx-c-api`
/// est celle que l'on charge, `onnxruntime` (MIT) fait le calcul.
pub const MOTEUR_DLL: [Epingle; 3] = [
    Epingle {
        nom: "sherpa-onnx-c-api.dll",
        taille: 5_258_240,
        sha256: "7040c4df0b2ef8aceed05e63e5ed97fc23377122b84a6b86798695f879dac57e",
    },
    Epingle {
        nom: "onnxruntime.dll",
        taille: 17_799_168,
        sha256: "7f66f939a881baf4f46a2216496798edf4a1429878b646d12674aa62f27d8a25",
    },
    Epingle {
        nom: "onnxruntime_providers_shared.dll",
        taille: 104_960,
        sha256: "551d0e1fe4c227d8542314ba718d52f4379e0c7bfe729a37c59833a884e27b4d",
    },
];

/// Le taux d'échantillonnage que le modèle attend : 16 kHz, un seul canal.
pub const TAUX: u32 = 16_000;

/// Ce que le travailleur accepte en une fois : 30 s. Le modèle se dégrade au-delà de 15 à 20 s : on découpe aux
/// silences ([`decoupage`]) bien avant.
pub const ECHANTILLONS_MAX: usize = 30 * TAUX as usize;

/// Les fils de calcul du modèle : mesuré dans le bac, 4 est le plus rapide à modèle chaud (1 s pour 8 s de parole) ;
/// au-delà, c'est plus lent.
pub const FILS_PAR_DEFAUT: u32 = 4;

/// L'argument qui lance l'exe en travailleur de dictée.
pub const ARGUMENT_TRAVAILLEUR: &str = "--voix";

/// Des `f32` petit-boutistes lus dans des octets (ce que l'interface envoie et ce que le travailleur reçoit). Un nombre
/// qui n'en est pas un, ou hors de -1 à 1, est ramené à un son valide : il ne servirait à rien au calcul. Les octets
/// en trop (moins de quatre) sont ignorés.
pub fn echantillons_depuis(octets: &[u8]) -> Vec<f32> {
    let (mots, _) = octets.as_chunks::<4>();
    mots.iter()
        .map(|c| f32::from_le_bytes(*c))
        .map(|x| if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 })
        .collect()
}
