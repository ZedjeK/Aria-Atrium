# Journal des versions

Un bloc par version, le plus récent en haut. Les notes complètes d'une version
sont dans `docs/releases/`.

## Non publié

### Corrigé

- Avec le Narrateur de Windows, Entrée agit de nouveau après la fermeture d'un dialogue, et Échap, Entrée et Tab ne se
  perdent plus après un bouton actionné par un lecteur d'écran.

## 1.2.0

### Ajouté

- Une page qui ne peut pas s'afficher le dit et propose « Recharger la page ». Le menu et les autres pages marchent
  toujours.
- « Paramètres » : le dossier de tes données montre son chemin et s'ouvre dans l'Explorateur.

### Modifié

- « Désinstaller » cite tout ce que « Supprimer aussi mes données » efface : conversations, souvenirs, fiche « Toi »,
  compétences, agents, artefacts, connecteurs, données du navigateur piloté et disque du Linux isolé, en plus des
  réglages, du journal, des sauvegardes et des secrets.

### Corrigé

- Journal : pendant une mise à jour, l'ancienne et la nouvelle version attendent leur tour pour y écrire. Il faut que
  les deux aient ce correctif : il jouera donc à partir de la mise à jour suivante.

## 1.1.0

### Ajouté

- « Journal », « Sauvegardes » : la copie d'une conversation montre son titre, ou sa première demande.
- Mise à jour de l'appli : le téléchargement montre sa progression et s'annule, jusqu'au remplacement des fichiers.

### Modifié

- Supprimer un modèle : ce que la Corbeille de Windows effacerait pour de bon (trop gros, corbeille pleine ou coupée,
  clé USB, dossier réseau) reste à sa place, et l'appli dit pourquoi.
- Les onglets se parcourent aussi avec les flèches du clavier.

### Corrigé

- Une seule valeur illisible dans les réglages de la voix, du serveur local, de l'agent ou du Linux isolé ne remet plus
  les autres à zéro ; un fichier abîmé est copié dans les sauvegardes avant d'être réécrit.
- Pendant le téléchargement d'un modèle de voix, les autres applis Aria peuvent de nouveau écrire dans le dossier commun.
- « Retirer le modèle » et « Retirer la voix premium » n'effacent plus un modèle dont une autre appli Aria se sert :
  Atrium dit laquelle.
- L'onglet « Serveur local » ne relit plus son état quand la fenêtre est cachée.
- Un `modeles.json` illisible puis réparé ne laisse plus son message d'erreur affiché.
- Un fichier que l'agent modifie, qu'un export remplace ou que tu restaures garde ses droits et sa date de création.
- Un antivirus ou une sauvegarde qui tient les réglages un instant ne les fait plus revenir à leur valeur d'origine.
- Une mise à jour ratée ne fait plus perdre la version gardée pour revenir en arrière.
- La fenêtre s'ouvre en entier dans l'écran, même quand Windows agrandit l'affichage.
- Le Journal ne note plus le nom ni le dossier d'un fichier restauré, et le diagnostic exporté masque ceux des lignes
  plus anciennes.
- Dans une petite fenêtre, le titre et les boutons d'un dialogue restent en vue.

### Sécurité

- L'agent vérifie de nouveau, juste avant d'écrire, que le fichier est bien dans le dossier de travail.

## 1.0.0

La refonte d'Aria Pilote, qui s'appelle désormais Aria Atrium. Ce bloc regroupe les versions d'essai 1.0.0-essai.1 à
1.0.0-essai.19 ; le détail de chacune est dans `docs/releases/`.

### Ajouté

- Refonte d'Aria Atrium sur le socle commun des applis Aria (Rust, Tauri, Svelte) : fenêtre, installation, mises à
  jour, journal et paramètres.
- Nouveau nom : Aria Pilote devient Aria Atrium. L'appli a son propre dossier, `%USERPROFILE%\.Aria-Atrium`, et la
  distribution du Linux isolé s'appelle « Aria-Atrium ». Le dossier de la 0.27, `%USERPROFILE%\.Aria-Pilote`, n'est ni
  modifié ni effacé : la reprise le lit toujours, et son ancienne distribution se retire avec `wsl --unregister
  Aria-Pilote`. Les secrets ne suivent pas le changement de nom : tes variables d'extensions et ton jeton Hugging Face
  sont à ressaisir.
