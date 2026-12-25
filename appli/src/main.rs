//! Aria Atrium : l'exe Windows. Le socle (crate aria-coeur, fonction `fenetre`) prépare le dossier de données,
//! propose l'installation, ouvre la fenêtre Tauri et tient tout le contrat ; l'appli lui donne son identité et ses
//! propres commandes, listées dans build.rs.

// Pas de console derrière la fenêtre, sauf en débogage.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod agents_perso;
mod arriere_plan;
mod artefacts;
mod chargement;
mod commandes;
mod competences;
mod conversations;
mod decouvrir;
mod discussion;
mod exporter;
mod fichier_reglages;
mod github;
mod huggingface;
#[cfg(test)]
mod journal_discret;
mod liens;
mod linux;
mod mcp;
mod messages;
mod modeles;
mod moteurs;
mod navigateur;
mod passerelle;
mod pdf;
mod pieces;
mod presets;
mod protection;
mod reglages_agent;
mod reponses;
mod reprise;
mod souvenirs;
mod terminal;
mod voix;

use std::path::PathBuf;

use aria_coeur::fenetre::{self, Appli};
use aria_coeur::identite::Identite;
use aria_coeur::{Dossier, journal};

/// La promesse de l'appli, en une phrase.
// Laissée sur une ligne quelle que soit sa longueur : init.ps1 y écrit une promesse de 200 caractères au plus, et
// rustfmt couperait la ligne au-delà de la largeur fixée par rustfmt.toml (issue #57).
#[rustfmt::skip]
const PROMESSE: &str = "Tes modèles d'IA tournent sur ton PC, et tes conversations y restent.";

/// Ce que l'appli dit d'elle-même, rempli par init.ps1.
const IDENTITE: Identite = Identite {
    nom: "Atrium",
    promesse: PROMESSE,
    // La version de `[workspace.package]` dans Cargo.toml : celle de l'appli, pas celle du socle.
    version: env!("CARGO_PKG_VERSION"),
    en_fond: false,
};

/// Ce que « Supprimer aussi mes données » efface en plus des fichiers du socle, dans les mots de l'utilisateur : le
/// dialogue « Désinstaller » les cite. Un dossier de plus dans les données s'ajoute ici et au README.
const CONTENU_DES_DONNEES: &[&str] = &[
    "conversations",
    "souvenirs",
    "fiche « Toi »",
    "compétences",
    "agents",
    "artefacts",
    "connecteurs",
    "données du navigateur piloté",
    "disque du Linux isolé",
];

/// La fiche « Toi » et les souvenirs de la 0.27 : à part de la reprise du socle, jouée une fois pour toutes avant
/// qu'Atrium sache les lire.
fn reprendre_les_souvenirs() {
    let Some(profil) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return;
    };
    let Ok(dossier) = Dossier::du_profil() else {
        return;
    };
    let maintenant = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or_default();
    let ancien = reprise::ancien_dossier(&profil).join("data");
    for note in souvenirs::reprendre_027(&dossier, &ancien, maintenant) {
        journal::consigner(&dossier, "reprise", &note);
    }
}

