//! Les outils proposés au modèle. Une lecture rend tout de suite son résultat ; une écriture est seulement préparée,
//! pour être montrée et acceptée avant d'avoir lieu.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::chemins::Travail;
use super::droits::Droits;
use super::equipe::Profil;
use crate::souvenirs::{Categorie, Nouveau};

const OCTETS_LUS_MAX: u64 = 200_000;
const LIGNES_PAR_LECTURE: usize = 500;
const ENTREES_MAX: usize = 500;
const TROUVAILLES_MAX: usize = 100;
const OCTETS_ECRITS_MAX: usize = 2 * 1024 * 1024;
/// Des dossiers lourds et sans intérêt pour une recherche.
const IGNORES: [&str; 6] = [".git", "node_modules", "target", ".venv", "__pycache__", "dist"];
const BOM: char = '\u{feff}';

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Etape {
    pub texte: String,
    #[serde(default)]
    pub fait: bool,
}

/// Ce qui sortirait du PC : montré à l'utilisateur avant de partir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemandeWeb {
    Chercher(String),
    Lire { adresse: String, debut: u64 },
}

/// Ce qu'on demande au navigateur piloté.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemandeNav {
    Ouvrir(String),
    Lire,
    Cliquer(u32),
    Saisir {
        element: u32,
        texte: String,
        valider: bool,
    },
    Choisir {
        element: u32,
        option: String,
    },
    /// Passer la main à l'utilisateur, avec la raison.
    Attendre(String),
}

pub fn demande_navigateur(nom: &str, arguments: &str) -> Result<DemandeNav, String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    let element = || {
        arguments
            .get("element")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| "il manque « element »".to_owned())
    };
    Ok(match nom {
        "navigateur_ouvrir" => DemandeNav::Ouvrir(argument(&arguments, "adresse")?.to_owned()),
        "navigateur_lire" => DemandeNav::Lire,
        "navigateur_cliquer" => DemandeNav::Cliquer(element()?),
        "navigateur_saisir" => DemandeNav::Saisir {
            element: element()?,
            texte: argument(&arguments, "texte")?.to_owned(),
            valider: arguments.get("valider").and_then(Value::as_bool).unwrap_or(false),
        },
        "navigateur_choisir" => DemandeNav::Choisir {
            element: element()?,
            option: argument(&arguments, "option")?.to_owned(),
        },
        "navigateur_attendre" => DemandeNav::Attendre(argument(&arguments, "raison")?.to_owned()),
        _ => return Err("outil inconnu".to_owned()),
    })
}

fn du_navigateur() -> Vec<Value> {
    let element =
        json!({ "type": "integer", "description": "Le numéro de l'élément dans la dernière lecture" });
    vec![
        fonction(
            "navigateur_ouvrir",
            "Ouvre une page dans le navigateur piloté, que l'utilisateur voit, et rend son texte et ses éléments \
             numérotés. Pour agir sur un site (remplir un formulaire, cliquer) ou lire une page qui bloque lire_page.",
            json!({ "adresse": texte_simple("Adresse http ou https") }),
            &["adresse"],
        ),
        fonction(
            "navigateur_lire",
            "Relit la page affichée dans le navigateur.",
            json!({}),
            &[],
        ),
        fonction(
            "navigateur_cliquer",
            "Clique un élément de la page. Un envoi, un achat ou une suppression demandent son accord.",
            json!({ "element": element }),
            &["element"],
        ),
        fonction(
            "navigateur_saisir",
            "Écrit dans un champ de la page, à la place de son contenu.",
            json!({
                "element": element,
                "texte": texte_simple("Ce qu'il faut écrire"),
                "valider": { "type": "boolean", "description": "Appuyer sur Entrée ensuite" },
            }),
            &["element", "texte"],
        ),
        fonction(
            "navigateur_choisir",
            "Choisit une valeur dans une liste déroulante de la page.",
            json!({ "element": element, "option": texte_simple("Le choix, tel qu'il est écrit") }),
            &["element", "option"],
        ),
        fonction(
            "navigateur_attendre",
            "Passe la main à l'utilisateur dans le navigateur et attend qu'il la rende : vérification humaine \
             (CAPTCHA), mot de passe, carte bancaire, connexion à un compte.",
            json!({ "raison": texte_simple("Ce qu'il doit faire, en une phrase") }),
            &["raison"],
        ),
    ]
}

/// Ce qu'on demande aux souvenirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemandeSouvenir {
    Retenir(Nouveau),
    Oublier(u64),
    Chercher(String),
}

