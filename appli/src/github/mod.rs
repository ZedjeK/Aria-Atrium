//! Les outils GitHub de l'agent : quelques gestes précis, dont l'appli impose les règles. Le modèle ne tape aucune
//! commande ; il ne touche qu'au dépôt du dossier de travail.
//!
//! Jamais de push forcé, jamais d'écriture sur la branche par défaut, fusion seulement quand toutes les vérifications
//! ont réussi sur le commit lu, arrêt après deux corrections ratées. Les « hooks » du dépôt ne sont pas exécutés.

pub mod regles;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const COURT: Duration = Duration::from_secs(60);
const SORTIE_MAX: u64 = 2 * 1024 * 1024;
/// Après la première version et deux corrections ratées, l'agent rend la main.
const ECHECS_MAX: usize = 3;

/// Les commits dont les vérifications ont échoué, par « dépôt branche », depuis le lancement.
static ECHECS: Mutex<BTreeMap<String, BTreeSet<String>>> = Mutex::new(BTreeMap::new());

/// Le dépôt GitHub du dossier de travail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Depot {
    pub dossier: PathBuf,
    /// « auteur/nom ».
    pub nom: String,
}

/// Ce que les outils attendent de l'appli.
pub trait Garde {
    /// Montre une action qui sort de l'ordinaire et attend la réponse.
    fn accepter(&mut self, quoi: &str) -> bool;
    fn arrete(&self) -> bool;
}

fn programme(relatif: &str, nom: &str) -> PathBuf {
    std::env::var_os("ProgramFiles")
        .map(|p| PathBuf::from(p).join(relatif))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from(nom))
}

/// Lance un programme sans console ni invite, et rend sa sortie ; son message d'erreur s'il échoue.
fn lancer(exe: &Path, arguments: &[&str], dossier: &Path) -> Result<String, String> {
    let mut commande = Command::new(exe);
    commande
        .args(arguments)
        .current_dir(dossier.to_string_lossy().trim_start_matches(r"\\?\"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        commande.creation_flags(0x0800_0000);
    }
    let nom = exe
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut enfant = commande
        .spawn()
        .map_err(|e| format!("{nom} ne démarre pas : {e}"))?;
    crate::chargement::rattacher(&enfant)?;
    let lire = |flux: Option<Box<dyn Read + Send>>| {
        thread::spawn(move || {
            let mut octets = Vec::new();
            if let Some(flux) = flux {
                // Un flux coupé laisse ce qui a été lu.
                let _ = flux.take(SORTIE_MAX).read_to_end(&mut octets);
            }
            String::from_utf8_lossy(&octets).into_owned()
        })
    };
    let sortie = lire(enfant.stdout.take().map(|f| Box::new(f) as Box<dyn Read + Send>));
    let erreurs = lire(enfant.stderr.take().map(|f| Box::new(f) as Box<dyn Read + Send>));
    let limite = Instant::now() + COURT * 3;
    let statut = loop {
        match enfant.try_wait() {
            Ok(Some(statut)) => break Some(statut),
            Ok(None) if Instant::now() < limite => thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = enfant.kill();
                let _ = enfant.wait();
                break None;
            }
        }
    };
    let sortie = sortie.join().unwrap_or_default();
    let erreurs = erreurs.join().unwrap_or_default();
    match statut {
        Some(s) if s.success() => Ok(sortie.trim_end().to_owned()),
        Some(_) => Err(format!("{nom} : {}", format!("{erreurs}{sortie}").trim())),
        None => Err(format!("{nom} : trop long, arrêté")),
    }
}

impl Depot {
    /// Le dépôt dont `dossier` est la racine et dont `origin` est sur github.com.
    pub fn ouvrir(dossier: &Path) -> Result<Self, String> {
        let depot = Self {
            dossier: dossier.to_path_buf(),
            nom: String::new(),
        };
        let racine = depot.git(&["rev-parse", "--show-toplevel"])?;
        let egales = std::fs::canonicalize(&racine)
            .ok()
            .zip(std::fs::canonicalize(dossier).ok())
            .is_some_and(|(a, b)| a == b);
        if !egales {
            return Err("le dossier de travail doit être la racine du dépôt".to_owned());
        }
        let origine = depot.git(&["remote", "get-url", "origin"])?;
        let nom = regles::depot_github(&origine)
            .ok_or_else(|| "« origin » n'est pas un dépôt de github.com".to_owned())?;
        Ok(Self { nom, ..depot })
    }