- Conversations classées : épinglées, sections, recherche et archives, gardées sur ce PC.
- Panneau droit avec ses onglets Environnement et Plan, et fond animé « des caps ».
- « Réglages », « Moteurs » : installation et mise à jour de llama.cpp et du fork de PrismML, retour à la version précédente,
  versions majeures non validées ignorées.
- Mes modèles : les GGUF du dossier commun, de la 0.27, de LM Studio et des dossiers ajoutés, avec leur moteur.
- Charger et décharger un modèle, sur la boucle locale avec une clé neuve ; le moteur s'arrête avec l'appli.
- Discuter avec le modèle chargé : réponse en direct, arrêt, réflexion repliée, Markdown, presets, conversations
  enregistrées sur ce PC.
- Agent dans un dossier de travail : lire, chercher, écrire avec accord et différences, annuler, plan.
- L'agent propose des commandes PowerShell, exécutées une à une avec accord.
- Linux isolé (distribution WSL à part) : l'agent y essaie du code sans accord et sans réseau ; le réseau et le retour
  d'un fichier vers Windows attendent un accord. Paquets mis à jour à chaque ouverture.
- Recherche web (SearXNG dans le Linux isolé) : chercher et lire des pages, chaque requête acceptée, avec « Toujours
  ici » pour la conversation.
- Compétences au format SKILL.md : créer, importer, activer ; le modèle les charge, « /nom » les impose.
- Le modèle rédige une compétence à ta demande ; tu la relis avant qu'elle soit enregistrée.
- Le MEMOIRE.md du dossier de travail est donné au modèle comme notes du projet.
- Artefacts : le modèle fabrique des pages interactives, montrées dans un cadre isolé.
- Réglages : instructions permanentes.
- Contexte d'office à 65 536 (au plus celui du modèle), au lieu de 8 192.
- « Découvrir » : chercher des modèles GGUF sur Hugging Face et les télécharger, vérifiés. Dépôts à conditions : jeton
  chiffré, conditions acceptées par toi sur le site.
- Quatre agents intégrés (explorateur, chercheur, relecteur, livreur GitHub) que le modèle appelle lui-même ; leurs
  droits se cochent sur le dossier de travail.
- Durée des commandes, langue et nombre de résultats de la recherche réglables.
- L'agent pose des questions à boutons ; ta commande de vérification passe après ses écritures ; la conversation est
  résumée quand le contexte se remplit.
- Pièces jointes : images (modèles avec vision) et fichiers texte, par « Joindre » ou glisser-déposer.
- Livraison GitHub : branche, commit, demande de fusion, vérifications et fusion, avec les règles imposées par
  l'appli.
- Supprimer une conversation (copie gardée), créer et gérer des sections, ranger en glissant.
- Menu allégé : modèles, moteurs et Linux isolé sont dans « Réglages ».
- Les conversations sont dans le menu latéral, sur toutes les pages : un clic ouvre la conversation d'où que tu sois.
  La liste a une largeur fixe, et la conversation prend toute la place qui reste.
- Une fiche par modèle : contexte, réponses et options de llama.cpp commentées. Elle remplace les presets.
- Supprimer un modèle : ses fichiers partent à la Corbeille de Windows.
- Extensions : serveurs MCP locaux, jetons chiffrés, accord par outil.
- Catalogue de connecteurs (GitHub, Blender, Unity), versions figées et empreintes vérifiées ; outils chargés à la
  demande. Unity utilise l'outil que son Hub installe, et se limite à 52 outils sur 199.