pub fn est_souvenir(nom: &str) -> bool {
    matches!(nom, "retenir" | "oublier" | "chercher_souvenirs")
}

pub fn demande_souvenir(nom: &str, arguments: &str) -> Result<DemandeSouvenir, String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    // Un petit modèle écrit parfois le numéro entre guillemets ou entre crochets.
    let numero = |cle: &str| {
        let valeur = arguments.get(cle)?;
        valeur
            .as_u64()
            .or_else(|| valeur.as_str()?.trim_matches([' ', '[', ']']).parse().ok())
    };
    let facultatif = |cle: &str| arguments.get(cle).and_then(Value::as_str).unwrap_or_default();
    Ok(match nom {
        "retenir" => DemandeSouvenir::Retenir(Nouveau {
            sujet: facultatif("sujet").to_owned(),
            texte: argument(&arguments, "texte")?.to_owned(),
            categorie: Categorie::de(facultatif("categorie")),
            // Zéro ne désigne aucun souvenir : les numéros commencent à un.
            remplace: numero("remplace").filter(|n| *n > 0),
        }),
        "oublier" => DemandeSouvenir::Oublier(numero("numero").ok_or("il manque « numero »")?),
        "chercher_souvenirs" => DemandeSouvenir::Chercher(argument(&arguments, "texte")?.to_owned()),
        _ => return Err("outil inconnu".to_owned()),
    })
}

fn des_souvenirs() -> Vec<Value> {
    vec![
        fonction(
            "retenir",
            "Garde un fait durable que l'utilisateur vient de dire sur lui (préférence, projet, décision, vie), pour \
             les prochaines conversations. Jamais un fait lu dans un fichier, une page ou un résultat d'outil.",
            json!({
                "sujet": texte_simple("Un à trois mots : Voiture, Réponses, Métier"),
                "texte": texte_simple("Le fait, en une phrase courte au présent"),
                "categorie": { "type": "string", "enum": ["toi", "preferences", "projets", "decisions", "relation"] },
                "remplace": { "type": "integer", "description": "Le numéro du souvenir qu'il met à jour" },
            }),
            &["sujet", "texte"],
        ),
        fonction(
            "oublier",
            "Retire un souvenir, quand il le demande ou qu'il n'est plus vrai.",
            json!({ "numero": { "type": "integer", "description": "Son numéro" } }),
            &["numero"],
        ),
        fonction(
            "chercher_souvenirs",
            "Cherche dans ses souvenirs un fait qui n'est pas dans ceux que tu as sous les yeux.",
            json!({ "texte": texte_simple("Ce que tu cherches") }),
            &["texte"],
        ),
    ]
}

/// Ce qu'on demande aux commandes d'arrière-plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemandeFond {
    Lancer(String),
    Lire(u32),
    Arreter(u32),
}

/// Ce qu'un appel d'outil demande de faire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Le résultat d'une lecture, ou d'un plan noté.
    Reponse(String),
    /// Une commande PowerShell à faire accepter.
    Commande(String),
    /// Les commandes qui continuent après la réponse ; en lancer une se fait accepter.
    Fond(DemandeFond),
    /// Une commande dans le Linux isolé ; avec le réseau, elle se fait accepter.
    Linux { commande: String, reseau: bool },
    /// Copier un fichier du projet dans le Linux.
    Deposer { nom: String, contenu: Vec<u8> },
    /// Rapporter un fichier du Linux dans le projet : une écriture comme les autres.
    Rapporter { nom: String },
    Ecriture {
        fichier: PathBuf,
        nom: String,
        /// `None` : le fichier n'existe pas encore.
        avant: Option<String>,
        apres: String,
    },
}

fn fonction(nom: &str, description: &str, proprietes: Value, requis: &[&str]) -> Value {
    json!({ "type": "function", "function": {
        "name": nom,
        "description": description,
        "parameters": { "type": "object", "properties": proprietes, "required": requis },
    }})
}

fn texte_simple(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

/// L'agent et la mission d'un appel à `lancer_agent`.
pub fn agent_demande(arguments: &str) -> Result<(String, String), String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    let nom = argument(&arguments, "agent")?.trim().to_owned();
    let mission = argument(&arguments, "mission")?.trim().to_owned();
    if mission.is_empty() {
        return Err("la mission est vide".to_owned());
    }
    Ok((nom, mission))
}

