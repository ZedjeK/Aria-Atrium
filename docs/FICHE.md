# Fiche projet : Aria Atrium

Ce que cette appli a de propre. À relire avant toute modification, et à tenir à jour quand l'appli change.

| | |
| --- | --- |
| Nom | Aria Atrium (dépôt et exe : `Aria-Atrium`) |
| Promesse | Tes modèles d'IA en local, et un agent sous ton contrôle. |
| Symbole de la cartouche | Un carrefour : un centre relié à quatre points (`docs/symbole.svg`) |
| Fond animé | Des caps : une aiguille et son arc de cercle apparaissent, pivotent vers un cap, puis s'effacent. Au hasard : place, rayon, cap, couleur (cyan, bleu, orange). De 3 à 6 par défaut, vitesse normale. |
| Stack | Rust, Tauri 2, Svelte 5 (TypeScript) |
| Socle | `v2.23.0` |
| Modules en option | `moteur`, `telechargement`, `carte-graphique`, `fichiers`, `notifications`, `corbeille`. Avec l'agent : `droits` ou son successeur (voir les écarts) |
| Moteurs et modèles | llama.cpp officiel et fork de PrismML (formats PQ2_0 et PTQ1_0), mis à jour au lancement (voir « Mise à jour des moteurs »). Modèles GGUF. Pour la dictée : Parakeet TDT 0.6B v3 (int8) et sherpa-onnx 2.0.4, sur le processeur (voir « Dictée »). Pour la voix premium de la lecture : Ming 3.0 (0,5B) sous PyTorch, sur la carte graphique NVIDIA (voir « Lecture à voix haute ») |
| Droits administrateur | Non en 1.0. Ensuite, sur un plan validé (voir les écarts) |
| Démarrage automatique | Non : l'appli ne sert pas en arrière-plan |
| Installation | Dans `%USERPROFILE%\.Aria-Atrium\programme` (décision 0008) |
| Linux isolé | Distribution WSL « Aria-Atrium » (voir « Linux isolé ») ; demande WSL déjà en place |
| Port local | Aucun pour l'interface. llama-server sur `127.0.0.1:8701`, avec une clé tirée à chaque lancement. Le serveur local, coupé d'office, sur `127.0.0.1:8720` (réglable) quand l'utilisateur le coche : voir « Serveur local » |
| Données de l'utilisateur | `%USERPROFILE%\.Aria-Atrium` : réglages, conversations, fiches des modèles, souvenirs et fiche « Toi » (`souvenirs.json`, `toi.json`, en clair), choix de voix (`voix.json`), choix du serveur local (`passerelle.json`), compétences, agents, artefacts, connecteurs installés, profil du navigateur piloté, disque du Linux isolé. Le dialogue « Désinstaller » les cite (`CONTENU_DES_DONNEES`, `appli/src/main.rs`). Secrètes : les variables des extensions MCP, chiffrées par DPAPI |
| Écritures hors du dossier de données | Raccourci du Bureau (case décochée d'office) ; inscription aux notifications de Windows, à la première notification montrée (`HKCU\Software\Classes\AppUserModelId\Aria.Atrium`, retirée à la désinstallation) ; dossier commun `%USERPROFILE%\.Aria` (dont, pour la dictée, `modeles\voix\` et `moteurs\sherpa-onnx\`, et, pour la voix premium, `modeles\voix\ming-3.0-tts-0.5b\` et `moteurs\ming-tts\`, plus la déclaration de la mémoire vidéo occupée) ; la distribution déclarée dans WSL, sur clic ; les fichiers d'un modèle supprimé, envoyés à la corbeille de Windows après accord (module `corbeille`). Avec l'agent : le dossier attaché à une conversation et ce que font les commandes, avec accord |
| Données reprises d'une ancienne version | Voir « Reprise de la 0.27 » |
| Connexions sortantes | Voir « Connexions sortantes » |
| Composants tiers embarqués | Dans l'exe : polices Space Grotesk et IBM Plex Mono (SIL OFL 1.1), crates Rust et paquets npm. Téléchargés à la demande : llama.cpp et le fork de PrismML (MIT), Parakeet TDT 0.6B v3 (poids de NVIDIA en CC BY 4.0, export int8 par sherpa-onnx), sherpa-onnx (Apache-2.0) et ONNX Runtime (MIT), Ming 3.0 (poids et code en MIT) avec le Python 3.10 embarqué de python.org (licence PSF) et 50 paquets Python dont PyTorch (BSD) et ses bibliothèques CUDA (licence NVIDIA), pour la voix premium ; le code de Ming (MIT) est dans l'exe, runtime CUDA (licence NVIDIA), image Debian et ses paquets (licences libres de Debian), SearXNG (AGPL-3.0) et ses paquets Python |
| Réussite de la 1.0 | À partir du zip : installer, retrouver les conversations de la 0.27, charger un modèle déjà présent et obtenir une réponse en streaming, sans toucher à un fichier ni à une ligne de commande. Joué le 2026-12-22 avec l'exe de l'essai.19, sur le PC de l'auteur (RTX 4080 SUPER) : trois conversations écrites par le code de la 0.27 retrouvées, Gemma 4 26B chargé en 12 s, réponse au fil de l'eau. L'installation à partir du zip est jouée à part, dans Windows Sandbox |
| Prochaine version : objectif | La 1.1.0 : les défauts relevés depuis la 1.0.0, une suppression de modèles sans perte et le socle 2.21.0. La suivante reste à choisir dans `docs/FEUILLE-DE-ROUTE.md` (serveurs MCP distants, PowerShell administrateur sur plan validé) |
| Non-objectifs | Contrôle du PC, modèles dans le cloud. Le Linux isolé et SearXNG sont entrés au plan le 2026-12-07, le navigateur piloté le 2026-12-08 (`docs/FEUILLE-DE-ROUTE.md`) |
| Plateformes | Windows 11 et Windows 10 22H2, x64 |
| Budget | Exe de 25 Mo au plus ; 300 Mo de mémoire au repos sans modèle, WebView2 compris ; ouverture en 2 s au plus. Mesuré le 2026-12-07 : exe 6 Mo, 102 Mo au repos, ouverture 0,6 s au plus. Avec la lecture des PDF (2026-12-15) : exe 11 Mo. Essai.19 : exe 12,4 Mo, 124 Mo au repos (bac), ouverture 0,9 s au plus sur trois lancements (PC de l'auteur, 2026-12-22). Fond animé affiché : environ 25 % d'un cœur ; fenêtre réduite : 0 % |

## Périmètre

Publication : l'agent est livré, condition posée pour que la 0.27 ne propose pas une version qui fait moins qu'elle. La `1.0.0` suit dix-neuf versions d'essai (`1.0.0-essai.1` à `1.0.0-essai.19`, la 17 jamais publiée).

| 1.0 | 1.x | Plus tard | Pas cette fois |
| --- | --- | --- | --- |
| Socle (installation, mises à jour, journal, paramètres, fond animé) | Agent dans un dossier : diff, sauvegarde, annulation, commandes avec accord | Serveurs MCP distants | Contrôle du PC |
| Modèles partagés, llama.cpp et fork de PrismML, mis à jour au lancement | Terminal intégré, onglet Arrière-plan | Persona | |
| Chat en streaming, réglage par modèle, réflexion repliable, Markdown | PowerShell administrateur sur plan validé | Aperçu d'un serveur local | |
| Panneau gauche : conversations classées (épinglées, sections, groupes, recherche, archives) | Compétences au format `SKILL.md` : créer, importer, appliquer | | |
| Panneau droit : onglets Environnement et Plan | Artefacts, isolés du réseau et des fichiers | | |
| Ajouter un modèle GGUF déjà sur le disque | Découvrir (Hugging Face), pièces jointes et vision, optimiser les modèles | | |
| Reprise de la 0.27 | Linux isolé ; recherche web par SearXNG, dans ce Linux | | |
| | Extensions MCP locales, outils GitHub avec `gh`, navigateur piloté | | |

## Souvenirs et voix

Cadrage validé le 2026-12-17. Les fonctions s'écrivent ici à mesure qu'elles sont livrées.

| Version | Contenu | Réussi si |
| --- | --- | --- |
| essai.12 | Fiche « Toi », souvenirs, conversation privée, reprise de la 0.27 | Un fait dit dans une conversation sert dans une nouvelle, et plus jamais une fois supprimé |
| essai.13 | Dictée : un bouton, le texte arrive dans la saisie, relu avant l'envoi | 10 secondes de parole écrites en moins de 2 secondes (cible ; mesuré le 2026-12-18 sur le PC de l'auteur, avec son micro : 12,4 s de parole écrites en 0,33 s, une fois le modèle chargé en 1,6 s) |
| essai.14 | Lecture des réponses : un bouton « Lire » par réponse, lecture phrase par phrase, arrêt d'un clic, avec la voix de Windows (aucun téléchargement) ou la voix premium Ming 3.0, voix UK_Charlotte, installée sur clic pour les cartes NVIDIA | La lecture commence en moins d'une seconde avec la voix de Windows (mesuré le 2026-12-18 : de 47 à 127 ms) ; avec la voix premium, le premier son arrive en 3 s au plus une fois la voix chargée, sans saturation, et sans silence de plus d'une seconde au milieu d'un texte sur une carte qui calcule moins d'une seconde par seconde de parole (cible ; mesuré le 2026-12-19, carte partagée : 0,8 à 1 s de calcul par seconde de parole et environ 0,5 s par demande, 48 caractères soit 3,6 s de parole en 2,8 à 3,0 s ; le premier son dans l'appli reste à relever) |