- Les images renvoyées par un outil sont montrées à un modèle qui voit.
- Onglet « Terminal » : un vrai PowerShell dans le dossier de la conversation, et un bouton « PowerShell admin ».
- Commandes en arrière-plan (onglet « Arrière-plan »), et sortie des commandes affichée au fil de l'eau.
- Navigateur piloté (éteint d'office) : formulaires, accords avant d'envoyer ou de payer, CAPTCHA à ta main, réseau
  local bloqué.
- Nouveau logo : le A de la famille Aria dans sa cartouche, avec un carrefour orange. L'icône de l'appli, l'image du
  README et l'aperçu du dépôt suivent.
- Une fenêtre qui reste vide est signalée : au journal, puis par une boîte de Windows au bout de 30 secondes.
- Le fond animé se met en pause quand la fenêtre est réduite.
- Les paramètres proposent de ranger le programme et les raccourcis de la 0.27, une fois ses données reprises : rien
  n'est supprimé, tout va dans `sauvegardes\ancienne-version-<date>\`.
- « Vérifier maintenant », dans les Paramètres, cherche une nouvelle version quand tu le demandes.
- Dans la conversation : copier n'importe lequel de tes messages, modifier une question ancienne, redemander une
  réponse ancienne, et « Rembobiner » pour revenir juste avant une question. Ce qui retire des messages demande un
  second clic et garde une copie ; les fichiers que l'agent a écrits restent.
- Panneau droit, onglet « Environnement » : une jauge du contexte, avec le chiffre, la part occupée et un repère à 75
  %, où la conversation est résumée toute seule. Chaque conversation garde son dernier relevé pendant que l'appli est
  ouverte.
- Un bouton « Résumer maintenant » sous la jauge : la conversation se résume avant d'atteindre les 75 %. Le fil entier
  reste affiché et sur le disque ; le modèle ne relit plus que le résumé et la suite.
- Un bouton « Exporter » dans l'en-tête de la conversation : le fil s'écrit en Markdown dans le fichier que tu
  choisis. Ni la réflexion du modèle, ni le détail des outils n'y figurent.
- Notifications de Windows : fenêtre réduite ou derrière une autre, tu es prévenu quand une réponse est finie, qu'elle
  s'arrête sur une erreur, ou que l'agent attend ton accord ou ta réponse. Rien n'est montré fenêtre devant, ni si la
  case « Notifications » des Paramètres est décochée ; le texte ne reprend rien de la conversation ; un clic ramène la
  fenêtre sur la conversation concernée.
- Pièces jointes : les PDF se joignent. Leur texte est lu en local, page par page, et part au modèle comme un fichier
  texte (100 Ko au plus). Un PDF scanné, protégé par un mot de passe, abîmé ou trop long est refusé avec la raison.
- La devinette par n-grammes (décodage spéculatif sans modèle) est activée d'office quand le moteur la connaît : un
  fichier que le modèle récrit sort plusieurs fois plus vite, le reste ne change pas. La fiche du modèle la coupe («
  Méthode » : none) ; un modèle qui ne se charge pas avec elle se charge sans.
- « Rembobiner » sait aussi défaire les fichiers que l'agent a écrits depuis la question : une case, décochée
  d'office. Un fichier que tu as modifié depuis n'est pas écrasé, il est signalé ; une copie de ce qui est défait est
  gardée.
- Une case « Plan d'abord » : le modèle lit et propose un plan, sans rien écrire ni exécuter ; il n'agit qu'après ta
  validation dans l'onglet « Plan ».
- Tes propres agents (page « Compétences », onglet « Agents ») : un nom, quand l'appeler, ses outils et sa méthode.
  L'assistant les appelle comme les agents livrés ; aucun n'a plus de droits que la conversation.
- Plusieurs conversations répondent en même temps : lance une demande et continue dans une autre. Chacune a son «
  Arrêter » ; la liste marque celles qui répondent ; au-delà de ce que le moteur sert à la fois, la suivante attend
  son tour et le dit.
- Des souvenirs : le modèle retient d'une conversation à l'autre ce que tu lui dis de durable. Chaque changement
  s'affiche avec « Annuler » ; « Réglages › Souvenirs » permet de tout corriger ou couper.
- La fiche « Toi » (prénom, métier, goûts, à propos, tu ou vous), que toi seul remplis.
- Une case « Privée » par conversation : ni souvenirs, ni fiche.
- La fiche et les souvenirs de la 0.27 sont repris, depuis une copie.
- La dictée : un bouton « Dicter » dans la saisie écrit ce que tu dis, à relire avant d'envoyer. Elle tourne sur ton
  processeur, le modèle (Parakeet TDT 0.6B v3, environ 650 Mo) se télécharge sur ton clic dans « Réglages › Voix », et
  le son n'est ni enregistré ni envoyé.
- La lecture à voix haute : un bouton « Lire » sur chaque réponse la dit avec la voix française de Windows, installée
  sur ton PC, et un second clic l'arrête. « Réglages › Voix » règle le bouton, la voix et la vitesse, et fait écouter
  un exemple. Rien à télécharger, et le texte ne part nulle part.
- La voix premium de la lecture : Ming 3.0 (0,5B, licence MIT), voix UK_Charlotte, bien plus naturelle que la voix de
  Windows. Elle se télécharge sur ton clic dans « Réglages › Voix » (environ 5,2 Go : Python, PyTorch et le modèle,
  aux adresses et aux empreintes figées dans l'exe), demande une carte NVIDIA (6 Go de mémoire vidéo au moins) et se
  retire d'un clic. Si elle échoue, la voix de Windows reprend.
- Le serveur local : « Réglages », « Serveur local ». Coupé d'office, il laisse un autre programme de ton PC (Claude
  Code, un éditeur, un script) parler au modèle chargé dans Atrium, avec l'API d'OpenAI (`/v1/chat/completions`,
  `/v1/models`) ou celle d'Anthropic (`/v1/messages`). Il n'écoute que sur `127.0.0.1` (port 8720, réglable), derrière
  un jeton chiffré que tu copies et renouvelles, et ne garde rien de ce qui passe.
- Reprise de la 0.27 au premier lancement : conversations, presets, modèle par défaut, contexte par modèle.
- Copier une réponse ou un bloc de code, régénérer, corriger la dernière question, changer de modèle sous la saisie.
- Ranger les modèles de la 0.27 dans le dossier commun, sur accord ; la 0.27 les retrouve.
- Retirer les anciennes versions des moteurs, sur accord.
- La page « Conversations » prend toute la fenêtre ; le panneau droit est redimensionnable.

### Modifié

- La fenêtre propose une fois de ranger la 0.27, et prévient qu'elle ne se lancera plus ensuite.
- Quand le modèle charge un connecteur, il lit aussi son mode d'emploi : celui que donne le serveur, et pour Blender
  des conseils d'Atrium (cadrer une vue, chercher dans la documentation avant de deviner, ne pas laisser d'objets à
  moitié construits).