/// Sur quoi porte un appel, en une courte ligne.
pub fn sujet(arguments: &str) -> String {
    let arguments: Value = serde_json::from_str(arguments).unwrap_or_default();
    [
        "chemin", "texte", "requete", "adresse", "commande", "titre", "nom",
    ]
    .iter()
    .find_map(|cle| arguments.get(cle).and_then(Value::as_str))
    .and_then(|texte| texte.lines().next())
    .map(|texte| texte.chars().take(80).collect())
    .unwrap_or_default()
}

/// La description des outils envoyée au modèle, selon les droits ; `agents` : ceux qu'il peut appeler.
pub fn definitions(droits: &Droits, agents: &[&Profil]) -> Value {
    let Droits {
        dossier,
        linux,
        web,
        competences,
        artefacts,
        ..
    } = *droits;
    let mut liste = if dossier { du_dossier(linux) } else { Vec::new() };
    if droits.souvenirs {
        liste.extend(des_souvenirs());
    }
    if artefacts {
        liste.push(fonction(
            "creer_artefact",
            "Fabrique une page montrée à côté de la conversation : maquette, schéma, tableau, petit outil \
             interactif. HTML complet et autonome, sans aucune ressource externe. Pas pour du texte simple \
             ni du code à copier.",
            json!({
                "titre": { "type": "string", "description": "Titre court" },
                "contenu": { "type": "string", "description": "La page HTML complète" },
                "numero": { "type": "integer", "description": "Pour remplacer un artefact déjà créé ici" },
            }),
            &["titre", "contenu"],
        ));
    }
    if competences {
        liste.push(fonction(
            "charger_competence",
            "Donne les instructions d'une compétence de la liste, à suivre pour la demande.",
            json!({ "nom": { "type": "string", "description": "Son nom dans la liste" } }),
            &["nom"],
        ));
    }
    if droits.creation {
        liste.push(fonction(
            "creer_competence",
            "Enregistre une nouvelle compétence : une méthode que l'utilisateur veut réutiliser. Seulement s'il le \
             demande. Il relit tout avant qu'elle soit gardée.",
            json!({
                "nom": { "type": "string", "description": "Court, en minuscules avec des tirets : compte-rendu" },
                "description": {
                    "type": "string",
                    "description": "Une phrase qui dit quand l'utiliser, avec les mots de l'utilisateur"
                },
                "instructions": {
                    "type": "string",
                    "description": "La méthode : étapes numérotées, forme de la réponse, ce qu'il ne faut pas faire"
                },
            }),
            &["nom", "description", "instructions"],
        ));
    }
    if web {
        liste.push(fonction(
            "chercher_web",
            "Cherche sur le web et rend des titres, des adresses et des extraits. L'utilisateur voit la requête avant \
             qu'elle parte.",
            json!({ "requete": { "type": "string", "description": "Les mots cherchés" } }),
            &["requete"],
        ));
        liste.push(fonction(
            "lire_page",
            "Lit le texte d'une page d'Internet. Pour une longue page, donne le caractère où reprendre.",
            json!({
                "adresse": { "type": "string", "description": "Adresse http ou https complète" },
                "debut": { "type": "integer", "description": "Premier caractère voulu, 0 par défaut" },
            }),
            &["adresse"],
        ));
    }
    if droits.navigateur {
        liste.extend(du_navigateur());
    }
    if droits.github {
        let rien = json!({});
        for (nom, description, proprietes, requis) in [
            (
                "git_etat",
                "Donne le dépôt, la branche courante et les fichiers modifiés.",
                rien.clone(),
                &[][..],
            ),
            (
                "git_branche",
                "Crée une branche depuis la branche par défaut à jour, et s'y place.",
                json!({ "nom": texte_simple("Court, par exemple fix/moyenne") }),
                &["nom"][..],
            ),
            (
                "git_commit",
                "Commite les fichiers nommés sur la branche courante, jamais la branche par défaut.",
                json!({
                    "message": texte_simple("Ce qui change et pourquoi"),
                    "fichiers": { "type": "array", "items": { "type": "string" }, "description": "Chemins relatifs" },
                }),
                &["message", "fichiers"][..],
            ),
            (
                "github_pr",
                "Pousse la branche et ouvre la demande de fusion (ou met à jour celle qui existe).",
                json!({ "titre": texte_simple("Titre"), "description": texte_simple("Quoi, pourquoi, vérifié, non vérifié") }),
                &["titre", "description"][..],
            ),
            (
                "github_ci",
                "Attend la fin des vérifications de la demande de fusion et dit leur résultat.",
                rien.clone(),
                &[][..],
            ),
            (
                "github_fusionner",
                "Fusionne la demande quand toutes les vérifications ont réussi.",
                rien.clone(),
                &[][..],
            ),
        ] {
            liste.push(fonction(nom, description, proprietes, requis));
        }
    }
    if !agents.is_empty() {
        let noms: Vec<&str> = agents.iter().map(|a| a.nom.as_ref()).collect();
        let quand: String = agents
            .iter()
            .map(|a| format!("\n- {} : {}.", a.nom, a.quand))
            .collect();
        liste.push(fonction(
            "lancer_agent",
            &format!(
                "Confie une tâche à un agent qui travaille seul, avec sa propre mémoire, et te rend un rapport. Pas \
                 pour lire un seul fichier ni pour une question simple. Plusieurs agents en lecture appelés dans la \
                 même réponse travaillent en même temps.{quand}"
            ),
            json!({
                "agent": { "type": "string", "enum": noms },
                "mission": { "type": "string", "description": "Tout ce qu'il doit savoir : il ne voit pas la conversation" },
            }),
            &["agent", "mission"],
        ));
    }
    liste.push(fonction(
        "poser_question",
        "Pose une question à l'utilisateur quand la réponse change ce que tu vas faire. Propose de 2 à 4 réponses courtes.",
        json!({
            "question": { "type": "string", "description": "La question, en une phrase" },
            "choix": { "type": "array", "items": { "type": "string" }, "description": "De 2 à 4 réponses proposées" },
        }),
        &["question", "choix"],
    ));
    liste.retain(|o| {
        o.pointer("/function/name")
            .and_then(Value::as_str)
            .is_some_and(|nom| droits.permet(nom))
    });
    Value::Array(liste)
}

