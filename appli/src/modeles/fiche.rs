//! La fiche d'un modèle : son seul réglage, de chargement et de réponse. Le catalogue dit ce qui se règle ; rien
//! d'autre ne part au moteur. En sont écartés exprès : le réseau (adresse, port, CORS, page web, tunnel), les clés et
//! certificats, les outils et serveurs MCP du moteur, tout ce qui lit ou écrit un fichier ou télécharge, et ce que
//! l'appli gère elle-même (modèle, contexte, vision, gabarit Jinja nécessaire aux outils).

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

use crate::presets::Preset;

/// Les valeurs choisies, par clé du catalogue. Une clé absente laisse faire.
pub type Valeurs = BTreeMap<String, String>;

/// Ce qu'une valeur a le droit d'être.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "forme", rename_all = "camelCase")]
pub enum Forme {
    Entier {
        min: i64,
        max: i64,
    },
    Decimal {
        min: f64,
        max: f64,
    },
    Choix {
        choix: &'static [&'static str],
    },
    /// « oui » donne l'option, « non » son contraire.
    Bascule {
        non: &'static str,
    },
    /// L'option seule, ou rien.
    Drapeau,
    /// Une courte suite de lettres, chiffres, virgules, points et tirets (noms de cartes, plages de cœurs).
    Liste,
}

/// Un réglage du catalogue. Une clé qui commence par « -- » est une option de `llama-server`, lue au chargement ; les
/// autres partent avec chaque demande.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Reglage {
    pub cle: &'static str,
    pub titre: &'static str,
    pub groupe: &'static str,
    /// Montré d'office ; les autres sont repliés.
    pub essentiel: bool,
    pub aide: &'static str,
    /// Ce qui peut mal tourner.
    pub attention: &'static str,
    /// Ce qui se passe quand le champ reste vide.
    pub vide: &'static str,
    #[serde(flatten)]
    pub forme: Forme,
}

impl Reglage {
    const fn essentiel(mut self) -> Self {
        self.essentiel = true;
        self
    }

    const fn attention(mut self, texte: &'static str) -> Self {
        self.attention = texte;
        self
    }

    const fn vide(mut self, texte: &'static str) -> Self {
        self.vide = texte;
        self
    }

    pub fn au_chargement(&self) -> bool {
        self.cle.starts_with("--")
    }
}

const fn r(
    groupe: &'static str,
    cle: &'static str,
    titre: &'static str,
    forme: Forme,
    aide: &'static str,
) -> Reglage {
    Reglage {
        cle,
        titre,
        groupe,
        essentiel: false,
        aide,
        attention: "",
        vide: "Au choix du moteur",
        forme,
    }
}

const fn entier(min: i64, max: i64) -> Forme {
    Forme::Entier { min, max }
}

const fn decimal(min: f64, max: f64) -> Forme {
    Forme::Decimal { min, max }
}

const fn choix(choix: &'static [&'static str]) -> Forme {
    Forme::Choix { choix }
}

const fn bascule(non: &'static str) -> Forme {
    Forme::Bascule { non }
}

const REPONSES: &str = "Réponses";
const MEMOIRE: &str = "Mémoire et carte graphique";
const VITESSE: &str = "Vitesse et parallélisme";
const REFLEXION: &str = "Réflexion et gabarit";
const ECHANTILLONNAGE: &str = "Échantillonnage avancé";
const ETENDU: &str = "Contexte long";
const VISION: &str = "Vision";
const ANTICIPATION: &str = "Anticipation (décodage spéculatif)";

const CACHES: &[&str] = &["f16", "q8_0", "q4_0", "f32", "bf16", "q4_1", "q5_0", "q5_1"];
const GABARITS: &[&str] = &[
    "chatml",
    "llama2",
    "llama3",
    "llama4",
    "mistral-v1",
    "mistral-v3",
    "mistral-v7",
    "gemma",
    "phi3",
    "phi4",
    "deepseek",
    "deepseek2",
    "deepseek3",
    "command-r",
    "chatglm4",
    "gpt-oss",
    "kimi-k2",
    "zephyr",
    "vicuna",
];
const ANTICIPATIONS: &[&str] = &[
    "none",
    "ngram-mod",
    "ngram-simple",
    "ngram-map-k",
    "ngram-map-k4v",
    "ngram-cache",
];

