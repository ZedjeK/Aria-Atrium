//! Charger sherpa-onnx à l'exécution et s'en servir : le seul fichier de la dictée qui touche à du code C.
//!
//! La DLL `sherpa-onnx-c-api` se charge par son chemin absolu, avec la recherche limitée au dossier de la DLL puis à
//! System32 : jamais le dossier de l'exe, ni le répertoire courant, ni le `PATH`. Windows livre lui-même un
//! `onnxruntime.dll` dans System32 : celui du dossier du moteur passe avant. Ce module ne sert que dans le
//! processus travailleur (`--voix`), jamais dans la fenêtre.

use std::ffi::{CStr, CString, c_void};
use std::os::raw::c_char;
use std::path::Path;

use aria_coeur::mises_a_jour::ecrire_version;
use serde_json::Value;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::UI::Shell::IsUserAnAdmin;
use windows::core::{HSTRING, PCSTR};

use super::c_api::OfflineRecognizerConfig;
use super::{MOTEUR_VERSION, TAUX};

type FnVersion = unsafe extern "C" fn() -> *const c_char;
type FnCreerReconnaisseur = unsafe extern "C" fn(*const OfflineRecognizerConfig) -> *const c_void;
type FnDetruire = unsafe extern "C" fn(*const c_void);
type FnCreerFlux = unsafe extern "C" fn(*const c_void) -> *const c_void;
type FnAccepter = unsafe extern "C" fn(*const c_void, i32, *const f32, i32);
type FnDecoder = unsafe extern "C" fn(*const c_void, *const c_void);
type FnResultat = unsafe extern "C" fn(*const c_void) -> *const c_char;
type FnDetruireTexte = unsafe extern "C" fn(*const c_char);

/// Les fonctions de l'API C dont la dictée se sert, trouvées dans la DLL.
#[derive(Clone, Copy)]
pub struct Sherpa {
    creer_reconnaisseur: FnCreerReconnaisseur,
    detruire_reconnaisseur: FnDetruire,
    creer_flux: FnCreerFlux,
    detruire_flux: FnDetruire,
    accepter: FnAccepter,
    decoder: FnDecoder,
    resultat: FnResultat,
    detruire_resultat: FnDetruireTexte,
}

/// L'adresse d'une fonction de la DLL, rendue du type voulu.
#[allow(unsafe_code)]
fn symbole<T: Copy>(module: HMODULE, nom: &'static CStr) -> Result<T, String> {
    if size_of::<T>() != size_of::<usize>() {
        return Err("type de fonction inattendu".to_owned());
    }
    // SAFETY : `module` vient de `LoadLibraryExW` et `nom` est une chaîne C terminée par zéro, vivante pendant l'appel.
    let adresse = unsafe { GetProcAddress(module, PCSTR(nom.as_ptr().cast())) }.ok_or_else(|| {
        format!(
            "la DLL de sherpa-onnx n'a pas la fonction {}",
            nom.to_string_lossy()
        )
    })?;
    // SAFETY : `T` est un pointeur de fonction `extern "C"` de la taille d'une adresse (contrôlée au-dessus), dont
    // la signature est celle de `c-api.h` 2.0.4 : la version de la DLL est contrôlée avant tout appel.
    Ok(unsafe { std::mem::transmute_copy::<_, T>(&adresse) })
}