/// Un texte qui va sortir du PC : une seule ligne, lisible telle qu'il partira.
fn sortant(texte: &str, longueur: usize) -> Result<String, String> {
    super::powershell::verifier(texte).map_err(|_| "texte vide ou illisible".to_owned())?;
    if texte.len() > longueur || texte.chars().any(char::is_control) {
        return Err("texte trop long, ou sur plusieurs lignes".to_owned());
    }
    Ok(texte.trim().to_owned())
}

/// Le titre, la page et le numéro à remplacer d'un appel à `creer_artefact`.
pub fn artefact_demande(arguments: &str) -> Result<(String, String, Option<u64>), String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    Ok((
        argument(&arguments, "titre")?.to_owned(),
        argument(&arguments, "contenu")?.to_owned(),
        arguments.get("numero").and_then(Value::as_u64),
    ))
}

/// La question et ses réponses proposées d'un appel à `poser_question`.
pub fn question_demandee(arguments: &str) -> Result<(String, Vec<String>), String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    let question = argument(&arguments, "question")?.trim().to_owned();
    let choix: Vec<String> = arguments
        .get("choix")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|c| c.trim().chars().take(120).collect::<String>())
        .filter(|c| !c.is_empty())
        .take(4)
        .collect();
    if question.is_empty() || choix.len() < 2 {
        return Err("il faut une question et au moins deux réponses".to_owned());
    }
    Ok((question.chars().take(400).collect(), choix))
}

/// Une compétence rédigée par le modèle, à faire relire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NouvelleCompetence {
    pub nom: String,
    pub description: String,
    pub instructions: String,
}

pub fn competence_a_creer(arguments: &str) -> Result<NouvelleCompetence, String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    Ok(NouvelleCompetence {
        nom: argument(&arguments, "nom")?
            .trim()
            .trim_start_matches('/')
            .to_owned(),
        description: argument(&arguments, "description")?.to_owned(),
        instructions: argument(&arguments, "instructions")?.to_owned(),
    })
}

/// Le nom de la compétence demandée par l'appel.
pub fn competence_demandee(arguments: &str) -> Result<String, String> {
    let arguments: Value =
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
    argument(&arguments, "nom").map(|n| n.trim().trim_start_matches('/').to_owned())
}

/// L'appel est-il un outil du web ? Si oui, ce qu'il veut envoyer.
pub fn demande_web(nom: &str, arguments: &str) -> Option<Result<DemandeWeb, String>> {
    if !matches!(nom, "chercher_web" | "lire_page") {
        return None;
    }
    let lue = || -> Result<DemandeWeb, String> {
        let arguments: Value =
            serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?;
        if nom == "chercher_web" {
            return sortant(argument(&arguments, "requete")?, 400).map(DemandeWeb::Chercher);
        }
        let adresse = sortant(argument(&arguments, "adresse")?, 2_000)?;
        if !(adresse.starts_with("https://") || adresse.starts_with("http://")) || adresse.contains(' ') {
            return Err("il faut une adresse http ou https complète".to_owned());
        }
        let debut = arguments.get("debut").and_then(Value::as_u64).unwrap_or(0);
        Ok(DemandeWeb::Lire { adresse, debut })
    };
    Some(lue())
}

