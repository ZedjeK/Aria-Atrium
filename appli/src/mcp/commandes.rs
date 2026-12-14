//! Les commandes de l'onglet « Extensions ».

use std::sync::{Mutex, PoisonError};

use aria_coeur::fenetre::{Etat, taches};
use aria_coeur::journal;
use serde::Serialize;
use tauri::{AppHandle, State};

use super::catalogue::{self, CATALOGUE};
use super::{Mode, Propose};
use crate::liens;

/// Un seul changement de la liste à la fois.
static VERROU: Mutex<()> = Mutex::new(());

#[derive(Debug, Serialize)]
pub struct ExtensionMontree {
    nom: String,
    /// La ligne exacte qui sera lancée.
    commande: String,
    /// Les noms des variables ; leurs valeurs ne sortent pas du coffre.
    variables: Vec<String>,
    actif: bool,
}

/// Un connecteur du catalogue, tel qu'on le montre avant de l'ajouter.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnecteurMontre {
    id: &'static str,
    nom: &'static str,
    editeur: &'static str,
    quoi: &'static str,
    prerequis: &'static str,
    version: &'static str,
    telechargements: Vec<TelechargementMontre>,
    /// S'il faut un jeton, comment le créer.
    aide_jeton: Option<&'static str>,
    ajoute: bool,
}

#[derive(Debug, Serialize)]
pub struct TelechargementMontre {
    quoi: &'static str,
    adresse: &'static str,
    taille: u64,
    exacte: bool,
}

#[derive(Debug, Serialize)]
pub struct OutilMontre {
    nom: String,
    description: String,
    mode: Mode,
}