pub const CATALOGUE: &[Reglage] = &[
    // Réponses
    r(REPONSES, "reflexion", "Réflexion", choix(&["oui", "non"]),
        "Le modèle réfléchit avant de répondre. Oui : meilleur sur les problèmes à étapes, mais plus lent. Non : réponse directe.")
        .essentiel().vide("Le modèle décide"),
    r(REPONSES, "temperature", "Température", decimal(0.0, 2.0),
        "Part de hasard. De 0,2 à 0,7 : faits et code. 1 et plus : idées et récits.")
        .essentiel().attention("Au-dessus de 1, les erreurs et les inventions augmentent nettement."),
    r(REPONSES, "max_tokens", "Longueur maximale (tokens)", entier(16, 131_072),
        "La plus longue réponse possible, réflexion comprise.")
        .essentiel().attention("Trop court : réponses coupées et fichiers de l'agent incomplets."),
    r(REPONSES, "repeat_penalty", "Pénalité de répétition", decimal(0.5, 2.0),
        "Décourage les mots déjà écrits. 1 : aucune.")
        .essentiel().attention("Au-dessus de 1,1, le code et les appels d'outils se dégradent."),
    r(REPONSES, "seed", "Graine", entier(0, 4_294_967_295),
        "Fixée, la même demande redonne la même réponse : pratique pour comparer deux réglages ou traquer une erreur.")
        .essentiel().vide("Au hasard à chaque réponse"),
    r(REPONSES, "top_p", "Top-p", decimal(0.0, 1.0),
        "Ne garde que les mots les plus probables, jusqu'à ce total de probabilité. 1 : désactivé."),
    r(REPONSES, "top_k", "Top-k", entier(0, 1000), "Nombre de mots candidats à chaque pas. 0 : désactivé."),
    r(REPONSES, "min_p", "Min-p", decimal(0.0, 1.0),
        "Écarte les mots beaucoup moins probables que le meilleur. 0 : désactivé."),
    r(REPONSES, "presence_penalty", "Pénalité de présence", decimal(-2.0, 2.0),
        "Pousse à aborder du neuf. 0 : aucune."),
    r(REPONSES, "frequency_penalty", "Pénalité de fréquence", decimal(-2.0, 2.0),
        "Pénalise un mot d'autant plus qu'il revient. 0 : aucune."),
    r(REPONSES, "repeat_last_n", "Portée des pénalités (tokens)", entier(-1, 65_536),
        "Combien de tokens en arrière les pénalités regardent. 0 : aucun, -1 : tout le contexte."),
    // Mémoire et carte graphique
    r(MEMOIRE, "--n-gpu-layers", "Couches sur la carte graphique", entier(0, 999),
        "Plus il y en a sur la carte, plus c'est rapide. Vide : autant qu'il en tient.")
        .essentiel().attention("Forcer plus que la carte ne contient : chargement raté ou débit effondré.")
        .vide("Autant qu'il en tient"),
    r(MEMOIRE, "--n-cpu-moe", "Experts en mémoire vive (modèles MoE)", entier(0, 999),
        "Pour un modèle à experts trop gros pour la carte : les experts de ces premières couches restent en mémoire vive. Plus rapide que d'y laisser des couches entières.")
        .essentiel().vide("Aucun"),
    r(MEMOIRE, "--flash-attn", "Flash Attention", choix(&["on", "off", "auto"]),
        "Calcul de l'attention plus rapide et plus sobre.")
        .essentiel().attention("« off » empêche de compresser le cache V : le chargement échoue."),
    r(MEMOIRE, "--cache-type-k", "Précision du cache K", choix(CACHES),
        "Le cache garde la conversation. q8_0 prend moitié moins de mémoire que f16, pour une perte à peine visible.")
        .essentiel().attention("q4 et q5 : réponses moins fiables sur les longues conversations.").vide("f16"),
    r(MEMOIRE, "--cache-type-v", "Précision du cache V", choix(CACHES),
        "La seconde moitié du cache : même choix que K en général.")
        .essentiel().attention("Autre que f16 : demande la Flash Attention.").vide("f16"),
    r(MEMOIRE, "--fit", "Ajustement automatique", choix(&["on", "off"]),
        "Le moteur ajuste ce que tu n'as pas réglé pour tenir sur la carte.")
        .attention("« off » : un modèle trop gros ne se charge plus.").vide("on"),
    r(MEMOIRE, "--fit-target", "Marge à laisser sur la carte (Mio)", Forme::Liste,
        "Mémoire que l'ajustement automatique laisse libre, pour tes jeux ou ton écran. Une valeur par carte.")
        .vide("1024"),
    r(MEMOIRE, "--cpu-moe", "Tous les experts en mémoire vive", Forme::Drapeau,
        "Comme au-dessus, pour toutes les couches : libère beaucoup de mémoire vidéo.")
        .attention("Nettement plus lent."),
    r(MEMOIRE, "--n-cpu-ffn", "Couches denses en mémoire vive", entier(0, 999),
        "L'équivalent pour un modèle sans experts."),
    r(MEMOIRE, "--moe-cache-mib", "Cache d'experts sur la carte (Mio)", entier(0, 262_144),
        "Garde sur la carte les experts les plus servis quand ils vivent en mémoire vive. 0 : désactivé."),
    r(MEMOIRE, "--moe-cache-cpu-share", "Part des ratés calculée par le processeur", decimal(0.0, 1.0),
        "Une fois ce cache plein, part des experts manquants calculés par le processeur plutôt que renvoyés à la carte."),
    r(MEMOIRE, "--kv-offload", "Cache sur la carte graphique", bascule("--no-kv-offload"),
        "Garder le cache de la conversation en mémoire vidéo.")
        .attention("Non : beaucoup plus lent.").vide("Oui"),
    r(MEMOIRE, "--kv-unified", "Cache partagé entre les emplacements", bascule("--no-kv-unified"),
        "Un seul cache pour toutes les demandes en parallèle : la conversation peut prendre tout le contexte.")
        .attention("Non : le contexte est découpé à parts égales (65 536 sur 4 emplacements = 16 384 chacun)."),
    r(MEMOIRE, "--cache-ram", "Cache de reprise en mémoire vive (Mio)", entier(-1, 262_144),
        "Garde les conversations quittées pour les reprendre sans tout relire. 0 : désactivé, -1 : sans limite.")
        .vide("8192"),
    r(MEMOIRE, "--load-mode", "Lecture du fichier du modèle",
        choix(&["auto", "none", "mmap", "mlock", "mmap+mlock", "dio"]),
        "mmap lit à la demande ; mlock force le modèle à rester en mémoire vive.")
        .attention("mlock bloque de la mémoire : le PC entier peut ramer."),
    r(MEMOIRE, "--lazy-mode", "Tenseurs lus à la demande", choix(&["on", "off", "auto"]),
        "Lit depuis le disque certaines très grosses tables au lieu de les garder en mémoire.").vide("auto"),
    r(MEMOIRE, "--repack", "Réorganiser les poids", bascule("--no-repack"),
        "Prépare les poids pour le processeur : plus rapide hors carte, un peu plus de mémoire.").vide("Oui"),
    r(MEMOIRE, "--op-offload", "Calculs des tenseurs en mémoire vive sur la carte", bascule("--no-op-offload"),
        "La carte aide pour les poids restés en mémoire vive.").vide("Oui"),
    r(MEMOIRE, "--no-host", "Sans tampon intermédiaire", Forme::Drapeau,
        "Permet d'autres tampons que celui du processeur. À n'essayer qu'en cas de manque de mémoire."),
    r(MEMOIRE, "--swa-full", "Cache complet pour l'attention à fenêtre", Forme::Drapeau,
        "Modèles à fenêtre glissante (Gemma, gpt-oss…) : évite de relire le début, au prix de mémoire."),
    r(MEMOIRE, "--split-mode", "Partage entre plusieurs cartes", choix(&["none", "layer", "row", "tensor"]),
        "Utile seulement avec plusieurs cartes graphiques.").attention("« tensor » est expérimental.").vide("layer"),
    r(MEMOIRE, "--tensor-split", "Proportion par carte", Forme::Liste, "Par exemple 3,1 : les trois quarts sur la première."),
    r(MEMOIRE, "--main-gpu", "Carte principale", entier(0, 15), "Son numéro, à partir de 0.").vide("0"),
    r(MEMOIRE, "--device", "Cartes utilisées", Forme::Liste, "Leurs noms (CUDA0, Vulkan1…), ou none pour tout laisser au processeur."),
    r(MEMOIRE, "--check-tensors", "Vérifier les poids au chargement", Forme::Drapeau,
        "Cherche un fichier de modèle abîmé. Chargement plus long."),
    // Vitesse et parallélisme
    r(VITESSE, "--parallel", "Demandes en parallèle", entier(1, 16),
        "Combien de réponses le moteur peut écrire en même temps (agents). Le cache partagé est alors gardé.")
        .essentiel().vide("Automatique (4)"),
    r(VITESSE, "--threads", "Fils du processeur", entier(1, 256),
        "Utile surtout quand une partie du modèle reste en mémoire vive.")
        .essentiel().attention("Plus que de cœurs physiques ralentit souvent.").vide("Automatique"),
    r(VITESSE, "--batch-size", "Taille de lot", entier(32, 8192),
        "Tokens préparés d'un coup à la lecture de la demande.").vide("2048"),
    r(VITESSE, "--ubatch-size", "Taille de lot physique", entier(32, 8192),
        "Tokens calculés d'un coup. Plus grand : lecture plus rapide.")
        .attention("Plus grand : plus de mémoire vidéo.").vide("512"),
    r(VITESSE, "--threads-batch", "Fils pour lire la demande", entier(1, 256), "Par défaut, comme les fils ci-dessus."),
    r(VITESSE, "--cont-batching", "Lots continus", bascule("--no-cont-batching"),
        "Mêle les demandes en parallèle au fil de l'eau.").vide("Oui"),
    r(VITESSE, "--cache-prompt", "Réutiliser la conversation déjà lue", bascule("--no-cache-prompt"),
        "Ne relit pas tout à chaque message.").attention("Non : chaque réponse repart de zéro.").vide("Oui"),
    r(VITESSE, "--cache-reuse", "Réutilisation par morceaux (tokens)", entier(0, 65_536),
        "Taille minimale d'un passage repris après une modification du début. 0 : désactivé.").vide("0"),
    r(VITESSE, "--ctx-checkpoints", "Points de reprise par emplacement", entier(0, 256),
        "Pour les modèles qui ne savent pas revenir en arrière dans leur cache.").vide("32"),
    r(VITESSE, "--checkpoint-min-step", "Écart entre points de reprise (tokens)", entier(0, 65_536), "0 : aucun écart imposé.")
        .vide("8192"),
    r(VITESSE, "--sleep-idle-seconds", "Mise en veille après (secondes)", entier(-1, 86_400),
        "Libère la mémoire vidéo quand tu ne parles plus au modèle ; la demande suivante le recharge. -1 : jamais.")
        .vide("Jamais"),
    r(VITESSE, "--warmup", "Chauffe au chargement", bascule("--no-warmup"), "Un tour à vide pour que la première réponse soit rapide.")
        .vide("Oui"),
    r(VITESSE, "--prio", "Priorité du moteur", entier(-1, 3),
        "-1 : basse, 0 : normale, 1 : au-dessus de la normale, 2 : haute. Sous 1, la réponse ralentit fort quand un autre programme occupe le processeur.")
        .attention("3 (temps réel) peut figer le PC.").vide(PRIORITE_D_OFFICE),
    r(VITESSE, "--prio-batch", "Priorité à la lecture", entier(0, 3), "La même, pour la lecture de la demande.")
        .attention("3 (temps réel) peut figer le PC.").vide("0"),
    r(VITESSE, "--poll", "Attente active (0 à 100)", entier(0, 100), "0 : le processeur dort entre deux calculs.").vide("50"),
    r(VITESSE, "--cpu-range", "Cœurs réservés", Forme::Liste, "Par exemple 0-7."),
    r(VITESSE, "--cpu-range-batch", "Cœurs réservés à la lecture", Forme::Liste, "Par défaut, les mêmes."),
    r(VITESSE, "--cpu-mask", "Masque de cœurs (hexadécimal)", Forme::Liste, "Autre façon de désigner les cœurs."),
    r(VITESSE, "--cpu-strict", "Placement strict des fils", entier(0, 1), "1 : chaque fil reste sur son cœur.").vide("0"),
    r(VITESSE, "--numa", "Optimisations NUMA", choix(&["distribute", "isolate"]),
        "Pour les machines à plusieurs processeurs. Sans intérêt sur un PC de bureau."),
    // Réflexion et gabarit
    r(REFLEXION, "--reasoning-effort", "Effort de réflexion", choix(&["minimal", "low", "medium", "high", "xhigh", "max"]),
        "Pour les modèles dont le gabarit connaît des niveaux. Sans effet sur les autres.").vide("Celui du modèle"),
    r(REFLEXION, "--reasoning-budget", "Budget de réflexion (tokens)", entier(-1, 131_072),
        "Coupe la réflexion au-delà. -1 : sans limite, 0 : fin immédiate.").vide("Sans limite"),
    r(REFLEXION, "--reasoning-preserve", "Garder les réflexions précédentes", bascule("--no-reasoning-preserve"),
        "Pour les gabarits qui le gèrent : le modèle revoit ses réflexions, au prix de contexte.").vide("Oui"),
    r(REFLEXION, "--reasoning-format", "Séparation de la réflexion", choix(&["none", "deepseek", "deepseek-legacy"]),
        "Comment le moteur isole la réflexion de la réponse.")
        .attention("« none » mélange la réflexion à la réponse.").vide("Automatique"),
    r(REFLEXION, "--chat-template", "Gabarit de conversation imposé", choix(GABARITS),
        "Remplace celui du fichier du modèle, quand il est défectueux.")
        .attention("Un mauvais gabarit donne du charabia et casse les outils de l'agent.").vide("Celui du modèle"),
    // Échantillonnage avancé
    r(ECHANTILLONNAGE, "typical_p", "Typical-p", decimal(0.0, 1.0), "Échantillonnage « typique ». 1 : désactivé."),
    r(ECHANTILLONNAGE, "xtc_probability", "XTC : probabilité", decimal(0.0, 1.0),
        "Écarte parfois les mots les plus probables, pour varier le style. 0 : désactivé.")
        .attention("À réserver à la fiction."),
    r(ECHANTILLONNAGE, "xtc_threshold", "XTC : seuil", decimal(0.0, 1.0), "1 : désactivé."),
    r(ECHANTILLONNAGE, "dry_multiplier", "DRY : force", decimal(0.0, 10.0),
        "Pénalise la répétition de passages entiers. 0 : désactivé."),
    r(ECHANTILLONNAGE, "dry_base", "DRY : base", decimal(0.0, 10.0), "Croissance de la pénalité."),
    r(ECHANTILLONNAGE, "dry_allowed_length", "DRY : longueur tolérée", entier(0, 1000), "Répétition permise sans pénalité."),
    r(ECHANTILLONNAGE, "dry_penalty_last_n", "DRY : portée (tokens)", entier(-1, 65_536), "0 : désactivé, -1 : tout le contexte."),
    r(ECHANTILLONNAGE, "dynatemp_range", "Température dynamique : écart", decimal(0.0, 2.0),
        "Fait varier la température selon l'incertitude. 0 : désactivé."),
    r(ECHANTILLONNAGE, "dynatemp_exponent", "Température dynamique : exposant", decimal(0.0, 10.0), "Forme de cette variation."),
    r(ECHANTILLONNAGE, "mirostat", "Mirostat", entier(0, 2), "0 : désactivé. 1 ou 2 : vise une surprise constante.")
        .attention("Actif, il ignore Top-k, Top-p et Typical-p."),
    r(ECHANTILLONNAGE, "mirostat_tau", "Mirostat : cible", decimal(0.0, 20.0), "Surprise visée."),
    r(ECHANTILLONNAGE, "mirostat_eta", "Mirostat : vitesse d'ajustement", decimal(0.0, 1.0), "Réactivité."),
    // Contexte long
    r(ETENDU, "--context-shift", "Décaler le contexte quand il est plein", bascule("--no-context-shift"),
        "Jette les plus anciens tokens au lieu de s'arrêter.")
        .attention("Le modèle oublie le début sans le dire : source d'inventions.").vide("Non"),
    r(ETENDU, "--keep", "Tokens du début à garder", entier(-1, 131_072), "Avec le décalage. -1 : tous.").vide("0"),
    r(ETENDU, "--rope-scaling", "Étirement du contexte (RoPE)", choix(&["none", "linear", "yarn"]),
        "Dépasser le contexte d'origine du modèle.")
        .attention("Au-delà de ce pour quoi il a été entraîné, la qualité chute.").vide("Celui du modèle"),
    r(ETENDU, "--rope-scale", "Facteur d'étirement", decimal(1.0, 64.0), "2 : contexte doublé."),
    r(ETENDU, "--rope-freq-base", "RoPE : fréquence de base", decimal(1.0, 10_000_000.0), "Réglage d'expert."),
    r(ETENDU, "--rope-freq-scale", "RoPE : échelle de fréquence", decimal(0.001, 10.0), "Réglage d'expert."),
    r(ETENDU, "--yarn-orig-ctx", "YaRN : contexte d'origine", entier(0, 1_048_576), "0 : celui de l'entraînement."),
    r(ETENDU, "--yarn-ext-factor", "YaRN : extrapolation", decimal(-1.0, 10.0), "Réglage d'expert."),
    r(ETENDU, "--yarn-attn-factor", "YaRN : échelle d'attention", decimal(-1.0, 10.0), "Réglage d'expert."),
    r(ETENDU, "--yarn-beta-slow", "YaRN : beta lent", decimal(-1.0, 100.0), "Réglage d'expert."),
    r(ETENDU, "--yarn-beta-fast", "YaRN : beta rapide", decimal(-1.0, 100.0), "Réglage d'expert."),
    // Vision
    r(VISION, "--mmproj-offload", "Vision sur la carte graphique", bascule("--no-mmproj-offload"),
        "Le module qui lit les images.").attention("Non : lecture d'image bien plus lente.").vide("Oui"),
    r(VISION, "--image-min-tokens", "Tokens minimum par image", entier(1, 65_536),
        "Plus : petits détails et texte mieux lus.").vide("Celui du modèle"),
    r(VISION, "--image-max-tokens", "Tokens maximum par image", entier(1, 65_536),
        "Moins : image lue plus vite, avec moins de détail.").vide("Celui du modèle"),
    r(VISION, "--mtmd-batch-max-tokens", "Lot d'images (tokens)", entier(1, 65_536), "Tokens d'image encodés d'un coup.")
        .vide("1024"),
    // Anticipation
    r(ANTICIPATION, "--spec-type", "Méthode", choix(ANTICIPATIONS),
        "Devine la suite à partir du texte déjà présent : accélère quand le modèle recopie (code corrigé, citations). ngram-mod est activé d'office, sans rien à télécharger ; « none » le coupe.")
        .essentiel().vide(DEVINETTE_D_OFFICE),
    r(ANTICIPATION, "--spec-ngram-mod-n-min", "ngram-mod : minimum", entier(0, 1024), "Tokens devinés au moins.").vide("48"),
    r(ANTICIPATION, "--spec-ngram-mod-n-max", "ngram-mod : maximum", entier(0, 1024), "Tokens devinés au plus.").vide("64"),
    r(ANTICIPATION, "--spec-ngram-mod-n-match", "ngram-mod : longueur cherchée", entier(1, 1024), "Passage à reconnaître.")
        .vide("24"),
];