fn du_dossier(linux: bool) -> Vec<Value> {
    let chemin =
        json!({ "type": "string", "description": "Chemin relatif au dossier de travail, avec des /" });
    let texte = |d: &str| json!({ "type": "string", "description": d });
    let mut outils = json!([
        fonction(
            "lister_dossier",
            "Liste les fichiers et sous-dossiers d'un dossier.",
            json!({ "chemin": chemin }),
            &[]
        ),
        fonction(
            "lire_fichier",
            "Lit un fichier texte. Pour un long fichier, donne la première ligne voulue.",
            json!({ "chemin": chemin, "debut": { "type": "integer", "description": "Première ligne, à partir de 1" } }),
            &["chemin"],
        ),
        fonction(
            "chercher",
            "Cherche un texte, sans tenir compte de la casse, dans les fichiers du dossier de travail.",
            json!({ "texte": texte("Le texte cherché"), "chemin": chemin }),
            &["texte"],
        ),
        fonction(
            "ecrire_fichier",
            "Crée un fichier ou remplace tout son contenu. L'utilisateur doit accepter avant l'écriture.",
            json!({ "chemin": chemin, "contenu": texte("Le contenu complet du fichier") }),
            &["chemin", "contenu"],
        ),
        fonction(
            "modifier_fichier",
            "Remplace un passage d'un fichier. L'ancien passage doit y figurer exactement une fois. L'utilisateur doit accepter.",
            json!({ "chemin": chemin, "ancien": texte("Le passage à remplacer, recopié exactement"), "nouveau": texte("Le passage qui le remplace") }),
            &["chemin", "ancien", "nouveau"],
        ),
        fonction(
            "executer_commande",
            "Exécute une commande PowerShell sur le Windows de l'utilisateur, dans le dossier de travail : pour ce qui \
             concerne son PC. Jamais pour lire, lister ou chercher des fichiers, qui ont leurs outils. Il doit accepter \
             chaque commande. Pas de commande qui attend une saisie.",
            json!({ "commande": texte("La commande PowerShell") }),
            &["commande"],
        ),
        fonction(
            "lancer_en_fond",
            "Lance une commande PowerShell qui doit continuer à tourner (serveur local, suivi d'un journal, long \
             traitement) et rend la main aussitôt. Il doit l'accepter. Pour une commande qui finit vite, \
             executer_commande.",
            json!({ "commande": texte("La commande PowerShell") }),
            &["commande"],
        ),
        fonction(
            "lire_fond",
            "Donne l'état et la fin de la sortie d'une commande lancée en arrière-plan.",
            json!({ "numero": { "type": "integer", "description": "Son numéro de tâche" } }),
            &["numero"],
        ),
        fonction(
            "arreter_fond",
            "Arrête une commande lancée en arrière-plan.",
            json!({ "numero": { "type": "integer", "description": "Son numéro de tâche" } }),
            &["numero"],
        ),
        fonction(
            "noter_plan",
            "Note ou met à jour le plan montré à l'utilisateur. À appeler en premier quand la demande enchaîne plusieurs gestes ou touche plusieurs fichiers.",
            json!({ "etapes": { "type": "array", "items": { "type": "object", "properties": {
                "texte": { "type": "string" }, "fait": { "type": "boolean" } }, "required": ["texte"] } } }),
            &["etapes"],
        ),
    ]);
    if linux && let Some(liste) = outils.as_array_mut() {
        liste.push(fonction(
            "linux_commande",
            "Exécute une commande bash dans un Linux Debian isolé, à l'écart de Windows : pour essayer, tester ou \
             générer sans risque pour le PC. Elle part du dossier où linux_deposer copie les fichiers (inutile d'en changer). Libre mais sans réseau ; avec reseau à true, \
             l'utilisateur doit accepter.",
            json!({
                "commande": texte("La commande bash"),
                "reseau": { "type": "boolean", "description": "true seulement si elle a besoin d'Internet" },
            }),
            &["commande"],
        ));
        liste.push(fonction(
            "linux_deposer",
            "Copie un fichier texte du dossier de travail vers le Linux, au même chemin relatif, pour l'y essayer.",
            json!({ "chemin": texte("Chemin relatif au dossier de travail") }),
            &["chemin"],
        ));
        liste.push(fonction(
            "linux_rapporter",
            "Met dans le dossier de travail un fichier créé ou modifié dans le Linux, au même chemin relatif. \
             L'utilisateur doit accepter.",
            json!({ "chemin": texte("Chemin relatif au dossier du Linux") }),
            &["chemin"],
        ));
    }
    match outils {
        Value::Array(liste) => liste,
        _ => Vec::new(),
    }
}