- Le modèle voit les rendus de Blender (aperçu de la vue, vignette), plus seulement le chemin du fichier.
- La voix premium commence à lire plus tôt : le premier son arrive vers 3 s au lieu de 5, une fois la voix chargée.
- Socle commun des applis Aria en 2.18.0 : au clavier, le focus reste dans la fenêtre de dialogue ouverte ; les
  chemins et les messages longs restent dans leur cadre ; la barre du haut se resserre au lieu de couvrir ses boutons ;
  le fond animé ne bouge plus quand Windows demande moins d'animations ; le correcteur orthographique et SmartScreen
  du composant d'affichage sont coupés, pour qu'il parle moins à Microsoft.

### Corrigé

- Plus de 25 outils demandés d'un coup ne bloquent plus la conversation.
- Une compétence importée de plus de 12 000 caractères n'est plus coupée : la limite passe à 24 000, et
  l'enregistrement refuse au-delà en le disant.
- Fenêtre réduite, le fond animé ne consomme plus de processeur.
- Plus aucune demande n'est envoyée à un moteur qui s'est arrêté.
- Un dossier de modèles qui n'est qu'un renvoi ailleurs n'est plus vidé par le rangement.
- Une réponse arrêtée à la longueur maximale le dit, au lieu de laisser un vide.
- « Charger » et « Décharger » attendent la fin de la réponse en cours.
- Chaque conversation garde ses pièces jointes ; « Régénérer » ne les efface plus, et au-delà de cinq l'appli le dit.
- Un fil restauré depuis le Journal revient tout de suite dans la liste, avec son titre.
- Un accord que l'agent attend se voit depuis les autres conversations.
- Le panneau droit ne recouvre plus la saisie à la taille par défaut.
- Un champ numérique vide, dans les réglages de l'agent, s'explique en français.
- Les onglets des réglages ne se déforment plus, et le nom d'un modèle reste lisible en petite fenêtre.
- Un serveur MCP récent qui met longtemps à démarrer (téléchargé au premier lancement, machine chargée) n'est plus
  pris pour un ancien : Atrium attend sa réponse au lieu de lui parler la version d'avant, qui l'aurait refusé.