    fn git(&self, arguments: &[&str]) -> Result<String, String> {
        // Les scripts du dépôt (hooks, surveillance de fichiers) ne s'exécutent pas pour l'agent.
        let mut tous = vec![
            "-c",
            "core.hooksPath=NUL",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.quotepath=false",
        ];
        tous.extend_from_slice(arguments);
        lancer(&programme(r"Git\cmd\git.exe", "git.exe"), &tous, &self.dossier)
    }

    fn api(&self, arguments: &[&str]) -> Result<Value, String> {
        let mut tous = vec!["api"];
        tous.extend_from_slice(arguments);
        let texte = lancer(&programme(r"GitHub CLI\gh.exe", "gh.exe"), &tous, &self.dossier)?;
        if texte.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&texte).map_err(|e| format!("réponse de GitHub illisible : {e}"))
    }

    fn infos(&self) -> Result<Value, String> {
        self.api(&[&format!("repos/{}", self.nom)])
    }

    fn branche(&self) -> Result<String, String> {
        self.git(&["rev-parse", "--abbrev-ref", "HEAD"])
    }

    fn par_defaut(infos: &Value) -> Result<String, String> {
        infos
            .get("default_branch")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| "branche par défaut inconnue".to_owned())
    }

    /// La branche courante, si l'agent a le droit d'y écrire.
    fn branche_de_travail(&self, infos: &Value) -> Result<String, String> {
        let branche = self.branche()?;
        if branche == Self::par_defaut(infos)? || branche == "HEAD" {
            return Err(
                "tu es sur la branche par défaut : crée d'abord une branche avec git_branche".to_owned(),
            );
        }
        Ok(branche)
    }

    /// La demande de fusion ouverte de la branche.
    fn demande(&self, branche: &str) -> Result<Option<Value>, String> {
        let auteur = self.nom.split('/').next().unwrap_or_default();
        let liste = self.api(&[&format!(
            "repos/{}/pulls?state=open&head={auteur}:{branche}",
            self.nom
        )])?;
        Ok(liste.as_array().and_then(|l| l.first()).cloned())
    }

    pub fn etat(&self) -> Result<String, String> {
        let infos = self.infos()?;
        let fichiers = self.git(&["status", "--short"])?;
        let ecarts = self.git(&["diff", "--stat", "HEAD"]).unwrap_or_default();
        Ok(format!(
            "Dépôt {} ({}). Branche : {}. Branche par défaut : {}.\nFichiers modifiés :\n{}\n{ecarts}",
            self.nom,
            if infos.get("private").and_then(Value::as_bool) == Some(true) {
                "privé"
            } else {
                "public"
            },
            self.branche()?,
            Self::par_defaut(&infos)?,
            if fichiers.is_empty() { "aucun" } else { &fichiers },
        ))
    }

    pub fn creer_branche(&self, nom: &str) -> Result<String, String> {
        let infos = self.infos()?;
        let defaut = Self::par_defaut(&infos)?;
        if !regles::branche_valide(nom) || nom == defaut {
            return Err("nom de branche refusé : lettres, chiffres, « - », « _ » et « / »".to_owned());
        }
        self.git(&["fetch", "--quiet", "origin", &defaut])?;
        self.git(&["switch", "-c", nom, "--no-track", &format!("origin/{defaut}")])?;
        Ok(format!("Branche {nom} créée depuis {defaut}."))
    }

    pub fn commiter(
        &self,
        message: &str,
        fichiers: &[String],
        garde: &mut dyn Garde,
    ) -> Result<String, String> {
        let infos = self.infos()?;
        let branche = self.branche_de_travail(&infos)?;
        if message.trim().is_empty() || fichiers.is_empty() {
            return Err("il faut un message et la liste des fichiers".to_owned());
        }
        for fichier in fichiers {
            regles::fichier_commitable(fichier)?;
        }
        let public = infos.get("private").and_then(Value::as_bool) != Some(true);
        let courriel = self.git(&["config", "user.email"]).unwrap_or_default();
        if public && !courriel.ends_with("noreply.github.com") {
            return Err("dépôt public : l'adresse d'auteur de git doit être une adresse noreply".to_owned());
        }
        let mut ajout = vec!["add", "--"];
        ajout.extend(fichiers.iter().map(String::as_str));
        self.git(&ajout)?;
        let prets = self.git(&["diff", "--cached", "--name-only"])?;
        let refuser = |raison: String| -> Result<String, String> {
            // Rien ne reste préparé après un refus.
            let _ = self.git(&["reset", "--quiet"]);
            Err(raison)
        };
        if prets.is_empty() {
            return refuser("rien à commiter dans ces fichiers".to_owned());
        }
        for fichier in prets.lines() {
            if let Err(e) = regles::fichier_commitable(fichier) {
                return refuser(e);
            }
        }
        if let Some(quoi) = regles::secret(&self.git(&["diff", "--cached", "--text", "--unified=0"])?) {
            return refuser(format!(
                "un secret semble être dans ce changement ({quoi}) : rien n'est commité. Préviens l'utilisateur."
            ));
        }
        // La CI exécute ce qui est dans `.github` avec les secrets du dépôt : ça se regarde.
        let sensibles: Vec<&str> = prets.lines().filter(|f| f.starts_with(".github/")).collect();
        if !sensibles.is_empty()
            && !garde.accepter(&format!(
                "Commiter un changement de la CI : {}",
                sensibles.join(", ")
            ))
        {
            return refuser("l'utilisateur a refusé le changement de la CI".to_owned());
        }
        self.git(&["commit", "--quiet", "-m", message.trim()])?;
        Ok(format!(
            "Commit fait sur {branche} : {}",
            prets.replace('\n', ", ")
        ))
    }

    pub fn proposer(&self, titre: &str, description: &str) -> Result<String, String> {
        let infos = self.infos()?;
        let branche = self.branche_de_travail(&infos)?;
        let cle = format!("{} {branche}", self.nom);
        let rates = ECHECS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&cle)
            .map_or(0, BTreeSet::len);
        if rates >= ECHECS_MAX {
            return Err(
                "deux corrections ont échoué : n'insiste pas, explique à l'utilisateur ce qui bloque"
                    .to_owned(),
            );
        }
        // Jamais forcé : un push refusé le reste.
        self.git(&["push", "--quiet", "--set-upstream", "origin", &branche])?;
        if let Some(demande) = self.demande(&branche)? {
            return Ok(format!(
                "Poussé sur la demande de fusion existante : {}",
                adresse(&demande)
            ));
        }
        let titre: String = titre.trim().chars().take(200).collect();
        if titre.is_empty() {
            return Err("il faut un titre".to_owned());
        }
        let demande = self.api(&[
            &format!("repos/{}/pulls", self.nom),
            "-f",
            &format!("title={titre}"),
            "-f",
            &format!("head={branche}"),
            "-f",
            &format!("base={}", Self::par_defaut(&infos)?),
            "-f",
            &format!("body={}", description.trim()),
        ])?;
        Ok(format!("Demande de fusion ouverte : {}", adresse(&demande)))
    }

    /// Les vérifications du commit : (nom, terminée, réussie).
    fn verifications(&self, sha: &str) -> Result<Vec<(String, bool, bool)>, String> {
        let courses = self.api(&[&format!(
            "repos/{}/commits/{sha}/check-runs?per_page=100",
            self.nom
        )])?;
        let statuts = self.api(&[&format!("repos/{}/commits/{sha}/status", self.nom)])?;
        Ok(regles::verifications(&courses, &statuts))
    }

    /// Attend la fin des vérifications de la demande de fusion et dit ce qu'elles donnent.
    pub fn suivre_ci(&self, patience: Duration, garde: &mut dyn Garde) -> Result<String, String> {
        let branche = self.branche()?;
        let demande = self
            .demande(&branche)?
            .ok_or_else(|| "pas de demande de fusion ouverte pour cette branche".to_owned())?;
        let sha = texte(&demande, "/head/sha")?;
        let limite = Instant::now() + patience;
        // GitHub met quelques secondes à lancer les vérifications.
        let au_moins = Instant::now() + Duration::from_secs(40).min(patience);
        loop {
            let toutes = self.verifications(&sha)?;
            let finies = !toutes.is_empty() && toutes.iter().all(|v| v.1);
            if finies || (toutes.is_empty() && Instant::now() >= au_moins) {
                let rate: Vec<&str> = toutes.iter().filter(|v| !v.2).map(|v| v.0.as_str()).collect();
                if toutes.is_empty() {
                    return Ok(
                        "Aucune vérification sur ce dépôt : la fusion automatique ne sera pas faite."
                            .to_owned(),
                    );
                }
                if rate.is_empty() {
                    return Ok(format!("Toutes les vérifications ont réussi ({}).", toutes.len()));
                }
                ECHECS
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .entry(format!("{} {branche}", self.nom))
                    .or_default()
                    .insert(sha);
                return Ok(format!(
                    "Échec : {}. Corrige sur la même branche, ou explique.",
                    rate.join(", ")
                ));
            }
            if garde.arrete() || Instant::now() >= limite {
                return Ok("Les vérifications tournent encore : rappelle github_ci plus tard.".to_owned());
            }
            for _ in 0..20 {
                if garde.arrete() {
                    break;
                }
                thread::sleep(Duration::from_millis(500));
            }
        }
    }

    pub fn fusionner(&self) -> Result<String, String> {
        let infos = self.infos()?;
        let branche = self.branche_de_travail(&infos)?;
        let demande = self
            .demande(&branche)?
            .ok_or_else(|| "pas de demande de fusion ouverte pour cette branche".to_owned())?;
        let numero = demande
            .get("number")
            .and_then(Value::as_u64)
            .ok_or_else(|| "demande de fusion illisible".to_owned())?;
        // Relue seule : la liste ne dit pas si elle est fusionnable.
        let fiche = self.api(&[&format!("repos/{}/pulls/{numero}", self.nom)])?;
        let sha = texte(&fiche, "/head/sha")?;
        let local = self.git(&["rev-parse", "HEAD"])?;
        regles::fusionnable(&fiche, &self.verifications(&sha)?, &local)?;
        let methode = regles::methode(&infos);
        self.api(&[
            "-X",
            "PUT",
            &format!("repos/{}/pulls/{numero}/merge", self.nom),
            "-f",
            &format!("sha={sha}"),
            "-f",
            &format!("merge_method={methode}"),
        ])?;
        let defaut = Self::par_defaut(&infos)?;
        // La fusion est faite ; le ménage local ne doit pas la faire passer pour un échec.
        let menage = self
            .git(&["switch", &defaut])
            .and_then(|_| self.git(&["pull", "--quiet", "--ff-only", "origin", &defaut]))
            .map_or_else(
                |e| format!(" Retour sur {defaut} à faire : {e}"),
                |_| String::new(),
            );
        Ok(format!("Demande n° {numero} fusionnée dans {defaut}.{menage}"))
    }
}