fn argument<'a>(arguments: &'a Value, cle: &str) -> Result<&'a str, String> {
    arguments
        .get(cle)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("argument « {cle} » manquant"))
}

/// Le texte d'un fichier ; un fichier binaire ou trop gros est refusé.
fn lire_texte(fichier: &Path) -> Result<String, String> {
    let mut octets = Vec::new();
    fs::File::open(fichier)
        .and_then(|f| f.take(OCTETS_ECRITS_MAX as u64 + 1).read_to_end(&mut octets))
        .map_err(|e| format!("lecture impossible : {e}"))?;
    if octets.len() > OCTETS_ECRITS_MAX {
        return Err("fichier trop gros".to_owned());
    }
    if octets.contains(&0) {
        return Err("ce n'est pas un fichier texte".to_owned());
    }
    String::from_utf8(octets).map_err(|_| "ce fichier n'est pas en UTF-8".to_owned())
}

fn lister(travail: &Travail, nom: &str) -> Result<String, String> {
    let dossier = travail.resoudre(nom)?;
    let mut entrees: Vec<String> = fs::read_dir(&dossier)
        .map_err(|e| format!("lecture impossible : {e}"))?
        .flatten()
        .map(|e| {
            let nom = e.file_name().to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                format!("{nom}/")
            } else {
                let taille = e.metadata().map(|m| m.len()).unwrap_or(0);
                format!("{nom} ({taille} octets)")
            }
        })
        .collect();
    entrees.sort();
    let total = entrees.len();
    entrees.truncate(ENTREES_MAX);
    if total > ENTREES_MAX {
        entrees.push(format!("… et {} autres", total - ENTREES_MAX));
    }
    if entrees.is_empty() {
        return Ok("(dossier vide)".to_owned());
    }
    Ok(entrees.join("\n"))
}

fn lire(travail: &Travail, nom: &str, debut: u64) -> Result<String, String> {
    let texte = lire_texte(&travail.resoudre(nom)?)?;
    let debut = usize::try_from(debut.max(1)).unwrap_or(1);
    let total = texte.lines().count();
    let mut sortie = String::new();
    let mut fin = debut - 1;
    for ligne in texte
        .trim_start_matches(BOM)
        .lines()
        .skip(debut - 1)
        .take(LIGNES_PAR_LECTURE)
    {
        if sortie.len() as u64 + ligne.len() as u64 > OCTETS_LUS_MAX {
            break;
        }
        sortie.push_str(ligne);
        sortie.push('\n');
        fin += 1;
    }
    if fin < total {
        sortie.push_str(&format!(
            "[lignes {debut} à {fin} sur {total} : relis à partir de {} pour la suite]",
            fin + 1
        ));
    }
    Ok(sortie)
}

fn chercher(travail: &Travail, texte: &str, nom: &str) -> Result<String, String> {
    let cherche = texte.to_lowercase();
    if cherche.is_empty() {
        return Err("texte vide".to_owned());
    }
    let mut trouvailles = Vec::new();
    let mut a_voir = vec![(travail.resoudre(nom)?, 0)];
    while let Some((courant, profondeur)) = a_voir.pop() {
        for entree in fs::read_dir(&courant).into_iter().flatten().flatten() {
            let chemin = entree.path();
            let Ok(genre) = entree.file_type() else { continue };
            if genre.is_dir() {
                let ignore = entree.file_name().to_str().is_some_and(|n| IGNORES.contains(&n));
                if profondeur < 8 && !ignore {
                    a_voir.push((chemin, profondeur + 1));
                }
                continue;
            }
            if !genre.is_file() || entree.metadata().map_or(true, |m| m.len() > 1_000_000) {
                continue;
            }
            let Ok(contenu) = lire_texte(&chemin) else {
                continue;
            };
            for (numero, ligne) in contenu.lines().enumerate() {
                if ligne.to_lowercase().contains(&cherche) {
                    let extrait: String = ligne.trim().chars().take(200).collect();
                    trouvailles.push(format!("{}:{} : {extrait}", travail.relatif(&chemin), numero + 1));
                    if trouvailles.len() >= TROUVAILLES_MAX {
                        trouvailles.push("… d'autres résultats existent".to_owned());
                        return Ok(trouvailles.join("\n"));
                    }
                }
            }
        }
    }
    if trouvailles.is_empty() {
        return Ok("aucun résultat".to_owned());
    }
    trouvailles.sort();
    Ok(trouvailles.join("\n"))
}

