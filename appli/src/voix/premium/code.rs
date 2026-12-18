//! Le code que la voix premium fait tourner, embarqué dans l'exe : celui de Ming 3.0 (inclusionAI, licence MIT, au
//! commit `c88c023e` du dépôt `Ming-3.0-tts`, seuls les fichiers que le chargement importe) et le travailleur d'Atrium.
//!
//! Rien de ce code ne se télécharge : l'installation l'écrit depuis l'exe, et chaque lancement vérifie que les
//! fichiers posés sont identiques à ceux-ci. Le texte de la licence de Ming est repris avec ses fichiers.

/// Chaque fichier : son chemin relatif au dossier `code\`, avec des `/`, et son contenu.
pub const FICHIERS: &[(&str, &[u8])] = &[
    (
        "audio_tokenizer/audio_encoder.py",
        include_bytes!("ming/audio_tokenizer/audio_encoder.py"),
    ),
    (
        "audio_tokenizer/configuration_audio_vae.py",
        include_bytes!("ming/audio_tokenizer/configuration_audio_vae.py"),
    ),
    (
        "audio_tokenizer/istft.py",
        include_bytes!("ming/audio_tokenizer/istft.py"),
    ),
    (
        "audio_tokenizer/modeling_audio_vae.py",
        include_bytes!("ming/audio_tokenizer/modeling_audio_vae.py"),
    ),
    (
        "audio_tokenizer/rope.py",
        include_bytes!("ming/audio_tokenizer/rope.py"),
    ),
    (
        "audio_tokenizer/vae_modules.py",
        include_bytes!("ming/audio_tokenizer/vae_modules.py"),
    ),
    (
        "configuration_bailingmm.py",
        include_bytes!("ming/configuration_bailingmm.py"),
    ),
    ("fm/CFM.py", include_bytes!("ming/fm/CFM.py")),
    ("fm/dit.py", include_bytes!("ming/fm/dit.py")),
    ("fm/flowloss.py", include_bytes!("ming/fm/flowloss.py")),
    ("fm/modules.py", include_bytes!("ming/fm/modules.py")),
    (
        "frontend/__init__.py",
        include_bytes!("ming/frontend/__init__.py"),
    ),
    (
        "frontend/audio_processing.py",
        include_bytes!("ming/frontend/audio_processing.py"),
    ),
    (
        "frontend/text_processing.py",
        include_bytes!("ming/frontend/text_processing.py"),
    ),
    (
        "frontend/text_segment_cut.py",
        include_bytes!("ming/frontend/text_segment_cut.py"),
    ),
    ("frontend/toolkit.py", include_bytes!("ming/frontend/toolkit.py")),
    ("LICENSE-Ming", include_bytes!("ming/LICENSE-Ming")),
    ("ming_tts.py", include_bytes!("ming/ming_tts.py")),
    (
        "modeling_bailingmm.py",
        include_bytes!("ming/modeling_bailingmm.py"),
    ),
    ("prompt_contract.py", include_bytes!("ming/prompt_contract.py")),
    ("spkemb_extractor.py", include_bytes!("ming/spkemb_extractor.py")),
    ("tts_tasks.py", include_bytes!("ming/tts_tasks.py")),
    ("worker.py", include_bytes!("worker.py")),
];