- Une page s'ouvre toujours en haut, même quand la précédente avait défilé.
- Une recherche de mise à jour qui échoue au lancement se note au Journal avec sa cause.
- Un échec face à Hugging Face (recherche, fiche, accès, jeton) se note au Journal, plus seulement à l'écran.
- Sur un PC sans Visual C++, le chargement d'un modèle dit ce qui manque et où le prendre, au lieu de « le moteur n'a
  rien dit ».
- La réponse ne s'effondre plus quand un autre programme occupe le processeur : le moteur passe un peu au-dessus de la
  priorité normale. Le réglage « Priorité du moteur » d'un modèle reste prioritaire.
- Une vérification des moteurs qui échoue (sans réseau, par exemple) se note au Journal, plus seulement à l'écran.
- Les images s'affichent dans la conversation : les captures faites par le modèle et les pièces jointes. Un clic les
  agrandit.
- En petite fenêtre, la zone de saisie se resserre : le fil de la conversation reste lisible.
- L'onglet « Arrière-plan » suit la fin de la sortie, au lieu de rester sur les premières lignes.
- Le Journal, que le diagnostic exporté recopie, ne nomme plus les sites visités, les compétences, les extensions, le
  dépôt GitHub ni les fichiers de modèles : il garde ce qui s'est passé, et l'écran le détail.
- Une capture faite par un outil s'affiche même quand le modèle chargé ne voit pas les images ; elle ne lui est pas
  envoyée.
- Après « Rembobiner », le curseur revient dans « Ta demande », au clavier comme à la souris.
- La voix premium garde le même timbre d'un morceau à l'autre : elle prend une phrase de référence, dite une fois au
  chargement, pour modèle de tout ce qu'elle lit, au lieu de changer de voix au fil d'un long texte. Le chargement
  dure environ 4 s de plus.
- Une liste numérotée qui reprend après un bloc de code garde son numéro, au lieu de repartir à 1.
- « Mes modèles » : quand le fichier de réglages des modèles est illisible, la page le dit et propose de réessayer, au
  lieu de rester sur « Recherche des modèles… ».
- Dans la liste des conversations, un seul menu reste ouvert à la fois.
- Panneau de droite : une commande de vérification refusée ne reste plus affichée dans le champ.
- Serveur local : un mauvais verbe HTTP répond « method_not_allowed » et non plus « not_found ».
- Des fichiers texte joints dont le contenu dépasse déjà les trois quarts du contexte du modèle sont refusés tout de
  suite, avec les deux chiffres et ce qu'il faut faire (fichiers plus courts, ou « Taille du contexte » dans « Mes
  modèles »). Avant, la pièce restait dans la conversation et le moteur refusait ensuite chaque demande.
- Quand le moteur refuse une demande plus longue que son contexte, le message est en français et dit quoi faire.

### Sécurité

- Le socle commun des applis Aria passe de la v2.13.0 à la v2.16.4. La 2.16.4 apporte quatre durcissements issus d'une
  revue de sécurité du socle. Dans les versions intermédiaires, le diagnostic exporté ne laisse plus sortir le nom du
  compte Windows, une désinstallation ne peut plus effacer des données dont on avait renoncé à la suppression, et la
  reprise des données d'une ancienne version ne se joue plus deux fois.