pub fn reglage(cle: &str) -> Option<&'static Reglage> {
    CATALOGUE.iter().find(|r| r.cle == cle)
}

const LISTE_MAX: usize = 100;

/// La valeur remise au propre, ou ce qui ne va pas.
fn propre(reglage: &Reglage, valeur: &str) -> Result<String, String> {
    let refus = |attendu: String| format!("{} : {attendu}", reglage.titre);
    let valeur = valeur.trim();
    match reglage.forme {
        Forme::Entier { min, max } => valeur
            .parse::<i64>()
            .ok()
            .filter(|v| (min..=max).contains(v))
            .map(|v| v.to_string())
            .ok_or_else(|| refus(format!("un nombre entier de {min} à {max}"))),
        Forme::Decimal { min, max } => valeur
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| (min..=max).contains(v))
            .map(|v| v.to_string())
            .ok_or_else(|| refus(format!("un nombre de {min} à {max}"))),
        Forme::Choix { choix } => choix
            .contains(&valeur)
            .then(|| valeur.to_owned())
            .ok_or_else(|| refus("choix inconnu".to_owned())),
        Forme::Bascule { .. } => ["oui", "non"]
            .contains(&valeur)
            .then(|| valeur.to_owned())
            .ok_or_else(|| refus("oui ou non".to_owned())),
        Forme::Drapeau => (valeur == "oui")
            .then(|| valeur.to_owned())
            .ok_or_else(|| refus("oui, ou rien".to_owned())),
        Forme::Liste => (valeur.len() <= LISTE_MAX
            && valeur.starts_with(|c: char| c.is_ascii_alphanumeric())
            && valeur
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ",.-".contains(c)))
        .then(|| valeur.to_owned())
        .ok_or_else(|| refus("lettres, chiffres, virgules, points et tirets seulement".to_owned())),
    }
}