/// Ce processus tourne-t-il avec les droits d'administrateur ? La même question que pose le socle à l'installation
/// (`IsUserAnAdmin`) : un travailleur élevé ne charge rien depuis le dossier commun, que n'importe quel programme de
/// l'utilisateur peut modifier (décision 0009).
#[allow(unsafe_code)]
pub fn processus_eleve() -> bool {
    // SAFETY : fonction sans paramètre, qui ne fait que lire le jeton du processus.
    unsafe { IsUserAnAdmin() }.as_bool()
}
impl Sherpa {
    /// Charge `sherpa-onnx-c-api.dll` du dossier du moteur et vérifie que c'est la version attendue. Les DLL du dossier
    /// doivent déjà avoir été vérifiées (`installation::verifier_moteur`) : on ne charge pas ce qu'on n'a pas vérifié.
    ///
    /// # Errors
    /// La DLL ne se charge pas, une fonction manque, ou la version n'est pas la 2.0.4.
    #[allow(unsafe_code)]
    pub fn charger(dossier: &Path) -> Result<Self, String> {
        let dll = dossier.join("sherpa-onnx-c-api.dll");
        if !dll.is_absolute() {
            return Err("le dossier du moteur doit être un chemin absolu".to_owned());
        }
        // SAFETY : chemin absolu, recherche limitée au dossier de la DLL et à System32 ; la DLL a été vérifiée.
        let module = unsafe {
            LoadLibraryExW(
                &HSTRING::from(dll.as_os_str()),
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .map_err(|e| format!("la DLL de sherpa-onnx ne se charge pas : {e}"))?;
        let version: FnVersion = symbole(module, c"SherpaOnnxGetVersionStr")?;
        // SAFETY : la fonction ne prend rien et rend une chaîne C statique de la DLL.
        let lue = unsafe { version() };
        if lue.is_null() {
            return Err("la DLL de sherpa-onnx ne dit pas sa version".to_owned());
        }
        // SAFETY : non nul (contrôlé), chaîne C terminée par zéro, statique.
        let lue = unsafe { CStr::from_ptr(lue) }.to_string_lossy().into_owned();
        let attendue = ecrire_version(MOTEUR_VERSION);
        if lue != attendue {
            return Err(format!("sherpa-onnx {lue} : seule la {attendue} est acceptée"));
        }
        Ok(Self {
            creer_reconnaisseur: symbole(module, c"SherpaOnnxCreateOfflineRecognizer")?,
            detruire_reconnaisseur: symbole(module, c"SherpaOnnxDestroyOfflineRecognizer")?,
            creer_flux: symbole(module, c"SherpaOnnxCreateOfflineStream")?,
            detruire_flux: symbole(module, c"SherpaOnnxDestroyOfflineStream")?,
            accepter: symbole(module, c"SherpaOnnxAcceptWaveformOffline")?,
            decoder: symbole(module, c"SherpaOnnxDecodeOfflineStream")?,
            resultat: symbole(module, c"SherpaOnnxGetOfflineStreamResultAsJson")?,
            detruire_resultat: symbole(module, c"SherpaOnnxDestroyOfflineStreamResultJson")?,
        })
    }

    /// Crée le reconnaisseur du modèle Parakeet (transducteur NeMo, int8) du dossier `modele`, sur le processeur.
    ///
    /// # Errors
    /// Un chemin n'est pas de l'UTF-8 sans zéro, ou le modèle ne se charge pas.
    #[allow(unsafe_code)]
    pub fn creer_reconnaisseur(&self, modele: &Path, fils: u32) -> Result<Reconnaisseur, String> {
        let chemin = |nom: &str| -> Result<CString, String> {
            let texte = modele
                .join(nom)
                .to_str()
                .map(str::to_owned)
                .ok_or_else(|| "chemin du modèle illisible".to_owned())?;
            CString::new(texte).map_err(|_| "chemin du modèle refusé".to_owned())
        };
        let encodeur = chemin("encoder.int8.onnx")?;
        let decodeur = chemin("decoder.int8.onnx")?;
        let jointure = chemin("joiner.int8.onnx")?;
        let mots = chemin("tokens.txt")?;

        // SAFETY : la configuration n'est faite que de pointeurs, d'entiers et de flottants : tout à zéro est valide
        // (pointeur nul, que l'API C lit comme une chaîne vide).
        let mut config: OfflineRecognizerConfig = unsafe { std::mem::zeroed() };
        config.feat_config.sample_rate = i32::try_from(TAUX).map_err(|_| "taux refusé".to_owned())?;
        config.feat_config.feature_dim = 80;
        config.model_config.transducer.encoder = encodeur.as_ptr();
        config.model_config.transducer.decoder = decodeur.as_ptr();
        config.model_config.transducer.joiner = jointure.as_ptr();
        config.model_config.tokens = mots.as_ptr();
        config.model_config.num_threads = i32::try_from(fils.clamp(1, 16)).unwrap_or(4);
        config.model_config.provider = c"cpu".as_ptr();
        config.model_config.model_type = c"nemo_transducer".as_ptr();
        config.model_config.modeling_unit = c"cjkchar".as_ptr();
        config.lm_config.scale = 0.5;
        config.decoding_method = c"greedy_search".as_ptr();
        config.max_active_paths = 4;
        config.hotwords_score = 1.5;

        // SAFETY : `config` et les chaînes C qu'elle désigne vivent jusqu'à la fin de l'appel, qui ne garde rien d'elles.
        let reconnaisseur = unsafe { (self.creer_reconnaisseur)(&raw const config) };
        if reconnaisseur.is_null() {
            return Err("le modèle de dictée ne se charge pas".to_owned());
        }
        Ok(Reconnaisseur {
            sherpa: *self,
            reconnaisseur,
        })
    }
}

/// Un reconnaisseur chargé : il garde le modèle en mémoire (environ 0,7 Go) jusqu'à sa destruction.
pub struct Reconnaisseur {
    sherpa: Sherpa,
    reconnaisseur: *const c_void,
}

impl Reconnaisseur {
    /// Le texte dit dans `pcm` (16 kHz, un canal, de -1 à 1), ponctué et en majuscules par le modèle. Un son vide rend
    /// un texte vide.
    ///
    /// # Errors
    /// Le son est trop long pour l'API, ou le moteur ne rend aucun résultat lisible.
    #[allow(unsafe_code)]
    pub fn transcrire(&self, pcm: &[f32]) -> Result<String, String> {
        if pcm.is_empty() {
            return Ok(String::new());
        }
        let n = i32::try_from(pcm.len()).map_err(|_| "son trop long".to_owned())?;
        let taux = i32::try_from(TAUX).map_err(|_| "taux refusé".to_owned())?;
        // SAFETY : `reconnaisseur` vient de `creer_reconnaisseur` et n'est pas détruit.
        let flux = unsafe { (self.sherpa.creer_flux)(self.reconnaisseur) };
        if flux.is_null() {
            return Err("le moteur ne crée pas de flux".to_owned());
        }
        // SAFETY : `flux` est valide ; `pcm` porte `n` flottants, vivants pendant l'appel, que l'API copie.
        unsafe { (self.sherpa.accepter)(flux, taux, pcm.as_ptr(), n) };
        // SAFETY : le reconnaisseur et le flux sont valides et vont ensemble.
        unsafe { (self.sherpa.decoder)(self.reconnaisseur, flux) };
        // SAFETY : `flux` est décodé ; la chaîne rendue appartient à l'API jusqu'à `detruire_resultat`.
        let json = unsafe { (self.sherpa.resultat)(flux) };
        let texte = if json.is_null() {
            Err("le moteur ne rend aucun résultat".to_owned())
        } else {
            // SAFETY : non nul, chaîne C terminée par zéro, copiée tout de suite.
            let brut = unsafe { CStr::from_ptr(json) }.to_string_lossy().into_owned();
            // SAFETY : `json` vient de `resultat` et n'a pas été rendue.
            unsafe { (self.sherpa.detruire_resultat)(json) };
            serde_json::from_str::<Value>(&brut)
                .ok()
                .and_then(|v| v.get("text").and_then(Value::as_str).map(|t| t.trim().to_owned()))
                .ok_or_else(|| "le résultat du moteur ne se lit pas".to_owned())
        };
        // SAFETY : `flux` vient de `creer_flux` et n'est plus utilisé.
        unsafe { (self.sherpa.detruire_flux)(flux) };
        texte
    }
}

impl Drop for Reconnaisseur {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY : `reconnaisseur` vient de `creer_reconnaisseur` ; rendu une seule fois, ici.
        unsafe { (self.sherpa.detruire_reconnaisseur)(self.reconnaisseur) };
    }
}