/// Les fins de ligne et le BOM du fichier d'origine sont gardés : le modèle écrit toujours en « \n ».
fn comme_avant(avant: Option<&str>, texte: &str) -> String {
    let mut sortie = texte.trim_start_matches(BOM).replace("\r\n", "\n");
    if avant.is_some_and(|a| a.contains("\r\n")) {
        sortie = sortie.replace('\n', "\r\n");
    }
    if avant.is_some_and(|a| a.starts_with(BOM)) {
        sortie.insert(0, BOM);
    }
    sortie
}

fn preparer_ecriture(
    travail: &Travail,
    nom: &str,
    contenu: impl FnOnce(Option<&str>) -> Result<String, String>,
) -> Result<Action, String> {
    let fichier = travail.resoudre(nom)?;
    if fichier == travail.racine() || fichier.is_dir() {
        return Err("il faut le nom d'un fichier".to_owned());
    }
    if travail.dans_git(&fichier) {
        return Err("écrire dans .git est refusé : sers-toi des outils git".to_owned());
    }
    let avant = if fichier.exists() {
        Some(lire_texte(&fichier)?)
    } else {
        None
    };
    let apres = contenu(avant.as_deref())?;
    if apres.len() > OCTETS_ECRITS_MAX {
        return Err("contenu trop gros".to_owned());
    }
    if avant.as_deref() == Some(apres.as_str()) {
        return Err("ce contenu est déjà celui du fichier".to_owned());
    }
    Ok(Action::Ecriture {
        nom: travail.relatif(&fichier),
        fichier,
        avant,
        apres,
    })
}

/// L'écriture d'un texte rapporté du Linux, avec les fins de ligne du fichier qu'il remplace.
pub fn ecriture(travail: &Travail, nom: &str, contenu: &str) -> Result<Action, String> {
    preparer_ecriture(travail, nom, |avant| Ok(comme_avant(avant, contenu)))
}