/// Les valeurs à retenir : un champ vide est oublié, une clé inconnue ou une valeur hors bornes est refusée.
pub fn verifier(valeurs: &Valeurs) -> Result<Valeurs, String> {
    let mut propres = Valeurs::new();
    for (cle, valeur) in valeurs {
        if valeur.trim().is_empty() {
            continue;
        }
        let reglage = reglage(cle).ok_or_else(|| format!("réglage inconnu : {cle}"))?;
        propres.insert(cle.clone(), propre(reglage, valeur)?);
    }
    Ok(propres)
}

/// La priorité donnée au moteur quand la fiche n'en demande pas : un peu au-dessus de la normale.
const PRIORITE_D_OFFICE: &str = "1";

/// La devinette donnée au moteur quand la fiche n'en choisit pas : les n-grammes, qui devinent la suite à partir de ce
/// qui est déjà dans la conversation, sans modèle à télécharger.
const DEVINETTE_D_OFFICE: &str = "ngram-mod";

/// Les arguments de `llama-server`, et les titres des réglages que ce moteur ne connaît pas. `connues` vide : on ne
/// sait pas, tout est donné. Une valeur devenue invalide (fichier retouché) est passée sous silence.
pub fn arguments(valeurs: &Valeurs, connues: &HashSet<String>) -> (Vec<String>, Vec<&'static str>) {
    let (mut arguments, mut ignores) = (Vec::new(), Vec::new());
    for reglage in CATALOGUE.iter().filter(|r| r.au_chargement()) {
        let Some(valeur) = valeurs.get(reglage.cle).and_then(|v| propre(reglage, v).ok()) else {
            continue;
        };
        let option = match reglage.forme {
            Forme::Bascule { non } if valeur == "non" => non,
            _ => reglage.cle,
        };
        if !connues.is_empty() && !connues.contains(option) {
            ignores.push(reglage.titre);
            continue;
        }
        arguments.push(option.to_owned());
        if !matches!(reglage.forme, Forme::Bascule { .. } | Forme::Drapeau) {
            arguments.push(valeur);
        }
    }
    // Un nombre d'emplacements choisi découperait le contexte entre eux : le cache partagé reste, sauf avis contraire.
    if valeurs.contains_key("--parallel") && !valeurs.contains_key("--kv-unified") {
        arguments.push("--kv-unified".to_owned());
    }
    // Sans priorité demandée, un moteur dont une partie tourne sur le processeur s'effondre dès qu'un autre programme
    // l'occupe (mesuré : de 7,7 à 0,3 jeton par seconde). Seulement si le moteur annonce l'option.
    if !valeurs.contains_key("--prio") && connues.contains("--prio") {
        arguments.extend(["--prio", PRIORITE_D_OFFICE].map(str::to_owned));
    }
    // Récrire un fichier passe de 53 à 190 jetons par seconde sur un modèle de 20 Go, sans rien coûter ailleurs
    // (issue 162). Seulement si le moteur annonce cette méthode ; la fiche peut choisir « none ».
    if !valeurs.contains_key("--spec-type")
        && connues.contains("--spec-type")
        && connues.contains("--spec-ngram-mod-n-match")
    {
        arguments.extend(["--spec-type", DEVINETTE_D_OFFICE].map(str::to_owned));
    }
    (arguments, ignores)
}