fn main() {
    // Aria-Atrium.exe --voix : le processus de dictée, sans fenêtre ni instance unique (voir oix).
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some(voix::ARGUMENT_TRAVAILLEUR) {
        std::process::exit(voix::travailleur::lancer());
    }
    let mut appli = Appli::new(
        tauri::generate_context!(),
        tauri::generate_handler![
            commandes::lister_conversations,
            commandes::creer_conversation,
            commandes::classer_conversation,
            commandes::etat_moteurs,
            commandes::verifier_moteurs,
            commandes::installer_moteur,
            commandes::basculer_moteur,
            commandes::regler_maj_moteurs,
            commandes::lister_modeles,
            commandes::apercu_suppression_modele,
            commandes::supprimer_modele,
            commandes::ajouter_dossier_modeles,
            commandes::retirer_dossier_modeles,
            commandes::etat_modele,
            commandes::charger_modele,
            commandes::decharger_modele,
            commandes::lire_messages,
            commandes::lire_image,
            commandes::rembobiner,
            commandes::lister_agents,
            commandes::enregistrer_agent,
            commandes::supprimer_agent,
            commandes::resumer_maintenant,
            commandes::exporter_conversation,
            commandes::envoyer_message,
            commandes::lire_souvenirs,
            commandes::regler_souvenirs,
            commandes::enregistrer_toi,
            commandes::enregistrer_souvenir,
            commandes::supprimer_souvenir,
            commandes::annuler_souvenir,
            voix::commandes::etat_voix,
            voix::commandes::installer_voix,
            voix::commandes::retirer_voix,
            voix::commandes::regler_voix,
            voix::commandes::regler_lecture,
            passerelle::etat_passerelle,
            passerelle::regler_passerelle,
            passerelle::lire_jeton_passerelle,
            passerelle::renouveler_jeton_passerelle,
            voix::premium::commandes::etat_voix_premium,
            voix::premium::commandes::installer_voix_premium,
            voix::premium::commandes::retirer_voix_premium,
            voix::premium::commandes::preparer_voix_premium,
            voix::premium::commandes::liberer_voix_premium,
            voix::premium::commandes::dire_premium,
            voix::commandes::preparer_dictee,
            voix::commandes::liberer_dictee,
            voix::commandes::transcrire_dictee,
            commandes::arreter_reponse,
            commandes::lire_instructions,
            commandes::etat_navigateur,
            commandes::main_navigateur,
            commandes::vider_navigateur,
            arriere_plan::lister_arriere_plan,
            arriere_plan::arreter_arriere_plan,
            arriere_plan::suivre_arriere_plan,
            terminal::terminal_ouvrir,
            terminal::terminal_ecrire,
            terminal::terminal_taille,
            terminal::terminal_fermer,
            terminal::ouvrir_powershell_admin,
            mcp::commandes::catalogue_connecteurs,
            mcp::commandes::installer_connecteur,
            mcp::commandes::ouvrir_page_jeton,
            mcp::commandes::lister_extensions,
            mcp::commandes::apercu_extensions,
            mcp::commandes::ajouter_extensions,
            mcp::commandes::activer_extension,
            mcp::commandes::retirer_extension,
            mcp::commandes::outils_extension,
            mcp::commandes::regler_outil_extension,
            mcp::commandes::journal_extension,
            commandes::definir_modele_defaut,
            commandes::nettoyer_moteur,
            commandes::ranger_modeles,
            commandes::choisir_dossier_travail,
            commandes::retirer_dossier_travail,
            commandes::lire_accord,
            commandes::repondre_accord,
            commandes::lister_modifications,
            commandes::annuler_modification,
            commandes::etat_linux,
            commandes::regler_maj_linux,
            commandes::installer_linux,
            commandes::maj_linux,
            commandes::retirer_linux,
            commandes::regler_recherche,
            commandes::installer_recherche,
            commandes::lister_competences,
            commandes::activer_competence,
            commandes::enregistrer_competence,
            commandes::supprimer_competence,
            commandes::importer_competence,
            commandes::lister_artefacts,
            commandes::source_artefact,
            commandes::supprimer_artefact,
            commandes::lire_reglage_modele,
            commandes::enregistrer_reglage_modele,
            commandes::enregistrer_instructions,
            commandes::chercher_modeles,
            commandes::fiche_modele,
            commandes::acces_modele,
            commandes::compte_huggingface,
            commandes::enregistrer_jeton_huggingface,
            commandes::oublier_jeton_huggingface,
            commandes::ouvrir_huggingface,
            commandes::telecharger_modele,
            commandes::lire_reglages_agent,
            commandes::enregistrer_reglages_agent,
            commandes::oublier_accords,
            commandes::repondre_question,
            commandes::supprimer_conversation,
            commandes::lister_sections,
            commandes::changer_section
        ],
    );
    appli = appli.titre_de_sauvegarde(messages::titre_de_sauvegarde);
    appli = appli.contenu_des_donnees(CONTENU_DES_DONNEES);
    appli = appli.preparer(|constructeur| {
        reprendre_les_souvenirs();
        passerelle::demarrer_au_lancement();
        #[cfg(debug_assertions)]
        let constructeur = constructeur.plugin(navigateur::essai::greffon());
        constructeur
    });
    // La 0.27 (Aria Pilote) range ses données dans le `data\` de son propre dossier : le socle le copie avant la
    // reprise, une seule fois. Ce qu'elle laisse ensuite se range depuis les Paramètres, avec accord.
    if let Some(profil) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let ancien = reprise::ancien_dossier(&profil).join("data");
        appli = appli
            .ancienne_version(reprise::restes(&profil))
            .avertir_ancienne_version(
                "La 0.27 (Aria Pilote) ne se lancera plus. Ses conversations et ses modèles restent dans son dossier.",
            );
        appli = appli.reprendre(ancien, move |copie, dossier, bilan| {
            reprise::reprendre(copie, dossier, &profil, bilan);
        });
    }
    fenetre::lancer(IDENTITE, appli);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un texte refusé par le socle arrêterait l'appli au lancement.
    #[test]
    fn le_contenu_des_donnees_est_accepte_par_le_socle() {
        assert_eq!(
            aria_coeur::desinstallation::verifier_contenu(CONTENU_DES_DONNEES),
            Ok(())
        );
    }
}