/// La commande et ses arguments, ceux qui ont une espace entre guillemets.
fn ligne(commande: &str, arguments: &[String]) -> String {
    std::iter::once(commande)
        .chain(arguments.iter().map(String::as_str))
        .map(|mot| {
            if mot.is_empty() || mot.contains(' ') {
                format!("\"{mot}\"")
            } else {
                mot.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn montrees(etat: &Etat) -> Result<Vec<ExtensionMontree>, String> {
    Ok(super::lire(&etat.dossier)?
        .into_iter()
        .map(|(nom, s)| ExtensionMontree {
            nom,
            commande: ligne(&s.commande, &s.arguments),
            variables: s.variables,
            actif: s.actif,
        })
        .collect())
}

#[tauri::command(async)]
pub fn catalogue_connecteurs(etat: State<'_, Etat>) -> Result<Vec<ConnecteurMontre>, String> {
    let branches = super::lire(&etat.dossier)?;
    Ok(CATALOGUE
        .iter()
        .map(|c| ConnecteurMontre {
            id: c.id,
            nom: c.nom,
            editeur: c.editeur,
            quoi: c.quoi,
            prerequis: c.prerequis,
            version: c.version,
            telechargements: catalogue::telechargements(c)
                .into_iter()
                .map(|t| TelechargementMontre {
                    quoi: t.quoi,
                    adresse: t.adresse,
                    taille: t.taille,
                    exacte: t.exacte,
                })
                .collect(),
            aide_jeton: c.jeton.as_ref().map(|j| j.aide),
            ajoute: branches.contains_key(c.id),
        })
        .collect())
}

/// Télécharge, vérifie et branche un connecteur du catalogue, avec le jeton que l'utilisateur a créé.
#[tauri::command(async)]
pub fn installer_connecteur(
    app: AppHandle,
    etat: State<'_, Etat>,
    id: String,
    jeton: String,
) -> Result<(), String> {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    let connecteur = catalogue::trouver(&id)?;
    let tache = taches::commencer(&app, "Ajout du connecteur");
    let resultat = catalogue::installer(
        &etat.dossier,
        &id,
        &jeton,
        |recu, total| tache.avancer(Some(recu as f64 / total.max(1) as f64), connecteur.nom),
        || tache.annulee(),
    );
    // L'écran dit le connecteur et la raison ; le Journal, seulement qu'un connecteur a été ajouté ou non.
    let pour_l_ecran = match &resultat {
        Ok(()) => format!("connecteur {} {} ajouté", connecteur.id, connecteur.version),
        Err(e) => format!("connecteur {} non ajouté : {e}", connecteur.id),
    };
    let pour_le_journal = if resultat.is_ok() {
        "un connecteur ajouté"
    } else {
        "un connecteur non ajouté"
    };
    journal::consigner(&etat.dossier, "extension", pour_le_journal);
    tache.finir(resultat.clone().map(|()| pour_l_ecran));
    resultat
}

/// Ouvre la page où l'utilisateur crée le jeton d'un connecteur.
#[tauri::command(async)]
pub fn ouvrir_page_jeton(id: String) -> Result<(), String> {
    let jeton = catalogue::trouver(&id)?.jeton.as_ref();
    liens::ouvrir(
        jeton
            .ok_or_else(|| "ce connecteur ne demande pas de jeton".to_owned())?
            .page,
    )
}

#[tauri::command(async)]
pub fn lister_extensions(etat: State<'_, Etat>) -> Result<Vec<ExtensionMontree>, String> {
    montrees(&etat)
}

/// Ce qu'une configuration collée ajouterait, sans rien enregistrer ni lancer.
#[tauri::command(async)]
pub fn apercu_extensions(texte: String) -> Result<Vec<ExtensionMontree>, String> {
    Ok(super::interpreter(&texte)?
        .into_iter()
        .map(|p: Propose| ExtensionMontree {
            commande: ligne(&p.commande, &p.arguments),
            variables: p.variables.into_keys().collect(),
            nom: p.nom,
            actif: false,
        })
        .collect())
}

#[tauri::command(async)]
pub fn ajouter_extensions(etat: State<'_, Etat>, texte: String) -> Result<Vec<ExtensionMontree>, String> {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    let proposes = super::interpreter(&texte)?;
    let ajoutees = proposes.len();
    super::ajouter(&etat.dossier, proposes)?;
    journal::consigner(
        &etat.dossier,
        "extension",
        &format!("{ajoutees} extension(s) ajoutée(s), éteinte(s)"),
    );
    montrees(&etat)
}

#[tauri::command(async)]
pub fn activer_extension(
    etat: State<'_, Etat>,
    nom: String,
    actif: bool,
) -> Result<Vec<ExtensionMontree>, String> {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    super::activer(&etat.dossier, &nom, actif)?;
    let quoi = if actif { "activée" } else { "éteinte" };
    journal::consigner(&etat.dossier, "extension", &format!("une extension {quoi}"));
    montrees(&etat)
}

#[tauri::command(async)]
pub fn retirer_extension(etat: State<'_, Etat>, nom: String) -> Result<Vec<ExtensionMontree>, String> {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    super::retirer(&etat.dossier, &nom)?;
    journal::consigner(
        &etat.dossier,
        "extension",
        "une extension retirée, secrets effacés",
    );
    montrees(&etat)
}

/// Les outils d'une extension active : la démarre au besoin.
#[tauri::command(async)]
pub fn outils_extension(etat: State<'_, Etat>, nom: String) -> Result<Vec<OutilMontre>, String> {
    let serveurs = super::lire(&etat.dossier)?;
    let serveur = serveurs
        .get(&nom)
        .filter(|s| s.actif)
        .ok_or_else(|| "active d'abord cette extension".to_owned())?;
    let connexion = super::connexion(&etat.dossier, &nom)?;
    let connexion = connexion.lock().unwrap_or_else(PoisonError::into_inner);
    Ok(connexion
        .outils
        .iter()
        .map(|o| OutilMontre {
            nom: o.nom.clone(),
            description: o.description.clone(),
            mode: serveur.modes.get(&o.nom).copied().unwrap_or_default(),
        })
        .collect())
}

#[tauri::command(async)]
pub fn regler_outil_extension(
    etat: State<'_, Etat>,
    nom: String,
    outil: String,
    mode: Mode,
) -> Result<(), String> {
    let _verrou = VERROU.lock().unwrap_or_else(PoisonError::into_inner);
    super::regler(&etat.dossier, &nom, &outil, mode)
}

/// La fin de ce que le serveur a écrit sur sa sortie d'erreur.
#[tauri::command(async)]
pub fn journal_extension(etat: State<'_, Etat>, nom: String) -> String {
    super::journal(&etat.dossier, &nom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_ligne_montree_dit_ou_commence_chaque_argument() {
        assert_eq!(
            ligne("npx", &["-y".into(), "C:/Mes Documents".into(), String::new()]),
            "npx -y \"C:/Mes Documents\" \"\""
        );
    }
}