/// Les mêmes arguments sans la méthode de devinette, pour un modèle qui ne se charge pas avec elle.
pub fn sans_devinette(arguments: &[String]) -> Vec<String> {
    let mut suite = arguments.iter();
    let mut garde = Vec::new();
    while let Some(argument) = suite.next() {
        if argument == "--spec-type" {
            suite.next();
        } else {
            garde.push(argument.clone());
        }
    }
    garde
}

/// Les options citées dans l'aide d'un moteur.
pub fn options_de_l_aide(aide: &str) -> HashSet<String> {
    aide.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|mot| mot.starts_with("--") && mot.len() > 2)
        .map(str::to_owned)
        .collect()
}

/// La façon de répondre d'un modèle : `base`, avec ce que sa fiche remplace.
pub fn reponses(mut base: Preset, valeurs: &Valeurs) -> Preset {
    for reglage in CATALOGUE.iter().filter(|r| !r.au_chargement()) {
        let Some(valeur) = valeurs.get(reglage.cle).and_then(|v| propre(reglage, v).ok()) else {
            continue;
        };
        let entier = || valeur.parse::<u32>().ok();
        let decimal = || valeur.parse::<f64>().ok();
        match reglage.cle {
            "reflexion" => base.reflexion = Some(valeur == "oui"),
            "temperature" => base.temperature = decimal().unwrap_or(base.temperature),
            "top_p" => base.top_p = decimal().unwrap_or(base.top_p),
            "min_p" => base.min_p = decimal().unwrap_or(base.min_p),
            "presence_penalty" => base.presence_penalty = decimal().unwrap_or(base.presence_penalty),
            "repeat_penalty" => base.repeat_penalty = decimal().unwrap_or(base.repeat_penalty),
            "top_k" => base.top_k = entier().unwrap_or(base.top_k),
            "max_tokens" => base.max_tokens = entier().unwrap_or(base.max_tokens),
            "seed" => base.graine = entier(),
            cle => {
                let nombre = match reglage.forme {
                    Forme::Entier { .. } => valeur.parse::<i64>().ok().map(Number::from),
                    _ => decimal().and_then(Number::from_f64),
                };
                if let Some(nombre) = nombre {
                    base.extras.insert(cle.to_owned(), Value::Number(nombre));
                }
            }
        }
    }
    base
}

