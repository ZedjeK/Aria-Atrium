//! Les commandes de l'appli que l'interface peut appeler, en plus de celles du socle. Chacune doit aussi figurer
//! dans build.rs et dans capabilities\principale.json, sinon l'interface ne peut pas l'appeler.
//!
//! Les erreurs remontent en texte français : l'interface les montre telles quelles. Jamais de secret dedans.
//!
//! Aucun titre de conversation ne va au journal : le diagnostic à coller dans un signalement de bug le reprend.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use aria_coeur::fenetre::Etat;
use aria_coeur::journal;
use tauri::State;

use crate::conversations::{self, Changement, Conversation};

/// Une seule lecture-écriture de l'index à la fois : deux gestes rapprochés ne s'écrasent pas.
static VERROU: Mutex<()> = Mutex::new(());

fn verrou() -> MutexGuard<'static, ()> {
    VERROU.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command(async)]
pub fn lister_conversations(etat: State<'_, Etat>) -> Result<Vec<Conversation>, String> {
    let _verrou = verrou();
    conversations::lister(&etat.dossier)
}

#[tauri::command(async)]
pub fn creer_conversation(etat: State<'_, Etat>) -> Result<Conversation, String> {
    let _verrou = verrou();
    // Une horloge réglée avant 1970 donne 0 : seul l'ordre de la liste en souffre.
    let maintenant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    conversations::creer(&etat.dossier, maintenant)
}

#[tauri::command(async)]
pub fn classer_conversation(
    etat: State<'_, Etat>,
    id: u64,
    changement: Changement,
) -> Result<Vec<Conversation>, String> {
    let _verrou = verrou();
    let archivage = match changement {
        Changement::Archiver { valeur: true } => Some("conversation archivée"),
        Changement::Archiver { valeur: false } => Some("conversation sortie des archives"),
        _ => None,
    };
    let liste = conversations::classer(&etat.dossier, id, changement)?;
    if let Some(bilan) = archivage {
        journal::consigner(&etat.dossier, "conversation", bilan);
    }
    Ok(liste)
}