- **Souvenirs** : le modèle ne retient que ce que l'utilisateur dit, jamais ce qu'il lit dans un fichier ou une page.
  Après une page web ou un fichier, il demande avant de retenir. Jamais de mot de passe, de clé, de carte ni d'IBAN :
  le code les refuse.
- **Voix** : la dictée et la voix de Windows tournent sur le processeur, la carte graphique restant au modèle. La voix
  premium de l'essai.15 prend la carte graphique NVIDIA (environ 3 Go de mémoire vidéo) et le dit. Moteurs et modèles
  téléchargés sur accord, à une source figée, taille et SHA-256 vérifiés.
- **Voix de lecture, choisie à l'oreille le 2026-12-18** : Ming 3.0 (0,5B), voix intégrée UK_Charlotte, 4 pas de calcul
  sans guidage (le réglage à 5 pas avec guidage sature). Ming tourne sous PyTorch, sans version ONNX : composant Python
  à versions et empreintes figées, installé sur clic, relié à l'appli par ses tubes comme le travailleur de la dictée,
  sans port réseau. La voix de Windows est la voix de base et le repli.
- **Écartés pour la lecture** : Piper (moteur GPL, licences des voix françaises disparates), un modèle audio chargé à
  côté du modèle de discussion, Pocket TTS (voix à cloner depuis un enregistrement de référence, français non confirmé
  dans le paquet sherpa-onnx) et Supertonic 3 (non essayé : l'auteur a préféré Ming ; dépôt d'origine archivé le
  2026-09-09).
- **Pas dedans** : personas, conversation mains libres, mot de réveil.
- **Risques** : une page piégée qui fait retenir une consigne (parade : accord et affichage de chaque souvenir) ; une
  dictée trop peu juste sur la voix de l'utilisateur (parade : essai sur son micro avant de livrer l'essai.13, fait le 2026-12-18 : texte juste).

## Dictée

Un bouton « Dicter » dans la saisie ; l'onglet « Voix » des Réglages installe la dictée et la règle. Un clic commence à
écouter, le suivant termine : le texte arrive dans la saisie, à relire avant d'envoyer. Rien n'est envoyé tout seul.