/// Les réglages de chargement des versions d'essai, repris dans la fiche.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AncienChargement {
    couches_gpu: Option<u32>,
    experts_en_memoire: Option<u32>,
    flash_attention: Option<bool>,
    cache: Option<String>,
    fils: Option<u32>,
    lot: Option<u32>,
}

impl AncienChargement {
    pub fn valeurs(&self) -> Valeurs {
        let flash = self
            .flash_attention
            .map(|v| if v { "on" } else { "off" }.to_owned());
        [
            ("--n-gpu-layers", self.couches_gpu.map(|v| v.to_string())),
            ("--n-cpu-moe", self.experts_en_memoire.map(|v| v.to_string())),
            ("--flash-attn", flash),
            ("--cache-type-k", self.cache.clone()),
            ("--cache-type-v", self.cache.clone()),
            ("--threads", self.fils.map(|v| v.to_string())),
            ("--batch-size", self.lot.map(|v| v.to_string())),
        ]
        .into_iter()
        .filter_map(|(cle, valeur)| Some((cle.to_owned(), valeur?)))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::Presets;

    fn valeurs(paires: &[(&str, &str)]) -> Valeurs {
        paires
            .iter()
            .map(|(c, v)| ((*c).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn le_catalogue_ne_touche_ni_au_reseau_ni_aux_cles_ni_aux_fichiers() {
        let interdits = [
            "host",
            "port",
            "cors",
            "api-",
            "ssl",
            "ui",
            "webui",
            "rpc",
            "connect",
            "tools",
            "mcp",
            "agent",
            "file",
            "path",
            "dir",
            "url",
            "hf",
            "log",
            "lora",
            "control-vector",
            "model",
            "grammar",
            "json-schema",
            "mmproj-auto",
        ];
        let mut vus = HashSet::new();
        for r in CATALOGUE {
            assert!(vus.insert(r.cle), "{} en double", r.cle);
            let non = match r.forme {
                Forme::Bascule { non } => non,
                _ => "",
            };
            for option in [r.cle, non] {
                // « --no-host » parle du tampon mémoire du processeur, pas d'une adresse.
                if option == "--no-host" {
                    continue;
                }
                let nom = option.trim_start_matches("--").trim_start_matches("no-");
                let mauvais = interdits.iter().find(|i| {
                    nom == **i
                        || nom.starts_with(&format!("{i}-"))
                        || nom.ends_with(&format!("-{i}"))
                        || (i.ends_with('-') && nom.starts_with(**i))
                });
                assert!(mauvais.is_none(), "{option}");
            }
        }
    }

    #[test]
    fn une_valeur_hors_bornes_ou_inconnue_est_refusee_et_un_champ_vide_oublie() {
        let bonnes = verifier(&valeurs(&[
            ("temperature", "0,4"),
            ("top_k", ""),
            ("--prio", "-1"),
        ]))
        .unwrap();
        assert_eq!(bonnes, valeurs(&[("temperature", "0.4"), ("--prio", "-1")]));
        for mauvaise in [
            ("temperature", "9"),
            ("--host", "0.0.0.0"),
            ("--flash-attn", "peut-etre"),
            ("--device", "--api-key x"),
            ("--tensor-split", "-1"),
            ("--no-host", "non"),
        ] {
            assert!(verifier(&valeurs(&[mauvaise])).is_err(), "{mauvaise:?}");
        }
    }

    #[test]
    fn les_arguments_suivent_la_fiche_et_le_moteur() {
        let fiche = valeurs(&[
            ("--n-gpu-layers", "40"),
            ("--warmup", "non"),
            ("--no-host", "oui"),
            ("--moe-cache-mib", "512"),
            ("temperature", "0.2"),
        ]);
        let connues = options_de_l_aide("-ngl, --n-gpu-layers N   --warmup, --no-warmup  --no-host  bypass");
        let (arguments_, ignores) = arguments(&fiche, &connues);
        assert_eq!(arguments_.join(" "), "--n-gpu-layers 40 --no-host --no-warmup");
        assert_eq!(ignores, ["Cache d'experts sur la carte (Mio)"]);
    }

    #[test]
    fn le_moteur_passe_au_dessus_de_la_normale_sauf_choix_contraire() {
        let connues = options_de_l_aide("--prio N");
        let (a, _) = arguments(&valeurs(&[]), &connues);
        assert_eq!(a.join(" "), "--prio 1");
        let (a, _) = arguments(&valeurs(&[("--prio", "0")]), &connues);
        assert_eq!(a.join(" "), "--prio 0");
        // Un moteur qui n'annonce pas l'option refuserait de démarrer.
        let (a, ignores) = arguments(&valeurs(&[]), &options_de_l_aide("--model FNAME"));
        assert!(a.is_empty() && ignores.is_empty());
    }

    #[test]
    fn la_devinette_par_n_grammes_est_donnee_d_office_au_moteur_qui_la_connait() {
        let connues = options_de_l_aide("--spec-type T --spec-ngram-mod-n-match N");
        let (a, _) = arguments(&valeurs(&[]), &connues);
        assert_eq!(a.join(" "), "--spec-type ngram-mod");
        // La fiche l'emporte, y compris pour la couper.
        let (a, _) = arguments(&valeurs(&[("--spec-type", "none")]), &connues);
        assert_eq!(a.join(" "), "--spec-type none");
        // Un moteur sans cette méthode, ou dont on ne sait rien, n'en reçoit pas.
        let (a, _) = arguments(&valeurs(&[]), &options_de_l_aide("--spec-type T"));
        assert!(a.is_empty());
        let (a, _) = arguments(&valeurs(&[]), &HashSet::new());
        assert!(a.is_empty());
    }

    #[test]
    fn retirer_la_devinette_laisse_le_reste() {
        let avec = ["--prio", "1", "--spec-type", "ngram-mod", "--no-warmup"].map(str::to_owned);
        assert_eq!(sans_devinette(&avec).join(" "), "--prio 1 --no-warmup");
    }

    #[test]
    fn choisir_les_emplacements_garde_le_cache_partage() {
        let (a, _) = arguments(&valeurs(&[("--parallel", "3")]), &HashSet::new());
        assert_eq!(a.join(" "), "--parallel 3 --kv-unified");
        let (a, _) = arguments(
            &valeurs(&[("--parallel", "3"), ("--kv-unified", "non")]),
            &HashSet::new(),
        );
        assert!(!a.contains(&"--kv-unified".to_owned()));
    }

    #[test]
    fn la_fiche_remplace_la_facon_de_repondre_de_base() {
        let base = Presets::default().presets.remove(0);
        let p = reponses(
            base.clone(),
            &valeurs(&[
                ("reflexion", "non"),
                ("temperature", "0.1"),
                ("mirostat", "2"),
                ("dry_base", "1.5"),
            ]),
        );
        assert_eq!(
            (p.reflexion, p.temperature, p.top_p),
            (Some(false), 0.1, base.top_p)
        );
        assert_eq!(p.extras["mirostat"], 2);
        assert_eq!(p.extras["dry_base"], 1.5);
    }

    #[test]
    fn les_anciens_reglages_deviennent_la_fiche() {
        let ancien: AncienChargement =
            serde_json::from_str(r#"{"cache":"q8_0","flashAttention":false,"fils":8}"#).unwrap();
        assert_eq!(
            verifier(&ancien.valeurs()).unwrap(),
            valeurs(&[
                ("--cache-type-k", "q8_0"),
                ("--cache-type-v", "q8_0"),
                ("--flash-attn", "off"),
                ("--threads", "8")
            ])
        );
    }

    /// Les valeurs essayées sur un vrai moteur : les bornes, chaque choix, les deux sens d'une bascule.
    fn essais(r: &Reglage) -> Vec<String> {
        match r.forme {
            Forme::Entier { min, max } => vec![min.to_string(), max.to_string()],
            Forme::Decimal { min, max } => vec![min.to_string(), max.to_string()],
            Forme::Choix { choix } => choix.iter().map(|c| (*c).to_owned()).collect(),
            Forme::Bascule { .. } => vec!["oui".to_owned(), "non".to_owned()],
            Forme::Drapeau => vec!["oui".to_owned()],
            Forme::Liste => vec![
                match r.cle {
                    "--tensor-split" => "3,1",
                    "--device" => "none",
                    "--cpu-mask" => "ff",
                    "--fit-target" => "1024",
                    _ => "0-3",
                }
                .to_owned(),
            ],
        }
    }

    /// Le moteur lit toutes les options avant de chercher le modèle : un fichier absent suffit à les vérifier.
    #[test]
    #[ignore = "demande un moteur installé : ARIA_ESSAI_MOTEUR"]
    fn le_moteur_accepte_chaque_reglage() {
        let moteur = std::path::PathBuf::from(std::env::var("ARIA_ESSAI_MOTEUR").unwrap());
        let connues = crate::chargement::options(&moteur);
        assert!(connues.contains("--ctx-size"), "aide du moteur illisible");
        let tours = CATALOGUE.iter().map(|r| essais(r).len()).max().unwrap();
        for tour in 0..tours {
            let fiche: Valeurs = CATALOGUE
                .iter()
                .filter(|r| r.au_chargement())
                .map(|r| {
                    let e = essais(r);
                    (r.cle.to_owned(), e[tour.min(e.len() - 1)].clone())
                })
                .collect();
            let (arguments_, ignores) = arguments(&fiche, &connues);
            if tour == 0 {
                println!("non connus de ce moteur : {ignores:?}");
            }
            let temp = tempfile::tempdir().unwrap();
            let journal = temp.path().join("moteur.log");
            let fichier = std::fs::File::create(&journal).unwrap();
            let mut enfant = std::process::Command::new(moteur.join("llama-server.exe"))
                .args(["--model", "inexistant.gguf", "--port", "8799", "--offline"])
                .args(&arguments_)
                .stdout(fichier.try_clone().unwrap())
                .stderr(fichier)
                .spawn()
                .unwrap();
            let debut = std::time::Instant::now();
            while enfant.try_wait().unwrap().is_none() && debut.elapsed().as_secs() < 60 {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            let _ = enfant.kill();
            let _ = enfant.wait();
            let dit = String::from_utf8_lossy(&std::fs::read(&journal).unwrap()).into_owned();
            let refus: Vec<&str> = dit
                .lines()
                .filter(|l| {
                    l.contains("handling argument") || l.contains("invalid argument") || l.contains("error: ")
                })
                .collect();
            assert!(refus.is_empty(), "tour {tour} : {refus:?}");
            assert!(
                dit.contains("inexistant.gguf"),
                "tour {tour} : arrêt avant le modèle
{dit}"
            );
        }
    }
}