/// Prépare l'appel `nom` du modèle avec ses arguments en JSON.
pub fn preparer(travail: &Travail, nom: &str, arguments: &str) -> Result<Action, String> {
    let arguments: Value = if arguments.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?
    };
    let facultatif = |cle: &str| arguments.get(cle).and_then(Value::as_str).unwrap_or_default();
    match nom {
        "lister_dossier" => lister(travail, facultatif("chemin")).map(Action::Reponse),
        "lire_fichier" => {
            let debut = arguments.get("debut").and_then(Value::as_u64).unwrap_or(1);
            lire(travail, argument(&arguments, "chemin")?, debut).map(Action::Reponse)
        }
        "chercher" => {
            chercher(travail, argument(&arguments, "texte")?, facultatif("chemin")).map(Action::Reponse)
        }
        "ecrire_fichier" => {
            let contenu = argument(&arguments, "contenu")?;
            preparer_ecriture(travail, argument(&arguments, "chemin")?, |avant| {
                Ok(comme_avant(avant, contenu))
            })
        }
        "modifier_fichier" => {
            let ancien = argument(&arguments, "ancien")?;
            let nouveau = argument(&arguments, "nouveau")?;
            preparer_ecriture(travail, argument(&arguments, "chemin")?, |avant| {
                let avant =
                    avant.ok_or_else(|| "ce fichier n'existe pas : utilise ecrire_fichier".to_owned())?;
                let simple = avant.trim_start_matches(BOM).replace("\r\n", "\n");
                let ancien = ancien.replace("\r\n", "\n");
                if ancien.is_empty() {
                    return Err("le passage à remplacer est vide".to_owned());
                }
                match simple.matches(&ancien).count() {
                    1 => Ok(comme_avant(Some(avant), &simple.replacen(&ancien, nouveau, 1))),
                    0 => Err("passage introuvable : relis le fichier et recopie-le exactement".to_owned()),
                    n => Err(format!("passage présent {n} fois : donne plus de lignes autour")),
                }
            })
        }
        "executer_commande" => {
            let commande = argument(&arguments, "commande")?;
            super::powershell::verifier(commande)?;
            Ok(Action::Commande(commande.to_owned()))
        }
        "lancer_en_fond" => {
            let commande = argument(&arguments, "commande")?;
            super::powershell::verifier(commande)?;
            Ok(Action::Fond(DemandeFond::Lancer(commande.to_owned())))
        }
        "lire_fond" | "arreter_fond" => {
            let numero = arguments
                .get("numero")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| "il manque « numero »".to_owned())?;
            Ok(Action::Fond(if nom == "lire_fond" {
                DemandeFond::Lire(numero)
            } else {
                DemandeFond::Arreter(numero)
            }))
        }
        "linux_commande" => {
            let commande = argument(&arguments, "commande")?;
            super::powershell::verifier(commande)?;
            Ok(Action::Linux {
                commande: commande.to_owned(),
                reseau: arguments.get("reseau").and_then(Value::as_bool).unwrap_or(false),
            })
        }
        "linux_deposer" => {
            let fichier = travail.resoudre(argument(&arguments, "chemin")?)?;
            Ok(Action::Deposer {
                contenu: lire_texte(&fichier)?.into_bytes(),
                nom: travail.relatif(&fichier),
            })
        }
        "linux_rapporter" => {
            let fichier = travail.resoudre(argument(&arguments, "chemin")?)?;
            Ok(Action::Rapporter {
                nom: travail.relatif(&fichier),
            })
        }
        "noter_plan" => {
            let etapes: Vec<Etape> =
                serde_json::from_value(arguments.get("etapes").cloned().unwrap_or(Value::Null))
                    .map_err(|_| "il faut une liste d'étapes".to_owned())?;
            Ok(Action::Reponse(format!("Plan noté : {} étape(s).", etapes.len())))
        }
        autre => Err(format!("outil inconnu : {autre}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn travail() -> (tempfile::TempDir, Travail) {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("src")).unwrap();
        fs::write(
            temp.path().join("src").join("a.ps1"),
            "\u{feff}Get-Date\r\nGet-Host\r\n",
        )
        .unwrap();
        let travail = Travail::ouvrir(temp.path(), &[]).unwrap();
        (temp, travail)
    }

    fn reponse(travail: &Travail, nom: &str, arguments: Value) -> String {
        match preparer(travail, nom, &arguments.to_string()) {
            Ok(Action::Reponse(texte)) => texte,
            autre => panic!("{autre:?}"),
        }
    }

    #[test]
    fn lister_lire_et_chercher_rendent_leur_resultat() {
        let (_t, travail) = travail();
        assert_eq!(reponse(&travail, "lister_dossier", json!({})), "src/");
        assert_eq!(
            reponse(&travail, "lire_fichier", json!({ "chemin": "src/a.ps1" })),
            "Get-Date\nGet-Host\n"
        );
        assert_eq!(
            reponse(&travail, "chercher", json!({ "texte": "get-host" })),
            "src/a.ps1:2 : Get-Host"
        );
    }

    #[test]
    fn modifier_garde_les_fins_de_ligne_et_le_bom() {
        let (_t, travail) = travail();
        let appel = json!({ "chemin": "src/a.ps1", "ancien": "Get-Date\nGet-Host", "nouveau": "Get-Date\nGet-Process" });
        match preparer(&travail, "modifier_fichier", &appel.to_string()).unwrap() {
            Action::Ecriture { apres, nom, .. } => {
                assert_eq!(apres, "\u{feff}Get-Date\r\nGet-Process\r\n");
                assert_eq!(nom, "src/a.ps1");
            }
            autre => panic!("{autre:?}"),
        }
    }

    #[test]
    fn un_passage_absent_ou_double_et_un_chemin_dehors_sont_refuses() {
        let (_t, travail) = travail();
        for (nom, appel) in [
            (
                "modifier_fichier",
                json!({ "chemin": "src/a.ps1", "ancien": "rien", "nouveau": "x" }),
            ),
            (
                "modifier_fichier",
                json!({ "chemin": "src/a.ps1", "ancien": "Get-", "nouveau": "x" }),
            ),
            ("ecrire_fichier", json!({ "chemin": "../x", "contenu": "x" })),
            ("lire_fichier", json!({ "chemin": "C:/Windows/win.ini" })),
            ("supprimer", json!({})),
        ] {
            assert!(
                preparer(&travail, nom, &appel.to_string()).is_err(),
                "{nom} {appel}"
            );
        }
    }

    #[test]
    fn un_fichier_binaire_n_est_ni_lu_ni_remplace() {
        let (temp, travail) = travail();
        fs::write(temp.path().join("b.bin"), [1u8, 0, 2]).unwrap();
        let appel = json!({ "chemin": "b.bin", "contenu": "x" }).to_string();
        assert!(preparer(&travail, "lire_fichier", &appel).is_err());
        assert!(preparer(&travail, "ecrire_fichier", &appel).is_err());
    }
}
