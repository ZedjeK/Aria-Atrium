// Prépare la compilation Tauri : icône et version dans l'exe, et une autorisation par commande. Une commande absente
// de ces listes n'est pas appelable depuis l'interface, même si le code Rust l'expose.
//
// Les commandes du socle viennent du socle lui-même (DEP_ARIA_COEUR_COMMANDES, publiée par son build.rs) : l'appli
// ne liste que les siennes.

/// Les commandes de l'appli (main.rs, `generate_handler!`).
const COMMANDES_APPLI: &[&str] = &[
    "lister_conversations",
    "creer_conversation",
    "classer_conversation",
    "etat_moteurs",
    "verifier_moteurs",
    "installer_moteur",
    "basculer_moteur",
    "regler_maj_moteurs",
    "lister_modeles",
    "apercu_suppression_modele",
    "supprimer_modele",
    "ajouter_dossier_modeles",
    "retirer_dossier_modeles",
    "etat_modele",
    "charger_modele",
    "decharger_modele",
    "lire_messages",
    "lire_image",
    "rembobiner",
    "lister_agents",
    "enregistrer_agent",
    "supprimer_agent",
    "resumer_maintenant",
    "exporter_conversation",
    "envoyer_message",
    "lire_souvenirs",
    "regler_souvenirs",
    "enregistrer_toi",
    "enregistrer_souvenir",
    "supprimer_souvenir",
    "annuler_souvenir",
    "etat_voix",
    "installer_voix",
    "retirer_voix",
    "regler_voix",
    "regler_lecture",
    "etat_passerelle",
    "regler_passerelle",
    "lire_jeton_passerelle",
    "renouveler_jeton_passerelle",
    "etat_voix_premium",
    "installer_voix_premium",
    "retirer_voix_premium",
    "preparer_voix_premium",
    "liberer_voix_premium",
    "dire_premium",
    "preparer_dictee",
    "liberer_dictee",
    "transcrire_dictee",
    "arreter_reponse",
    "lire_instructions",
    "etat_navigateur",
    "main_navigateur",
    "vider_navigateur",
    "lister_arriere_plan",
    "arreter_arriere_plan",
    "suivre_arriere_plan",
    "terminal_ouvrir",
    "terminal_ecrire",
    "terminal_taille",
    "terminal_fermer",
    "ouvrir_powershell_admin",
    "catalogue_connecteurs",
    "installer_connecteur",
    "ouvrir_page_jeton",
    "lister_extensions",
    "apercu_extensions",
    "ajouter_extensions",
    "activer_extension",
    "retirer_extension",
    "outils_extension",
    "regler_outil_extension",
    "journal_extension",
    "definir_modele_defaut",
    "nettoyer_moteur",
    "ranger_modeles",
    "choisir_dossier_travail",
    "retirer_dossier_travail",
    "lire_accord",
    "repondre_accord",
    "lister_modifications",
    "annuler_modification",
    "etat_linux",
    "regler_maj_linux",
    "installer_linux",
    "maj_linux",
    "retirer_linux",
    "regler_recherche",
    "installer_recherche",
    "lister_competences",
    "activer_competence",
    "enregistrer_competence",
    "supprimer_competence",
    "importer_competence",
    "lister_artefacts",
    "source_artefact",
    "supprimer_artefact",
    "lire_reglage_modele",
    "enregistrer_reglage_modele",
    "enregistrer_instructions",
    "chercher_modeles",
    "fiche_modele",
    "acces_modele",
    "compte_huggingface",
    "enregistrer_jeton_huggingface",
    "oublier_jeton_huggingface",
    "ouvrir_huggingface",
    "telecharger_modele",
    "lire_reglages_agent",
    "enregistrer_reglages_agent",
    "oublier_accords",
    "repondre_question",
    "supprimer_conversation",
    "lister_sections",
    "changer_section",
];

fn main() {
    let socle = std::env::var("DEP_ARIA_COEUR_COMMANDES").unwrap_or_default();
    let mut commandes: Vec<&'static str> = socle
        .split(',')
        .filter(|c| !c.is_empty())
        .map(|c| &*c.to_owned().leak())
        .collect();
    if commandes.is_empty() {
        // Un script de build signale son échec en s'arrêtant : cargo affiche le message.
        panic!("le socle (aria-coeur) n'a pas publié ses commandes");
    }
    commandes.extend_from_slice(COMMANDES_APPLI);
    // Les bibliothèques de Windows se chargent depuis System32 : un fichier posé à côté de l'exe n'en prend pas la place.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let commandes = tauri_build::AppManifest::new().commands(commandes.leak());
    let attributs = tauri_build::Attributes::new().app_manifest(commandes);
    if let Err(erreur) = tauri_build::try_build(attributs) {
        panic!("préparation de Tauri impossible : {erreur:#}");
    }
}