fn texte(valeur: &Value, chemin: &str) -> Result<String, String> {
    valeur
        .pointer(chemin)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "réponse de GitHub incomplète".to_owned())
}

fn adresse(demande: &Value) -> String {
    demande
        .get("html_url")
        .and_then(Value::as_str)
        .unwrap_or("(adresse inconnue)")
        .to_owned()
}

/// Un appel d'outil GitHub du modèle.
pub fn appeler(depot: &Depot, nom: &str, arguments: &str, garde: &mut dyn Garde) -> Result<String, String> {
    let arguments: Value = if arguments.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(arguments).map_err(|e| format!("arguments illisibles : {e}"))?
    };
    let mot = |cle: &str| {
        arguments
            .get(cle)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    match nom {
        "git_etat" => depot.etat(),
        "git_branche" => depot.creer_branche(&mot("nom")),
        "git_commit" => {
            let fichiers: Vec<String> = arguments
                .get("fichiers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            depot.commiter(&mot("message"), &fichiers, garde)
        }
        "github_pr" => depot.proposer(&mot("titre"), &mot("description")),
        "github_ci" => depot.suivre_ci(Duration::from_secs(10 * 60), garde),
        "github_fusionner" => depot.fusionner(),
        _ => Err("outil inconnu".to_owned()),
    }
}