| Pièce | Rôle |
| --- | --- |
| Interface | Capte le micro par WebView2 (`getUserMedia`, 16 kHz, un canal) à l'appui seulement, et le referme à la fin. L'autorisation est celle de Windows (« Confidentialité et sécurité », « Microphone »). Deux minutes au plus. |
| Appli (`voix::commandes`) | Découpe le son aux silences en morceaux de 18 s au plus (`voix::decoupage`), remonte un son très faible, joint les textes. Garde le travailleur tant qu'on dicte, l'arrête après le délai réglé (5 minutes d'office). |
| Travailleur (`Aria-Atrium.exe --voix`) | Le même exe, sans fenêtre, avec un environnement minimal. Charge les DLL de sherpa-onnx par leur chemin absolu (recherche limitée à leur dossier et à System32) et le modèle (de 0,7 Go au chargement à environ 1,3 Go après plusieurs dictées). Ne parle à l'appli que par ses tubes : aucun port réseau. Ne survit pas à l'appli : le tube fermé l'arrête. |

- **Téléchargé sur clic** (voir « Connexions sortantes ») : les quatre fichiers du modèle (640 Mo) à une révision figée de `csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8`, et une archive de 8 Mo de la release 2.0.4 de sherpa-onnx dont on ne tire que trois DLL. Taille et SHA-256 de chaque fichier vérifiés avant usage. Rangés dans le dossier commun, `modeles\voix\parakeet-tdt-0.6b-v3-int8\` et `moteurs\sherpa-onnx\2.0.4\` (décision 0009).
- **Dossier commun** (`voix::modele`, dictée et voix premium) : le verrou n'est jamais tenu pendant un téléchargement. Atrium déclare au registre commun les modèles dont il se sert et les en retire avec eux ; un modèle qui sert à une autre appli, ou un registre illisible, et rien ne s'efface.
- **Une seule version du moteur** : la 2.0.4. La configuration C du reconnaisseur (`voix::c_api`) a la disposition exacte de cette version : reprise des liaisons officielles, contrôlée champ par champ contre `c-api.h`. Une autre version se refuse au chargement.
- **Revérifié à chaque chargement** : le SHA-256 des trois DLL, et la taille et le SHA-256 de tout le modèle sauf du gros encodeur (taille seulement : son empreinte est contrôlée au téléchargement). L'empreinte du téléchargement ne protège pas d'un programme lancé sous le même compte.
- **Licences** : poids de NVIDIA en CC BY 4.0 (attribution dans `LICENCES-TIERS.txt` : nom, lien, « converti en int8 »), export et moteur sherpa-onnx en Apache-2.0, ONNX Runtime en MIT.
- **Ni son ni texte gardés** : le son n'est écrit nulle part ; le journal note seulement la durée du son et celle du calcul.
- **Vitesse** (dans le bac, i7-12700K, 4 fils, voix de synthèse) : 0,35 s pour 8 s de parole et 0,9 s pour 23 s, modèle chargé, sans surcoût au premier appel. Le chargement prend de 2,5 à 5 s : il se fait pendant que la personne parle.
- **Pas dedans** : mains libres, mot de réveil. Le modèle transcrit dans la langue parlée, sans la nommer.
## Lecture à voix haute

Un bouton « Lire » sur chaque réponse du modèle, à côté de « Copier », la dit à voix haute, avec la voix française de Windows ou avec la voix premium Ming si elle est installée ; un second clic l'arrête. L'onglet « Voix » des Réglages règle le bouton, qui lit, la voix et la vitesse, installe ou retire la voix premium, et fait écouter un exemple.

| Pièce | Rôle |
| --- | --- |
| Interface (`lecture.ts`, `lecture.svelte.ts`) | Transforme le Markdown de la réponse en texte à dire (un bloc de code est annoncé, pas lu ; liens, images, émojis et tableaux retirés ou annoncés), le coupe en phrases de 220 caractères au plus, et les envoie une à une à la synthèse vocale de WebView2 (`speechSynthesis`) : la lecture démarre sur la première. Ne retient que les voix françaises installées sur le poste (`localService`) : une voix en ligne enverrait le texte ailleurs. Arrête la lecture à l'arrêt, au changement de conversation et à la fermeture de la page. |
| Appli (`voix::commandes`) | Garde dans `voix.json` le bouton (montré d'office), la vitesse (de 0,5 à 2, 1 d'office), le nom de la voix de Windows (au plus 120 caractères, sans caractère de commande), le moteur (`windows` ou `ming`) et la voix de Ming (une des trois permises). Une seule commande, `regler_lecture`, qui ramène chaque valeur dans ses bornes. |
| Appli (`voix::premium`) | `installation.rs` : vérifie la carte, télécharge (`telechargement` du socle, reprise et SHA-256), extrait les paquets, pose le moteur et le modèle dans le dossier commun, les déclare (`moteurs`, `carte_graphique`). `client.rs` : lance le travailleur, valide chaque réponse (identifiant, taux de 8 à 48 kHz, base64, 60 s de son au plus). `commandes.rs` : `etat_voix_premium`, `installer_voix_premium`, `retirer_voix_premium`, `preparer_voix_premium`, `liberer_voix_premium`, `dire_premium` (texte de 1 000 caractères au plus, voix dans la liste permise). |
| Interface (`voixPremium.ts`, `lecture.svelte.ts`) | Coupe le texte en morceaux : le premier de 40 caractères au plus, pour un premier son rapide, puis, pour chacun des suivants, la taille que permet l'avance du son déjà prêt et la vitesse mesurée de la carte (de 30 à 140 caractères) ; demande le son morceau par morceau, calcule le suivant pendant que le précédent se joue (WebAudio), et arrête en invalidant la lecture en cours. |

- **Voix de Windows : rien à installer.** Aucun téléchargement, aucun droit particulier, aucun processus de plus, aucun port, aucun changement de CSP.
- **Voix premium : installée sur clic**, pour les cartes NVIDIA (pilote 551.61 ou plus, 6 Go de mémoire vidéo au moins, vérifiés avant tout téléchargement). Le bouton « Installer » (environ 5,2 Go) télécharge, à des adresses et des empreintes figées dans l'exe : Python 3.10 embarqué (10 Mo, `python.org`), 50 paquets Python (2,5 Go, `files.pythonhosted.org` et `download.pytorch.org`) et le modèle Ming (2,9 Go, `huggingface.co`, révision figée). Rien ne passe par `pip` : Atrium extrait lui-même les paquets, en refusant tout chemin qui sort du dossier, les fichiers `.pth`, `sitecustomize` et `usercustomize`, les liens symboliques et plus de 8 Gio. Le code de Ming (MIT, 21 fichiers) est dans l'exe ; à chaque chargement, Atrium vérifie que le code posé sur le disque lui est identique.
- **Voix premium : un processus de plus, sans port.** Un Python lancé sans fenêtre, avec un environnement minimal (Hugging Face en mode hors ligne, aucun jeton), qui refuse de tourner en administrateur, relié à l'appli par ses tubes (une ligne de JSON par demande ; le son revient en PCM). Il se charge à la première lecture (de 3 à 6 s, environ 3 Go de mémoire vidéo, déclarés aux autres applis Aria) et se décharge après le délai d'inactivité de l'onglet « Voix ». Un échec au premier morceau fait reprendre la lecture par la voix de Windows, avec un message.
- **Réglage retenu à l'oreille** : voix intégrée UK_Charlotte (aussi UK_George et US_Emma), 4 pas de calcul sans guidage. Mesuré le 2026-12-18 sur la carte de l'auteur, partagée avec une autre appli : de 0,91 à 1,0 s de calcul par seconde de parole.
- **Un seul timbre d'un morceau à l'autre** : redemandée à chaque morceau, la voix intégrée de Ming change de timbre (l'auteur entendait « les trois voix de Ming » dans un long texte ; similarité des empreintes de locuteur entre deux morceaux, mesurée le 2026-12-19 : 0,59 au plus bas, 0,72 en moyenne). Le travailleur fait donc dire une fois à la voix intégrée une phrase de référence, au chargement, la garde en mémoire (latents et empreinte de locuteur, jamais écrits sur le disque), et prend ce clip pour modèle de tous les morceaux : c'est la voie que Ming documente pour garder une voix (tâche de clonage, français). Mesuré le même jour, sur 16 morceaux par voix : 0,69 à 0,80 au plus bas, 0,81 à 0,87 en moyenne, aucun son tronqué, même vitesse. Un morceau dont le son dure moins du tiers de ce que son texte demande est refait avec la voix intégrée seule. Le chargement dure environ 4 s de plus, une fois.
- **Le texte ne sort pas du PC et n'est pas gardé** : ni fichier de son, ni ligne de journal.
- **Sans voix française** : le bouton « Lire » n'est pas montré, et la page « Voix » dit où en ajouter une (« Heure et langue », « Voix »).
- **Vitesse** (dans le bac, Windows Sandbox sans réseau, voix Hortense et Julie) : le premier son arrive de 47 à 127 ms après le clic ; la réponse d'essai dure 22 s à la vitesse 1 et 38 s à 0,5.
- **Pas dedans** : le clonage de voix, la lecture automatique des réponses, la pause, la vitesse pour la voix premium.

## Serveur local

Les autres programmes du PC (Claude Code, les kits d'OpenAI et d'Anthropic, un éditeur, un script) peuvent parler au modèle chargé dans Atrium, par l'API d'OpenAI ou par celle d'Anthropic (« compatible Claude »). Cadrage : issue #206, décidé le 2026-12-19.

- **Coupé d'office.** Une case « Ouvrir le serveur local » dans « Réglages », « Serveur local ». Tant qu'elle n'est pas cochée, rien n'écoute.
- **Boucle locale seulement** : `127.0.0.1`, jamais le réseau local ni Internet, même sur demande. Port d'office 8720, réglable de 1024 à 65535 (pas 8701, celui du moteur). Le port est inscrit au registre `docs/PORTS.md` d'Aria-Modele.
- **Une passerelle devant le moteur**, pas le moteur exposé : `llama-server` (8701) a une clé qui change à chaque chargement et des routes d'administration (`/props`, `/slots`, `/metrics`). La passerelle présente un jeton stable, une liste de routes et des défenses de boucle locale, puis transmet au moteur avec sa clé à lui, que l'utilisateur ne voit jamais.
- **Routes permises** : `GET /v1/models`, `POST /v1/chat/completions`, `POST /v1/completions`, `POST /v1/messages`, `POST /v1/messages/count_tokens`, `GET /health`. Tout le reste : 404 ; un mauvais verbe : 405.
- **Le nom du modèle demandé est ignoré** : toute demande est servie par le modèle chargé, et `/v1/models` le nomme par le nom de son fichier, sans dossier ni extension (le moteur reçoit `--alias`, pour que le chemin du fichier ne sorte pas d'Atrium).
- **Rien n'est gardé** : les demandes de la passerelle n'entrent pas dans les conversations, et le journal ne note que la route (sans sa requête), le code et la durée (`serveur`), jamais le texte.

| Pièce | Rôle |
| --- | --- |
| `passerelle::serveur` | HTTP/1.1 minimal (`std::net` et `httparse`, une demande par connexion, `Connection: close`). Lit l'en-tête (32 Ko au plus) et le corps (32 Mio au plus, `Content-Length` ou découpé), puis transmet au moteur et rend sa réponse octet par octet, sans tampon : un flux SSE arrive mot à mot, et le départ du client ferme la connexion au moteur, qui arrête son calcul. Pas de bibliothèque de serveur HTTP : `tiny_http` regroupe les petits morceaux d'un flux. |
| `passerelle` (module) | Les réglages (`passerelle.json` : case et port), le jeton, et les quatre commandes de l'interface (`etat_passerelle`, `regler_passerelle`, `lire_jeton_passerelle`, `renouveler_jeton_passerelle`). Ouvre la passerelle au lancement si la case était cochée. |
| `commandes::moteur_pret` | Donne à la passerelle le port et la clé du moteur chargé et prêt ; rien si aucun modèle n'est chargé ou si le moteur s'est arrêté. |
| Interface (`ServeurLocal.svelte`) | La case, le port, l'état, le jeton (affiché sur clic, copiable, renouvelable ; rangé de la page quand on la quitte) et les exemples de configuration. |

Défenses, dans l'ordre où une demande les rencontre :

1. Seule la boucle locale est servie, et `Host` doit être `127.0.0.1:port` ou `localhost:port` (anti rebond DNS).
2. Toute demande qui porte un `Origin` est refusée (403) : une page web ne peut pas appeler le PC.
3. Le jeton, `Authorization: Bearer` (OpenAI, Claude Code) ou `x-api-key` (kits d'Anthropic), est comparé en temps constant ; absent ou faux : 401. Tiré par Atrium (`atrium-` et 32 octets), chiffré par DPAPI dans `secrets\`, jamais écrit en clair, montré sur demande, renouvelable : l'ancien est refusé tout de suite.
4. Route hors liste : 404 ; mauvais verbe : 405 ; corps trop gros : 413 ; `Content-Length` absent sur un `POST` : 411.
5. Au plus 4 demandes en même temps (429 au-delà), délais de lecture de 30 s pour ce qui entre.
6. Aucun modèle chargé : 503 avec `Retry-After`. Atrium répond à l'utilisateur : 429 avec `Retry-After` pour les demandes qui créent du travail, la discussion d'Atrium gardant la priorité.
7. Les en-têtes du client (`Cookie`, `Origin`…) ne vont pas au moteur : seuls `Content-Type`, `Accept` et `anthropic-version` passent, avec la clé du moteur. Les en-têtes `Access-Control-*` et `Server` de la réponse du moteur sont retirés.
8. Les erreurs sont au format de l'API visée : celui d'Anthropic sur `/v1/messages…`, celui d'OpenAI ailleurs.
9. Un moteur qui ne connaît pas `/v1/messages` (version trop ancienne) : 501 avec un message qui le dit.

- **Écritures** : `passerelle.json` dans le dossier de données ; le jeton chiffré dans `secrets\`. Aucune autre.
- **Connexions** : aucune sortante. Une entrante, sur `127.0.0.1`, quand la case est cochée.
- **Pas dedans** : l'accès depuis le réseau local ou Internet, plusieurs jetons, des fournisseurs en ligne derrière la passerelle, `/v1/embeddings`, `/v1/files`, l'API Responses d'OpenAI, l'API par lots d'Anthropic, le chargement ou le changement de modèle par l'API, la trace du contenu, des quotas.
- **Limite connue** : un programme lancé sous le même compte peut lire le jeton (DPAPI protège de l'extérieur du compte, pas de l'intérieur) et parler au moteur. Un petit modèle local déçoit souvent avec Claude Code : il lui faut les outils et un long contexte.

## Mise à jour des moteurs

À chaque lancement, Atrium vérifie la dernière version stable des deux moteurs. La première installation attend un
clic (environ 1,5 Go pour les deux) ; ensuite, les mises à jour s'installent d'elles-mêmes. Il faut une carte NVIDIA
(binaires CUDA 12.4).

| | llama.cpp | Fork de PrismML |
| --- | --- | --- |
| Version suivie | La dernière release `vX.Y.Z` ; ses binaires sont ceux de la build `bNNNN` qu'elle nomme (`nightly-tag.txt`). Les builds seules (préversions) sont ignorées | La dernière release `prism-bNNNN-...` |
| Version majeure | Le `X` de la release | Celle de la release stable de llama.cpp sur laquelle sa build est fondée (`0` avant `b12359`, la build de `v1.0.0`) |
| Dossier dans le socle | `X.Y.Z` | `X.NNNN.0` |

- **Versions acceptées** : jusqu'à la version majeure 1. Une majeure au-delà n'est ni téléchargée ni exécutée : un bandeau la signale, et elle attend une version d'Atrium qui l'a validée.
- **Sans bloquer** : l'appli s'ouvre tout de suite ; le téléchargement se fait en arrière-plan, et la nouvelle version sert au prochain chargement d'un modèle, jamais pendant qu'un modèle tourne.
- **Contrôles** : taille et SHA-256 annoncés par GitHub, puis essai (le moteur démarre et répond). S'il échoue, la version précédente reste en place.
- **Retour arrière** : la version précédente est gardée et se remet d'un clic ; elle n'est alors pas réinstallée au lancement suivant.
- **Ménage** : sur demande, les versions plus anciennes que la précédente sont retirées, sauf celles qu'une autre appli Aria utilise.
- **Réglage** : « Mettre à jour les moteurs au lancement », coché d'office ; décoché, Atrium signale la nouvelle version et demande avant d'installer.
- **Hors ligne** : la version en place continue de servir.
- Chaque mise à jour est notée au journal et annoncée avec son numéro.

## Modèles

Les GGUF sont cherchés dans `%USERPROFILE%\.Aria\modeles`, dans l'ancien `models\` de la 0.27, dans le dossier de
LM Studio et dans les dossiers ajoutés (gardés dans `modeles.json`). Lecture seule, sauf « Supprimer » : après la
liste des fichiers et ton accord, tous les morceaux du modèle (et sa vision s'il était le dernier de son dossier) vont à
la Corbeille de Windows, par le module `corbeille` du socle. Ce qu'elle effacerait pour de bon (trop gros, corbeille
pleine ou coupée, clé USB, dossier réseau) est refusé : l'envoi s'arrête là, et l'appli dit ce qui est resté, pourquoi,
et dans quel dossier. Un modèle découpé refusé en route reste dans la liste. Ses réglages sont gardés. Le moteur se lit
dans l'en-tête :
des poids de type 100 et plus ne sont lus que par le fork de PrismML.

Au chargement : `llama-server` sans sa page web, clé passée par l'environnement, répartition carte graphique et
mémoire laissée au moteur sauf réglage de la fiche. Deux réglages sont donnés d'office quand le moteur les annonce :
la priorité au-dessus de la normale, et la devinette par n-grammes (`--spec-type ngram-mod`, sans modèle à télécharger :
mesurée à 53 puis 190 jetons par seconde sur la récriture d'un fichier, sans effet ailleurs). La fiche du modèle coupe la
devinette (« Méthode » : none) ; un moteur qui s'arrête au chargement avec elle est relancé sans elle. Il est rattaché à un job de Windows et s'arrête avec l'appli. Ce qu'il écrit est dans
`cache\moteur.log`.

Le chat : les messages sont dans `conversations\<id>.json`. La réponse arrive par un canal Tauri ; la clé du serveur
ne sort pas du Rust. Les réflexions passées ne sont pas renvoyées au modèle. Le Markdown est découpé puis affiché
comme du texte, sans HTML injecté ni lien cliquable. La façon de répondre vient de la fiche du modèle chargé.

Sous chaque message : copier une question, une réponse ou un bloc de code ; modifier une question ; redemander une
réponse ; « Rembobiner » pour revenir juste avant une question. Le modèle à charger se choisit sous la saisie. Une
autre réponse à la dernière question ne remplace l'ancienne qu'une fois la nouvelle arrivée. Ce qui retire des messages
plus anciens demande un second clic ; régénérer, modifier et rembobiner gardent d'abord une copie de la conversation
dans `sauvegardes\` (cinq au plus par conversation). Les fichiers écrits par l'agent restent, sauf si tu coches
« Défaire aussi les fichiers écrits depuis cette question » (proposée seulement s'il y en a, décochée d'office) : chaque
écriture faite depuis est alors défaite, de la plus récente à la plus ancienne, avec une copie de l'état défait ; un
fichier modifié depuis n'est pas écrasé, il est nommé à l'écran. Ni les commandes PowerShell, ni le Linux isolé, ni ce
qui est hors du dossier de travail ne se défont. Le Journal note les nombres, sans les noms. (L'onglet « Modifs » annule
une écriture à la fois.)

« Exporter » (en-tête de la conversation) écrit le fil en Markdown dans le fichier choisi par « Enregistrer sous » : les
demandes, les réponses, les résumés et les vérifications, dans l'ordre. Il ne contient ni la réflexion du modèle, ni les
arguments et résultats des outils (un appel tient en une ligne, par son nom), ni le contenu des pièces jointes (leur nom
seulement). Un fichier qui existe déjà est copié d'abord dans `sauvegardes\`. Le Journal note l'export, sans titre ni
chemin.

## Découvrir (Hugging Face)

Onglet « Découvrir » de la page « Réglages » : les dépôts GGUF qui répondent aux mots, les plus téléchargés d'abord,
puis les fichiers d'un dépôt avec leur taille et s'ils tiennent sur la carte. Rien ne part avant « Chercher ».

Le téléchargement va dans `%USERPROFILE%\.Aria\modeles\<auteur>\<dépôt>`, pris à un commit précis, taille et SHA-256
vérifiés, repris s'il est coupé. Un fichier du même nom mais différent n'est jamais remplacé ; il faut la place du
fichier plus 2 Go.

**Dépôt à conditions** : l'utilisateur les accepte lui-même sur le site (bouton « Voir les conditions », ouvert dans
son navigateur) et colle un jeton de lecture, vérifié puis chiffré par DPAPI dans `secrets\`. L'interface ne le relit
jamais. Il n'est envoyé qu'à `huggingface.co` : Hugging Face répond par une adresse temporaire, d'où le fichier est pris
sans le jeton, par le téléchargeur du socle.

## Agent

Actif quand une conversation a un dossier de travail, désigné dans la fenêtre « Choisir un dossier » de Windows.
Refusés : un disque entier, le dossier de données, le dossier commun, Windows, Program Files, ProgramData, et tout
dossier qui contient l'un d'eux. Les noms donnés par le modèle sont relatifs ; ce qui sort du dossier, y compris par
une jonction, est refusé.

Outils : lister, lire, chercher (libres) ; écrire, modifier (accord, ou « Toujours ici » jusqu'à la fermeture) ;
noter un plan ; exécuter une commande PowerShell (accord à chaque fois, jamais « Toujours »). La commande passe encodée
(ce qui s'exécute est ce qui est montré ; les caractères invisibles sont refusés), sans profil, dans le dossier de
travail mais sans y être enfermée, arrêtée avec ses processus au bout de cinq minutes ou sur « Arrêter ». Avant chaque écriture, l'état d'avant va dans les sauvegardes ;
annuler ne remet que si le fichier n'a pas changé depuis, et ne supprime rien sans copie. Au plus 25 étapes par
demande.

## Linux isolé

Une Debian dans une distribution WSL « Aria-Atrium » à part, créée sur clic (« Réglages », onglet « Linux isolé ») dans
`%USERPROFILE%\.Aria-Atrium\linux`. L'image est l'officielle de Debian, adresse, taille et SHA-256 fixés dans l'exe.
La préparation (`appli/src/linux/preparer.sh`) coupe le montage des disques de Windows et le lancement de ses
programmes, crée le compte `atrium` sans sudo, puis installe Python et git.

Tout ce que fait l'agent (commandes et copies de fichiers) passe par `appli/src/linux/enfermer.sh` : ses propres
processus et montages, le compte `atrium`, et sont cachés la prise d'interopérabilité (couper `interop` seul la laisse
ouverte à tous), les prises de WSLg (écran, presse-papiers et micro de Windows), le dossier partagé entre
distributions et les dossiers des autres conversations ; `/tmp` est neuf à chaque fois. Sans accord, pas de réseau ;
avec réseau, un accord à chaque fois. Elle est arrêtée avec ses processus au bout de cinq
minutes, sur « Arrêter », et par un délai tenu dans le Linux si l'appli disparaît.

Outils en plus : `linux_commande`, `linux_deposer` (copie un fichier du dossier de travail), `linux_rapporter` (une
écriture comme les autres : différences, accord, annulation). Chaque conversation a son dossier dans le Linux
(`/travail/<id>`). Le dossier personnel de `atrium` (paquets installés par exemple) est commun aux conversations.

À chaque ouverture, les paquets sont mis à jour (réglage coché d'office). Les sources nomment la version installée :
une mise à jour ne change pas de version majeure de Debian. « Retirer » supprime la distribution, après confirmation.

Limite : une distribution WSL partage son noyau avec les autres. C'est une barrière, pas une machine virtuelle étanche.

## Recherche web

SearXNG, installé sur clic dans le Linux isolé (`/opt/searxng`, à root : l'agent ne peut pas le modifier). Le commit
est figé dans l'exe et chaque paquet Python a son empreinte (`appli/src/linux/searxng.txt`) ; une version d'Atrium qui
en valide un autre le réinstalle au lancement. Aucun serveur ni port : chaque recherche est un programme enfermé comme
les autres, avec le réseau, que le dossier personnel de l'agent ne peut pas détourner (`python -I`, `HOME` inexistant).

Outils : `chercher_web` et `lire_page`, proposés même sans dossier de travail (case « Proposer la recherche web au
modèle »). La requête ou l'adresse est montrée avant de partir ; « Toujours ici » vaut pour la conversation jusqu'à la
fermeture. La lecture de page refuse ce PC et le réseau local, à chaque redirection, et rend au plus 8 000 caractères à
la fois.

## Compétences et mémoire du projet

Des instructions au format `SKILL.md`, dans `skills\<nom>\SKILL.md` du dossier de données ; trois sont livrées
(`redaction`, `revue-code`, `script-powershell`), et une des tiennes du même nom les remplace. Page « Compétences » :
créer, importer (le texte est montré avant d'être enregistré), activer, supprimer (avec copie).

Le modèle reçoit la liste des actives (nom et description) et charge celle qui correspond avec `charger_competence`.
Une demande qui commence par « /nom » reçoit ses instructions, sans que le message gardé change.

**Créées par le modèle** : à la demande de l'utilisateur, il en rédige une avec `creer_competence`. La fiche entière
(nom, quand l'utiliser, instructions) est montrée avant d'être enregistrée, à chaque fois : une page ou un fichier piégé
pourrait tenter d'en glisser une. Un nom déjà pris et les caractères invisibles sont refusés ; les agents n'ont pas cet
outil.

Avec un dossier de travail, les 4 000 premiers octets de son `MEMOIRE.md` sont donnés au modèle comme notes du projet,
pas comme des ordres : chaque action reste soumise aux mêmes accords.

## Artefacts

Outil `creer_artefact` : le modèle fabrique une page (500 Ko au plus), sans accord puisqu'elle n'écrit que dans
`artefacts\`. Elle est montrée dans l'onglet « Artefact » et la page « Artefacts » ; la remplacer ou la supprimer garde
une copie.

Les scripts tournent d'office (choix du 2026-12-07). L'isolation :

- cadre `sandbox="allow-scripts"` sans `allow-same-origin` : ni l'appli, ni ses commandes ;
- en tête de chaque fichier, `default-src 'none'` : aucune requête réseau, aucun cadre, aucun envoi de formulaire ;
- la fenêtre n'autorise un cadre qu'à charger le protocole de fichiers, ouvert sur le seul dossier `artefacts\`.

Vérifié le 2026-12-08 avec `docs/sonde-artefact.html` : le cadre voit l'API de Tauri, mais WebView2 ne remet à l'appli
que les messages du document principal, et aucune commande ne s'exécute. À revérifier à chaque montée de Tauri ou du
socle.

La fenêtre gagne pour cela `frame-src asset:` et le protocole de fichiers de Tauri (`protocol-asset`). Ce qui n'est pas
fermé : WebRTC, que ces politiques ne gouvernent pas. La page le retire avant de s'exécuter, mais un script décidé peut
le retrouver.

## Réglages

Page « Réglages » (les « Paramètres » du socle restent à l'appli elle-même).

- **Fiche de chaque modèle** (onglet « Modèles », « Régler ») : son seul réglage, gardé dans `modeles.json`. Le contexte,
  la façon de répondre et les options de `llama-server`, chacune commentée ; un champ vide laisse faire. Les réponses la
  suivent dès l'enregistrement, le moteur au chargement.
- **Catalogue** (`appli/src/modeles/fiche.rs`) : chaque option a sa forme et ses bornes ; aucun argument libre. Écartés
  exprès : réseau, clés, outils et MCP du moteur, tout ce qui lit ou écrit un fichier ou télécharge, et ce que l'appli
  gère. Les options que le moteur en service n'annonce pas dans son aide sont masquées, et non appliquées. Choisir le
  nombre d'emplacements garde le cache partagé, sans quoi le contexte serait découpé entre eux.
- **Base des réponses** : le preset « d'office » repris de la 0.27, sinon celui livré (température 0,7, 4 096 tokens).
- **Instructions permanentes** (4 000 caractères), données à tout modèle. Une copie est faite avant chaque changement.

Après une mise à jour de moteur, le catalogue se vérifie sur lui :
`ARIA_ESSAI_MOTEUR=<dossier du moteur> cargo test le_moteur_accepte -- --ignored`. Vérifié le 2026-12-08 sur llama.cpp
1.1.1 et le fork PrismML 0.12303.0 (qui ignore `--moe-cache-cpu-share`), et les 22 réglages de réponse sont relus tels
quels par llama.cpp 1.1.1.

Mesuré le 2026-12-08 sur Qwen4-35B-A3B IQ3_XXS et une carte de 16 Go : la carte reste occupée à 14 Go environ de 8 192
à 65 536 tokens de contexte, et la réponse passe d'environ 71 à 64 tokens par seconde. D'où le contexte d'office
d'un modèle jamais réglé : 65 536, borné à ce que le modèle annonce (non mesuré sur les autres modèles).

## Agents

L'assistant principal travaille avec les droits du dossier, et appelle lui-même (`lancer_agent`) quatre agents figés
dans l'exe (`appli/src/agent/equipe.rs`) :

| Agent | Pour | Outils | Étapes |
| --- | --- | --- | --- |
| `explorateur` | comprendre un projet, trouver où se fait quelque chose | fichiers en lecture | 25 |
| `chercheur` | comparer plusieurs sources du web | web | 25 |
| `relecteur` | relire d'un œil neuf | fichiers en lecture, Linux isolé | 25 |
| `livreur` | publier un changement sur GitHub | fichiers, Linux isolé, git et GitHub | 60 |

- Un agent a son propre fil : il reçoit sa mission, pas la conversation, et ne rend que son rapport. Ce qu'il a fait
  est gardé avec l'appel (2 000 caractères par résultat) et montré replié. Il n'appelle pas d'agent et ne pose pas de
  question.
- Un agent n'est proposé que s'il peut servir : un dossier de travail, la recherche web, ou le droit de livrer.
- Plusieurs agents en lecture appelés dans la même réponse travaillent en même temps, trois au plus. Mesuré le
  2026-12-08 sur trois réponses simultanées : environ 1,7 fois plus vite qu'à la suite. Ils partagent le contexte du
  modèle avec la conversation ; s'il manque, l'agent rend une erreur.

**Droits du dossier de travail**, par conversation, décochés d'office et remis à zéro quand le dossier change :
« Écrire sans demander » (copie et annulation gardées) et « Livrer sur GitHub ». La liste d'outils donnée au modèle et
l'exécution de ses appels lisent la même règle (`appli/src/agent/droits.rs`). Les commandes PowerShell et le réseau du
Linux demandent un accord dans tous les cas.

Une réponse peut demander 25 outils au plus ; les suivants sont ignorés. Réglages communs (`agent.json`) : durée d'une
commande, langue et nombre de résultats de la recherche. Les cartes `agents\<nom>\AGENT.md` des versions d'essai ne
sont plus lues ; les fichiers restent en place.

## Extensions (MCP)

Onglet « Extensions » des Réglages : des serveurs MCP **locaux** (transport stdio) dont les outils s'ajoutent à ceux du
modèle. Les serveurs distants ne sont pas encore pris en charge.

- La configuration « mcpServers » habituelle se colle ; la ligne exacte qui sera lancée est montrée avant l'ajout. Un
  serveur ajouté ainsi arrive éteint. Seul l'utilisateur ajoute un serveur : le modèle n'a aucun outil pour le faire.
- **Catalogue** (`appli/src/mcp/catalogue.rs`) : des connecteurs figés, rangés dans `connecteurs\` du dossier de
  données, ajoutés actifs et supprimés avec leurs fichiers.
  - **GitHub** 2.3.0 (officiel) : une archive, taille et SHA-256 vérifiés, avec le jeton que l'utilisateur a créé. Les
    outils qui doubleraient les garde-fous de l'agent livreur (branches, envois, demandes et fusions) sont éteints.
  - **Blender** 1.0.3 (officiel, Blender Lab) : `uv` 0.13.13 (SHA-256), les sources prises par Git à un commit précis,
    et un environnement Python à part avec des bibliothèques à empreintes (`mcp/blender/bibliotheques.txt`, paquets
    prêts seulement). Demande Git, Python 3.10 à 3.13 et le module « MCP » dans Blender 5.1 ou plus. Les outils qui
    lancent un autre Blender sont éteints. `execute_blender_code` exécute tout Python : il reste sur « Demander ».
    Le serveur écrit ses rendus dans `blender_mcp\` du dossier temporaire de Blender et n'en renvoie que le chemin :
    Atrium lit l'image et la montre au modèle, seulement s'il s'agit d'un PNG ou d'un JPEG rangé directement dans un
    dossier `blender_mcp` sous `%TEMP%` (liens résolus), dans la limite de taille des images. Un dossier temporaire
    réglé ailleurs dans les préférences de Blender laisse le rendu non montré.
  - **Unity** (officiel) : Atrium ne télécharge rien. Il lance l'outil `unity` que Unity Hub 4 installe (ou `winget
    install Unity.CLI`), cherché dans `%LOCALAPPDATA%`, avec `mcp --tools <sélection>` : il parle à l'éditeur ouvert,
    sur `127.0.0.1`, par le paquet Pipeline du projet. Sur 199 outils (environ 34 000 jetons), 52 sont offerts (environ
    8 600) : scène, objets, composants, matériaux, scripts, console, jeu, tests, captures. Les réglages du projet, les
    paquets, les menus, la compilation et la fermeture de l'éditeur ne le sont pas. `script_eval` exécute du C# avec
    les droits de l'utilisateur : il reste sur « Demander ». Demande un compte Unity connecté, une licence active et
    un projet Unity 6 avec Pipeline, ouvert dans l'éditeur ; les conditions et la licence sont acceptées par
    l'utilisateur, jamais par l'appli.
- **Images** : jusqu'à deux images rendues par un outil (10 Mo au plus, reconnues à leurs octets) sont gardées avec la
  conversation et montrées à un modèle qui voit, dans un message à part.
- **À la demande** : au-delà de 8 000 caractères de descriptions, le modèle ne reçoit que la liste des connecteurs et
  charge celui qu'il lui faut avec `charger_connecteur`. Le serveur GitHub entier en pèse environ 50 000.
- Le mode d'emploi qu'un serveur donne en se présentant (`instructions`, 8 000 caractères au plus, caractères de
  contrôle retirés) part au modèle avec ses outils : au chargement du connecteur, ou dans la consigne quand tous les
  outils sont donnés d'office. Il est présenté comme des conseils d'usage, jamais comme des ordres. Un connecteur du
  catalogue y ajoute les conseils d'Atrium, s'il en a.
- La liste est dans `extensions.json` ; les variables (`env`, les jetons) sont chiffrées par DPAPI dans `secrets\`. Les
  arguments restent en clair.
- Protocole : la version 2026-07-28 (sonde `server/discover`), sinon la poignée de main `initialize` des serveurs
  d'avant. Seuls les outils et le mode d'emploi sont lus ; un outil qui demande une saisie en cours de route est
  refusé.
- Par outil : « Demander » (d'office, avec « Toujours ici »), « Toujours », ou « Éteint ». Le modèle les voit sous
  `mcp__<serveur>__<outil>` ; les agents n'y ont pas accès. Un résultat est une donnée, coupée à 20 000 caractères.
- Démarré au premier besoin, gardé tant que l'appli vit, rattaché à son job Windows. Délais : 90 s au démarrage,
  120 s par appel. Sa sortie d'erreur va dans `cache\extension-<nom>.log`.

Vérifié le 2026-12-08 face au SDK Python officiel 2.3.0 (version de juillet) ; Qwen4-35B-A3B a appelé seul le bon
outil et a signalé, sans obéir, un ordre glissé dans le résultat :
`ARIA_ESSAI_MCP='<programme>|<arguments>' cargo test sans_obeir -- --ignored --nocapture`.

## Tes agents

Page « Compétences », onglet « Agents » : un nom, quand l'appeler, ses outils (liste fermée) et sa méthode, dans
`agents\<nom>.md` du dossier de données (douze au plus). L'assistant principal les appelle comme les quatre agents livrés,
qui ne se modifient pas. Un agent n'a jamais plus de droits que la conversation qui l'appelle (`agent/droits.rs`) : en
« Plan d'abord » il ne fait que lire ; il ne livre pas sur GitHub, n'appelle pas d'agent et ne pose pas de question. Un
fichier mal formé est montré avec ce qui ne va pas, et n'est pas proposé au modèle. Modifier ou retirer garde une copie ;
le Journal ne note ni le nom ni la méthode.

## Plusieurs réponses à la fois

Une réponse par conversation, mais plusieurs conversations répondent en même temps (`appli/src/reponses.rs`) : chacune a
son « Arrêter », sa sortie en direct et ses agents ; la liste des conversations marque celles qui répondent. Le moteur en
sert autant que la fiche du modèle le dit (« Demandes en parallèle »), quatre d'office ; au-delà, la suivante attend son
tour, dans l'ordre, et le dit. Les accords restent un à la fois : celui d'une autre conversation attend, et « Arrêter »
le libère. Limites : le contexte du moteur est partagé entre les réponses simultanées, deux longues conversations à la
fois peuvent le dépasser ; le navigateur piloté et le dossier de travail sont communs à toutes, deux agents sur le même
dossier peuvent s'écrire dessus. Décharger ou changer de modèle attend la fin de toutes les réponses.

## Souvenirs

Page « Réglages », onglet « Souvenirs » (`appli/src/souvenirs.rs`) : un interrupteur, la fiche « Toi » (prénom, métier,
goûts, à propos, tutoiement, accord), que seul l'utilisateur remplit, et les souvenirs, à ajouter, corriger ou supprimer.

- **Outils** : `retenir`, `oublier` et `chercher_souvenirs`, au seul assistant principal ; les agents n'en ont pas. En
  « Plan d'abord », il peut chercher, pas écrire.
- **Ce qui part au modèle**, dans sa consigne : la règle, la fiche, et les souvenirs (40 et 6 000 caractères au plus ;
  au-delà, les plus proches de la demande), rangés par numéro pour que le moteur réutilise ce qu'il a déjà lu. Ils sont
  présentés comme des informations, jamais comme des ordres.
- **Accord** : quand la conversation a lu autre chose que l'utilisateur (pièce jointe, outil qui rapporte un fichier, une
  page ou une sortie, outil d'une extension, `MEMOIRE.md` du dossier, vérification), « retenir » et « oublier » attendent un
  clic. Sinon ils se font, affichés dans le fil avec « Annuler ».
- **Refusés par le code**, saisis par le modèle ou à la main : mots de passe suivis de leur valeur, clés et jetons, IBAN,
  numéros de carte. Seules les formes courantes sont reconnues.
- **Privée** : la case d'une conversation retire la fiche, les souvenirs et leurs outils. Elle n'efface pas ce qui a déjà
  été retenu.
- **Limites** : un souvenir supprimé reste dans les conversations où il a été dit et dans les copies (cinq gardées par
  fichier) ; « Rembobiner » ne défait pas un souvenir ; deux faits proches peuvent se fondre en un, ce qui se voit et
  s'annule.

## Plan d'abord

Une case « Plan d'abord » par conversation, à côté du choix du modèle. Allumée, le modèle n'a que la lecture et la
recherche (fichiers, web) : ni écriture, ni commande PowerShell ou Linux, ni artefact, ni extension, ni navigateur, ni
livraison GitHub ; l'agent livreur n'est pas proposé. La règle est celle des droits (`appli/src/agent/droits.rs`), la
même pour la liste des outils et pour l'exécution d'un appel : un appel interdit est refusé même si le modèle l'invente.
Il note son plan (onglet « Plan »), et l'utilisateur répond : « Valider le plan » éteint le mode et envoie l'accord ;
« Refuser » ne change rien, il dit quoi corriger. « Écrire sans demander » ne compte pas tant que le mode est allumé.

## Question, vérification, résumé

- **`poser_question`** : l'agent propose 2 à 4 réponses ; l'utilisateur clique ou tape la sienne.
- **Vérification** : une commande PowerShell par conversation, tapée par l'utilisateur (jamais par le modèle ni lue
  dans le dossier), lancée par l'appli quand une réponse a écrit des fichiers. En échec, la sortie revient au modèle,
  qui a deux corrections. Si une écriture est partie sans que les différences soient vues (écritures libres, « Toujours
  ici »), le dossier est marqué (`non_relus.json`) et la commande demande l'accord, jusqu'à ce qu'il soit donné.
- **Résumé** : au-delà des trois quarts du contexte, le modèle résume ; il ne reçoit plus que ce résumé et la suite. Le
  fil entier reste à l'écran et sur le disque. Le bouton « Résumer maintenant » (onglet « Environnement ») fait le même
  résumé à la demande, avec la même consigne ; refusé sans modèle chargé, sans demande, pendant une réponse ou juste
  après un résumé. En échec, le fil reste entier et l'écran le dit.

## Pièces jointes

Bouton « Joindre » ou glisser-déposer, cinq par demande. Images (PNG, JPEG, GIF, BMP, WebP, reconnues à leurs
premiers octets, 10 Mo au plus) pour un modèle qui a sa vision, et fichiers texte UTF-8 (100 Ko au plus), PDF (20 Mo au plus). Le texte d'un PDF est lu en local
(bibliothèque `pdf_oxide`, sans réseau) et gardé à la place du PDF, page par page ; il a la limite d'un fichier texte. Un
PDF scanné (sans texte), protégé par un mot de passe, abîmé, ou dont la lecture dure plus de 30 secondes est refusé avec
un message qui dit pourquoi ; ses images ne sont pas lues. La lecture tourne sur son propre fil : un PDF piégé peut
occuper de la mémoire jusqu'au délai de 30 secondes, sans arrêter l'appli ; un plantage de la bibliothèque sur un
fichier abîmé est rattrapé et ne passe pas pour un plantage de l'appli. Chaque pièce est copiée dans `conversations\<id>\pieces\` sous un nom choisi par l'appli ; son contenu
est donné au modèle comme une donnée.

Un modèle est chargé : si le texte des pièces (un jeton pour quatre caractères au moins, images non comptées) dépasse les trois
quarts de son contexte, le seuil où l'agent résume tout seul, la jonction est refusée avant toute copie. Le message donne les deux
chiffres et dit quoi faire (fichiers plus courts, ou « Taille du contexte » dans « Mes modèles »). Aucun modèle chargé : pas de
comparaison. Un moteur qui refuse malgré tout une demande trop longue (`exceed_context_size_error`) est dit en français, avec
la même consigne.

## Le modèle choisit seul ses outils

`appli/src/agent/banc.rs` joue des demandes ordinaires, qui ne nomment aucun outil, dans la vraie boucle avec un vrai
modèle, et vérifie que le bon outil est appelé. À rejouer quand une description d'outil, la consigne ou une compétence
livrée change, et à compléter à chaque outil neuf :

```
$env:ARIA_ESSAI_MOTEUR = '<dossier du moteur>'; $env:ARIA_ESSAI_MODELE = '<fichier .gguf>'
cargo test -p aria-appli banc -- --ignored --nocapture
```

Le 2026-12-08, Qwen4-35B-A3B IQ3_XXS : 19 demandes sur 19 (dont l'appel des agents explorateur, chercheur et
relecteur, et une demande simple qui ne doit en appeler aucun) et une image jointe. Le cas de l'explorateur se joue sur
une trentaine de fichiers : sur trois, les lire soi-même est la bonne réponse.

## Outils GitHub

Pour le seul agent `livreur`, quand « Livrer sur GitHub » est coché et que le dossier de travail est la
racine d'un dépôt dont `origin` est sur github.com. Ils passent par le `git` et le `gh` du PC, connectés au compte de
l'utilisateur : `git_etat`, `git_branche`, `git_commit`, `github_pr`, `github_ci` (attend, 10 minutes au plus),
`github_fusionner`.

Ce que l'appli impose, quoi que demande le modèle :

- le seul dépôt du dossier de travail ; jamais de push forcé ; jamais de commit sur la branche par défaut ;
- fusion seulement avec au moins une vérification, toutes réussies, GitHub la disant propre, sur le commit local ;
- après la première version et deux corrections ratées, plus de push ;
- les fichiers nommés un par un ; ni `.env` ni clés ; un secret reconnaissable arrête le commit ;
- un changement sous `.github/` demande l'accord ; dépôt public : adresse d'auteur « noreply » exigée ;
- les « hooks » du dépôt ne s'exécutent pas, et aucun outil de l'agent n'écrit dans `.git`.

Release, tag, suppression, réglages : aucun outil ne les fait.

Essai de bout en bout : `cargo test -p aria-appli le_modele_livre -- --ignored --nocapture` (dépôt jetable). Le
2026-12-08, Qwen4-35B-A3B a fait un changement, appelé le livreur, et celui-ci l'a mené jusqu'à la fusion sur un
dépôt privé.

## Interface

Habillage et formes du socle. Organisation propre à Atrium :

- **Panneau gauche** (256 px, le menu du socle) : les pages (Conversations, Compétences, Artefacts, Réglages), puis la liste des conversations classées, sur toutes les pages ; Journal et Paramètres en bas, sans titre de famille.
- **Centre** : le chat.
- **Panneau droit** à onglets : Environnement, Plan, puis Modifications, Terminal, Arrière-plan, Artefact, Aperçu. Replié sous 1150 px de large, il se pose par-dessus le chat.
- **Barre de titre** sur toute la largeur, au-dessus du chat et du panneau droit.
- **Bouton orange** : « Envoyer » ; il passe au plan administrateur tant qu'un accord est attendu.

La liste des conversations est le contenu que l'appli met dans le menu latéral du socle : elle défile seule, et
choisir ou créer une conversation ouvre la page « Conversations » d'où qu'on soit. Le bouton « Panneau » est en tête de
la conversation. Le panneau droit se pose par-dessus quand la page fait moins de 920 px de large. Les conversations sont
rangées dans `conversations\index.json` du dossier de données.

**Sections** : créées par « + Section » (gardées même vides), renommées ou retirées sans supprimer de conversation ; une
conversation s'y glisse à la souris (par les événements de pointeur : le glisser du navigateur est pris par le dépôt
de fichiers). **Supprimer** demande confirmation, copie la liste et le fil dans les sauvegardes, retire le fil et les
pièces jointes ; restaurer le fil depuis le « Journal » la fait revenir.

**Largeurs** : la page « Conversations » est déclarée pleine au socle : elle prend toute la zone, sans la limite de
1760 px d'une page large. La liste a la largeur fixe du menu ; le panneau droit s'élargit à la souris ou aux flèches, et
un double clic remet la largeur d'origine. Sa largeur est gardée dans le cache de l'interface. La conversation garde au
moins 360 px.

## Terminal

Onglet « Terminal » du panneau droit : un vrai PowerShell (pseudo-console de Windows, xterm.js pour l'affichage), sans
droits d'administrateur, dans le dossier de travail de la conversation ou à défaut le dossier de l'utilisateur. Un par
conversation, avec le profil PowerShell de l'utilisateur ; il continue quand on change d'onglet, et s'arrête avec la
conversation ou l'appli. 200 000 octets d'affichage sont gardés, rien n'est écrit sur le disque. Le modèle n'a aucun
outil pour le lire ni y taper. Ces commandes ne sont ouvertes qu'à la fenêtre principale ; l'isolation des artefacts
(`docs/sonde-artefact.html`) se revérifie à chaque montée de Tauri, car elle protège aussi le terminal.

**Arrière-plan** : `lancer_en_fond` (accord comme toute commande, droit de lancer requis), `lire_fond` et `arreter_fond`
laissent tourner un serveur ou un long traitement : cinq en route au plus par conversation, 20 000 octets de sortie
gardés, onglet « Arrière-plan » avec « Arrêter ». Tout s'arrête avec la conversation ou l'appli ; rien n'est écrit sur
le disque. Pendant une commande ordinaire, sa sortie s'affiche au fil de l'eau sous la réponse (pas encore pour le
Linux isolé).

« PowerShell admin » ouvre une fenêtre à part, après l'invite de Windows : l'appli n'y écrit rien.

La politique de la fenêtre reste stricte (`style-src 'self'`) : les styles que xterm.js fabrique sont recopiés dans des
feuilles construites (`interface/src/lib/styles-construits.ts`). À revérifier à chaque montée de xterm.js.

## Navigateur piloté

Éteint d'office (« Réglages », onglet « Agent »). Une seconde fenêtre de l'appli, avec le moteur WebView2 déjà présent,
un profil à part (`navigateur\`) et **aucun port de débogage** : l'appli la pilote de l'intérieur par le protocole
DevTools. Choisi le 2026-12-08 : Edge n'est pas installé comme navigateur sur le PC de référence.

- **La page n'a aucun droit sur l'appli** : les commandes sont accordées à des fenêtres nommées, dont « navigateur »
  n'est pas ; les adresses en `.localhost` (interface et fichiers de l'appli) sont refusées ; pas de téléchargement ;
  une nouvelle fenêtre s'ouvre dans la même.
- **Réseau local bloqué** : tout passe par un filtre sur `127.0.0.1` (`appli/src/navigateur/proxy.rs`) qui résout les
  noms et ne se connecte qu'à des adresses publiques, plus celles ajoutées par l'utilisateur. WebRTC hors proxy et QUIC
  coupés. Écart au contrat : ce port n'a pas de jeton ; un programme local peut s'en servir, sans rien y gagner de plus
  que les adresses ajoutées.
- **Accords** : ouvrir un site ou y écrire (« Toujours ici » par site et conversation) ; à chaque fois pour un clic qui
  envoie un formulaire ou dont le texte engage (envoyer, payer, supprimer, publier, réserver…), et pour « Entrée ».
- **À l'utilisateur** : les champs secrets (mot de passe, carte, code) ne sont ni lus ni remplis. **Vérification
  humaine** (CAPTCHA) : l'appli la détecte, met la page devant lui et attend « C'est fait » ; tout de suite si elle
  barre la page, au moment d'envoyer si elle est sur un formulaire (passée plus tôt, elle expirerait). Aucun
  contournement. « Je prends la main » : le modèle ne touche et ne lit plus rien.
- Les agents n'y ont pas accès. La page est lue et préparée dans un monde isolé de ses scripts.

Vérifié le 2026-12-08 dans le vrai moteur (`ARIA_ESSAI_NAVIGATEUR=<rapport>` avec la version de débogage et un
`USERPROFILE` temporaire) : commandes de l'appli et fichiers refusés à la page, aucune demande reçue par un serveur
local non permis, mot de passe non lu, clic, saisie, liste et envoi, détection des vérifications.

## Reprise de la 0.27

La 0.27 s'appelait Aria Pilote : elle range tout dans `%USERPROFILE%\.Aria-Pilote`, code compris. Aria Atrium a son
propre dossier, `%USERPROFILE%\.Aria-Atrium` : le nom de l'appli a changé avant la 1.0, et le dossier suit le nom.

- **Repris** : contexte réglé par modèle, dossiers de modèles, modèle par défaut (`config.json`), conversations (`data\conversations\`, texte et réflexion), presets (`data\presets.json`) et celui choisi d'office. Copie avant reprise : le socle copie `data\`, l'appli y ajoute `config.json`.
- **Ranger la 0.27** : les Paramètres proposent de déplacer son programme (`Aria-Pilote.exe`, `python\`, `aria_pilote\`, `tools\`, `services\`, `chromium\`, `requirements.txt`, `.version`) et ses raccourcis du Bureau et du menu Démarrer dans `sauvegardes\ancienne-version-<date>\` d'Atrium, avec accord et la 0.27 fermée. Ses données (`data\`, modèles, `config.json`, moteurs) restent en place. La fenêtre le propose d'elle-même une fois, et le dialogue prévient que la 0.27 ne se lancera plus.
- **Désinstallation** : effacer les données d'Atrium n'efface pas le dossier de la 0.27 ni ses modèles. Le README le dit.
- **Fiche « Toi » et souvenirs** : repris au premier lancement qui sait les lire, tant qu'Atrium n'a pas les siens, depuis une copie gardée dans `sauvegardes\reprise-souvenirs-0.27\`. Les souvenirs liés à un persona et ceux qui ressemblent à un secret ne sont pas repris ; le Journal dit combien.
- **Laissés intacts jusqu'à leur version** : personas, sauvegardes de l'agent, `mcp.json`, compétences et sous-agents.
- **Modèles** : lus là où ils sont. L'onglet « Modèles » des Réglages propose de les ranger dans le dossier commun ; rien ne bouge sans accord, aucun fichier déjà là n'est remplacé, et le dossier est ajouté aux réglages de la 0.27 après une copie de son `config.json`.

## Connexions sortantes

| Destination | Pourquoi | Quand |
| --- | --- | --- |
| `api.github.com` | Chercher une nouvelle version | Au lancement si la case est cochée, ou sur demande |
| `github.com` et son serveur de fichiers | Télécharger la mise à jour | Sur clic |
| `api.github.com` (`ggml-org/llama.cpp`, `PrismML-Eng/llama.cpp`) | Chercher la dernière version des moteurs | À chaque lancement, ou sur demande |
| `github.com` et son serveur de fichiers | Télécharger llama.cpp, le fork de PrismML et leur runtime, taille et SHA-256 vérifiés | Au lancement quand une version acceptée est sortie (réglage coché), ou sur clic |
| `huggingface.co` (API) | Chercher des modèles et lire la liste de leurs fichiers | Sur « Chercher » ou « Voir » |
| `huggingface.co` et ses serveurs de fichiers | Télécharger un modèle, taille et SHA-256 vérifiés | Sur « Télécharger » |
| `huggingface.co` et ses serveurs de fichiers | Télécharger le modèle de dictée : quatre fichiers (640 Mo) d'une révision figée, taille et SHA-256 vérifiés | Sur « Installer », onglet « Voix » |
| `github.com` et son serveur de fichiers | Télécharger sherpa-onnx 2.0.4 : une archive de 8 Mo dont on ne garde que trois DLL, taille et SHA-256 vérifiés | Sur « Installer », onglet « Voix » |
| `www.python.org` | Télécharger Python 3.10 embarqué (10 Mo), taille et SHA-256 vérifiés | Sur « Installer » la voix premium, onglet « Voix » |
| `files.pythonhosted.org` et `download.pytorch.org` | Télécharger 50 paquets Python (2,5 Go, dont PyTorch avec CUDA 12.4), taille et SHA-256 vérifiés | Sur « Installer » la voix premium, onglet « Voix » |
| `huggingface.co` et ses serveurs de fichiers | Télécharger le modèle de la voix premium : 11 fichiers (2,9 Go) d'une révision figée, taille et SHA-256 vérifiés | Sur « Installer » la voix premium, onglet « Voix » |
| `huggingface.co`, avec le jeton de l'utilisateur | Vérifier le jeton, puis l'accès à un dépôt à conditions | Sur « Enregistrer » et « Télécharger » |
| `github.com` et `api.github.com` (par le `git` et le `gh` du PC) | Branches, commits, demandes de fusion, vérifications, fusion | Par l'agent livreur, « Livrer sur GitHub » coché |
| `salsa.debian.org` et son serveur de fichiers | Télécharger l'image Debian du Linux isolé | Sur clic « Installer » |
| `deb.debian.org`, `security.debian.org` (depuis le Linux) | Installer et mettre à jour ses paquets, signés par Debian | À l'installation, puis à chaque ouverture (réglage coché) ou sur clic |
| `github.com` (`searxng/searxng`), `pypi.org` et `files.pythonhosted.org` (depuis le Linux) | Installer SearXNG et ses paquets, versions figées | Sur clic « Installer la recherche », ou au lancement si Atrium en valide une nouvelle |
| Les moteurs de recherche de SearXNG, et les pages lues (depuis le Linux) | Chercher et lire | Après ton accord sur la requête ou l'adresse |
| Ce que l'agent demande (depuis le Linux) | Une commande qui veut Internet | Après ton accord, commande par commande |
| Les sites ouverts dans le navigateur piloté | Agir sur une page à la demande de l'utilisateur | Après accord par site |
| `github.com` et son serveur de fichiers | Télécharger un connecteur du catalogue | Sur « Télécharger et ajouter » |
| `projects.blender.org` (par Git), `github.com` (`uv`), `pypi.org` et ses serveurs de fichiers | Installer le connecteur Blender | Sur « Télécharger et ajouter » |
| `127.0.0.1`, par l'outil d'Unity | Parler à l'éditeur Unity ouvert ; les échanges propres de cet outil avec Unity (compte, `unity analytics`) sont hors du contrôle d'Atrium | À chaque appel accepté |
| `api.github.com`, par le connecteur GitHub et avec son jeton | Ce que les outils du connecteur demandent | À chaque appel accepté |
| Ce que fait chaque extension | Un serveur MCP est un programme à part : il se connecte où il veut | Quand tu l'as activé ; chaque appel d'outil selon son réglage |

Chaque nouvelle destination s'écrit ici avant son code.

## Écarts au contrat

### PowerShell administrateur sur plan validé (1.x)

Le contrat prévoit une élévation pour une opération déclarée dans le code. Atrium veut en plus exécuter un plan proposé par l'agent. Il faut une décision dans Aria-Modele avant le code.

Conditions :

- Le plan est affiché en entier (commandes, effet, retour arrière), validé dans l'appli, puis à l'invite UAC. Un plan, une élévation ; le processus se termine ensuite.
- Ce qui s'exécute est exactement ce qui a été validé : aucun fichier modifiable sans droits ne peut le changer. Le module `droits` actuel passe ses demandes par des fichiers de `cache\eleve\`, modifiables sans droits : il ne peut pas porter un plan tel quel.
- PowerShell vient de `System32`, sans profil ni modules du dossier de l'utilisateur.
- Le processus élevé n'écrit rien dans un dossier modifiable sans droits, et sa sortie est lue comme une donnée.
- Chaque essai est noté au journal.
- Un bouton « PowerShell admin » ouvre par ailleurs une fenêtre à part pour l'utilisateur ; l'agent n'y écrit jamais.
- Revue de sécurité avant la première version d'essai qui l'embarque.

### Moteurs mis à jour sans clic

Le contrat veut une source épinglée, et la décision 0009 propose les mises à jour de moteur. Atrium les installe au lancement, avec un accord donné une fois par un réglage. La source (les deux dépôts) est fixée dans l'exe, mais l'empreinte est celle que GitHub annonce : elle prouve que le téléchargement est intact, pas que la release est saine. Le README le dit dans « Limites à connaître ».

### La voix premium a besoin de Visual C++ et d'une carte NVIDIA

PyTorch a besoin du même runtime Visual C++ que les moteurs de discussion. Il manque sur un Windows neuf : l'essai de chargement échoue alors, et l'onglet « Voix » le dit sans rien installer. Le bouton « Installer » reste désactivé quand la carte ou le pilote ne conviennent pas. Un PC sans carte NVIDIA garde la voix de Windows. Le chargement du moteur n'a été essayé que sur la carte de l'auteur : l'essai de l'installation sur une copie isolée est joué avant la version.

### Le moteur a besoin de Visual C++

Le contrat veut une appli qui ne demande rien à installer. Son exe tient la règle, mais les moteurs llama.cpp qu'elle télécharge ont besoin du runtime Visual C++, présent sur la plupart des PC et absent d'un Windows neuf. Quand il manque, l'appli le dit et donne le lien de Microsoft ; elle n'installe rien.

### Modèles hors du dossier commun

La décision 0009 range les modèles dans `%USERPROFILE%\.Aria`. Atrium lit aussi, sans y écrire, les dossiers que l'utilisateur ajoute (dont celui de LM Studio) et l'ancien dossier `models\` de la 0.27, dans `%USERPROFILE%\.Aria-Pilote`, tant qu'il n'a pas accepté le déplacement.
