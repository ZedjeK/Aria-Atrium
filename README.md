<p align="center">
  <img src="docs/logo.png" width="160" alt="Logo d'Aria Atrium : le A néon de la famille Aria dans sa cartouche, avec un carrefour orange">
</p>

<h1 align="center">Aria Atrium</h1>

<p align="center">
  Tes modèles d'IA tournent sur ton PC, et tes conversations y restent.
</p>

## Ce qu'il fait

> **Aria Atrium n'a pas encore de version publiée.** La dernière à télécharger est
> [Aria Pilote 0.27.0](https://github.com/ZedjeK/Aria-Atrium/releases/tag/v0.27.0), son ancien nom ; son code est au
> tag `v0.27.0`. Ce qui suit décrit la 1.0.0 en préparation.

Refonte en cours sur le socle commun des applis Aria. Elle ouvre la fenêtre, s'installe, se met à jour,
et a ses pages Journal et Paramètres. Tu peux créer des conversations et les classer (épingler, ranger en sections en les
glissant, renommer, archiver, supprimer, chercher). La page « Réglages » installe et met à jour les deux moteurs (llama.cpp et le fork de
PrismML), liste tes modèles GGUF là où ils sont, te laisse ajouter un dossier ou mettre un modèle à la Corbeille. Tu peux charger un modèle et discuter
avec lui : réponse au fil de l'eau, réflexion repliée. Au premier lancement, elle reprend de la 0.27 tes
conversations, ton preset d'office, ton modèle par défaut et le contexte réglé par modèle, depuis une copie ; la 0.27 n'est pas
modifiée. Donne à une conversation un dossier de travail : le modèle y lit et y cherche, montre les différences avant
d'écrire, n'écrit qu'après ton accord, et chaque écriture s'annule. Il peut aussi proposer des commandes PowerShell, exécutées
une à une avec ton accord. L'onglet « Linux isolé » des Réglages lui donne une Debian à part, dans WSL, où il essaie du code sans
toucher à Windows : sans accord tant qu'il n'a pas besoin d'Internet. Elle y installe aussi, si tu veux, la
recherche web (SearXNG) : le modèle cherche et lit des pages, et tu vois chaque requête avant qu'elle parte. La page
« Compétences » garde tes méthodes au format SKILL.md : le modèle charge la bonne, ou « /nom » l'impose, et il en rédige
de nouvelles quand tu le lui demandes. Il peut aussi
fabriquer des pages (maquettes, schémas, petits outils), montrées à côté de la conversation. « Réglages »
garde aussi une fiche par modèle (contexte, réponses, options de llama.cpp commentées ; la devinette par n-grammes, activée d'office, accélère la récriture d'un fichier) et tes instructions permanentes. « Découvrir » cherche des modèles
sur Hugging Face et les télécharge. Le modèle appelle lui-même ses agents (explorateur,
chercheur, relecteur, livreur GitHub) ; ce qu'ils peuvent changer se coche sur le dossier de travail.
Un catalogue y branche en un clic des connecteurs connus (GitHub, Blender, Unity), chargés par le modèle quand il en a
besoin ; il voit les captures que Blender lui renvoie. Blender et Unity exécutent du code dans ton éditeur : le
modèle te le montre avant. Tu peux lui brancher des serveurs MCP locaux (« Réglages », onglet « Extensions ») : chaque appel te demande ton
accord, sauf les outils que tu autorises. Tu peux lui ouvrir un navigateur qu'il pilote sous tes yeux, pour les formulaires ; tu fais les CAPTCHA et les mots de passe. Le panneau droit a ton propre terminal PowerShell, que le modèle ne voit pas. Il peut te poser une question à boutons, relancer ta commande de test après ses écritures, et résume la conversation
quand le contexte se remplit, ou quand tu cliques sur « Résumer maintenant ». Tu peux joindre des images (si le modèle voit), des fichiers texte et des PDF (leur texte est lu sur ton PC ; un scan, sans texte, n'est pas lu). « Exporter » écrit la conversation en Markdown, dans le fichier que tu choisis.
Fenêtre réduite ou derrière une autre, Windows te prévient quand une réponse est finie ou qu'un accord t'attend (case
« Notifications » des Paramètres) ; la notification ne dit rien de la conversation.
Tu peux écrire tes propres agents (page « Compétences »), avec leurs outils et leur méthode.
Plusieurs conversations peuvent répondre en même temps : lance une demande et continue dans une autre.
Avec la case « Plan d'abord », il lit et propose un plan sans rien toucher, et n'agit qu'une fois que tu l'as validé.
Il se souvient d'une conversation à l'autre de ce que tu lui dis de durable : chaque souvenir s'affiche avec « Annuler »,
la page « Réglages › Souvenirs » permet de tout corriger ou couper, avec une fiche « Toi » que tu remplis, et une
conversation « Privée » ne lit ni n'écrit rien. La fiche et les souvenirs de la 0.27 sont repris.
Un bouton « Dicter » écrit dans la saisie ce que tu dis, pour que tu le relises avant d'envoyer : il tourne sur ton processeur, le modèle (environ 650 Mo) se télécharge sur ton clic dans « Réglages › Voix », et le son n'est ni enregistré ni envoyé.
Un bouton « Lire » sur chaque réponse la dit à voix haute, et le texte ne part nulle part. Avec la voix française de Windows, installée sur ton PC, rien n'est à télécharger. Avec la voix premium (Ming 3.0, voix UK_Charlotte), bien plus naturelle, il faut une carte NVIDIA (6 Go de mémoire vidéo au moins) et environ 5,2 Go à télécharger sur ton clic dans « Réglages › Voix » : Python, PyTorch et le modèle, rangés dans le dossier commun des applis Aria, sans toucher à ton Python.
Le « Serveur local » des Réglages (coupé d'office) laisse un autre programme de ton PC, comme Claude Code, un éditeur ou un script, parler au modèle chargé dans Atrium, avec l'API d'OpenAI ou celle d'Anthropic : il n'écoute que sur `127.0.0.1`, demande un jeton que tu copies, et ne garde rien de ce qui passe.
Avec « Livrer sur GitHub », l'agent livreur mène un changement jusqu'à la fusion sur le dépôt du
dossier (il faut `git` et `gh` connecté).

## Avant de commencer

Windows 11, ou Windows 10 22H2, en 64 bits. L'appli ne demande rien d'autre à
installer : WebView2, le moteur d'affichage de Windows, y est déjà présent (s'il
manque, voir « Si ça ne marche pas »). Droits, ports et matériel nécessaires. Pour le Linux isolé seulement, WSL doit
être en place (`wsl --install --no-distribution` dans un terminal administrateur, puis redémarrer).

## Installation

1. Télécharge `Aria-Atrium-<version>.zip` depuis la page des versions.
2. Décompresse d'abord le zip en entier : clic droit, « Extraire tout ».
   Lancé depuis l'aperçu du zip dans l'Explorateur, l'exe ne s'installe pas : il
   te demande de décompresser d'abord.
3. Lance `Aria-Atrium.exe` depuis le dossier obtenu. L'appli s'installe avant
   de s'ouvrir :
   - **Installer** range l'exe et ses fichiers dans
     `%USERPROFILE%\.Aria-Atrium\programme`, garde la version précédente, puis
     relance l'appli depuis là. La case « Créer un raccourci sur le Bureau »,
     décochée d'office, ajoute un raccourci sur ton Bureau seulement ; un
     raccourci du même nom qui pointe vers un autre programme reste tel quel.
   - **Annuler** ferme l'appli sans rien installer.

   Le dossier décompressé ne sert plus ensuite : tu peux le supprimer.

Si Windows ou ton antivirus bloque l'exe, voir « Si ça ne marche pas ».

## Si ça ne marche pas

- **« WebView2 n'est pas installé »** : WebView2 est le moteur d'affichage de
  Windows qui dessine la fenêtre de l'appli. Il ne manque que rarement, sur
  certains Windows 10. L'appli propose d'ouvrir la page de Microsoft : installe
  « Microsoft Edge WebView2 Runtime », puis relance l'appli. La page :
  https://developer.microsoft.com/microsoft-edge/webview2/consumer/
- **« Windows a protégé votre ordinateur »** (SmartScreen) : l'exe n'est pas
  signé, et Windows se méfie d'un exe qu'il voit peu. Clique sur « Informations
  complémentaires », puis sur « Exécuter quand même ».
- **Le contrôle intelligent des applications bloque l'exe** (Smart App Control) : sur un PC où il
  est actif, Windows refuse un exe non signé, sans exception possible pour une
  seule appli. Tant qu'elle n'est pas signée, l'appli ne peut pas s'y lancer.
  Tu vois son état dans « Sécurité Windows », « Contrôle des applications et du
  navigateur ».
- **L'antivirus met l'exe en quarantaine** : un exe récent et non signé est
  parfois pris pour suspect. Vérifie d'abord qu'il vient de la page des versions
  de ce dépôt : l'empreinte du zip (`Get-FileHash`) doit être celle du fichier
  `.sha256` publié avec la version, et `gh attestation verify` confirme sa
  provenance (voir les notes de version). Restaure-le ensuite depuis la
  quarantaine, et signale le faux positif à l'éditeur de ton antivirus.
- **« Aria Atrium doit d'abord être décompressé »** : l'exe a été lancé depuis
  l'aperçu du zip, et l'Explorateur n'en a extrait que l'exe, sans les fichiers
  livrés à côté de lui. Ferme le message, décompresse le zip en entier (clic
  droit, « Extraire tout »), puis lance l'exe du dossier obtenu.

Pour signaler un problème : dans l'appli, page « Journal », bouton « Exporter le
diagnostic ». Le texte copié (version, Windows, réglages, dernières lignes du
journal) ne contient aucun secret, et le chemin de ton profil Windows y devient
`%USERPROFILE%`. Relis-le avant de le coller dans le formulaire de bug du dépôt :
des noms de fichiers que tu as choisis peuvent y figurer. L'appli n'envoie rien
elle-même.

## Premiers pas

Au premier lancement, un assistant présente l'appli et règle l'essentiel ; il se
rouvre depuis les Paramètres. Ce que l'appli fait ensuite, étape par étape.

## Au quotidien

Section optionnelle : supprime-la si elle reste vide.

## Où sont tes données

Tout est dans `%USERPROFILE%\.Aria-Atrium` :

- `reglages.json` : tes réglages ;
- `journal.json` : les 500 dernières opérations ;
- `souvenirs.json` et `toi.json` : ce que le modèle retient de toi et ta fiche, en clair ;
- `voix.json` : tes choix pour la voix (dictée, lecture des réponses) ;
- `passerelle.json` : tes choix pour le serveur local (la case, le port) ;
- `sauvegardes\` : une copie datée avant chaque modification, et la version précédente de l'appli ; une copie
  se restaure depuis la page « Journal », après une copie de l'état actuel ;
- `secrets\` : ce que l'appli garde de secret, chiffré pour ton compte Windows (supprime la ligne si elle n'en garde pas) ;
- `cache\` : données de l'interface et fichiers de travail, recréés au besoin ;
- `programme\` : l'appli installée ;
- `linux\` : le disque du Linux isolé, si tu l'as installé.

Supprimer ce dossier efface tes réglages et tes données : l'appli repart à neuf.
Aria Atrium s'appelait Aria Pilote jusqu'à la 0.27, et son dossier a changé avec son nom : la reprise lit l'ancien, elle
ne le déplace pas. Quand tu n'as plus besoin de la 0.27, les paramètres d'Atrium proposent de ranger son programme et ses
raccourcis dans `sauvegardes\ancienne-version-<date>\` : rien n'est supprimé, ses données restent à leur place, et elle
ne se lance plus.
Pour retirer l'appli elle-même, passe d'abord par « Désinstaller » (voir plus bas).

## Désinstaller

Si tu as installé le Linux isolé, retire-le d'abord depuis sa page : la désinstallation ne le retire pas de WSL. S'il
reste, `wsl --unregister Aria-Atrium` le supprime avec tout son contenu. Celle d'une version qui s'appelait encore
Aria Pilote reste elle aussi : `wsl --unregister Aria-Pilote` la supprime.

Dans les paramètres, le panneau « Installation » a un bouton « Désinstaller ». Il
retire tout ce que l'appli a écrit hors de son dossier de données :

- le démarrage avec Windows, si l'appli en a un (ses entrées dans le registre de
  ton compte) ;
- le raccourci du Bureau, seulement s'il pointe vers l'appli ;
- son inscription aux notifications de Windows, si une notification a été montrée (une clé de ton compte, sous
  `HKCU\Software\Classes\AppUserModelId`) ;
- les fichiers de l'appli dans `programme\`, une fois l'appli fermée ; ce que tu
  y as ajouté toi-même reste. Pour cela, l'appli laisse une copie de son exe
  dans `cache\` : elle part avec le dossier de données.

Tes données restent dans `%USERPROFILE%\.Aria-Atrium`, et l'appli te dit où
elles sont : pour tout effacer, supprime ce dossier une fois l'appli fermée.

Avec une version qui n'a pas encore ce bouton : décoche d'abord « Démarrer avec
Windows » dans les paramètres (sinon son entrée reste dans le registre), quitte
l'appli, puis supprime le raccourci du Bureau s'il existe et le dossier
`programme\` du dossier de données.
Tes données restent tant que tu ne supprimes pas tout le dossier de données.

## Mises à jour

Au lancement, l'appli regarde s'il existe une nouvelle version : une seule
requête, vers la page des versions de ce dépôt sur GitHub, sans rien qui
t'identifie. Une case des paramètres coupe cette recherche.

Quand une version plus récente existe, un bandeau « Mise à jour disponible »
s'affiche en haut de la fenêtre ; « Voir » ouvre le détail et les notes de
version. Rien ne se télécharge ni ne s'installe sans ton clic sur « Installer la
mise à jour ». L'appli télécharge alors le zip de la version, vérifie sa taille
et son empreinte, garde ta version actuelle dans `sauvegardes\versions\`, met
la nouvelle à sa place et se relance.

Pour revenir à la version précédente : quitte l'appli, puis copie les fichiers
de `sauvegardes\versions\<version>\` à la place de ceux de l'appli.

## Sécurité

- **Droits** : l'appli se lance sans droits administrateur.
- **Connexions sortantes** : `api.github.com` pour chercher une mise à jour (si
  la case est cochée), puis `github.com` et son serveur de fichiers pour la
  télécharger, sur ton clic. Celles propres à Atrium (moteurs, Hugging Face,
  GitHub, recherche, navigateur) sont listées destination par destination dans
  [docs/FICHE.md](docs/FICHE.md).
- **Secrets** : chiffrés avec la protection des données de Windows (DPAPI) pour
  ton compte, un fichier par secret dans `secrets\`. Une autre appli lancée sous
  ton compte Windows peut les déchiffrer : cette protection vise la copie du
  dossier sur un autre compte ou un autre PC. Atrium garde ainsi les variables
  de tes extensions et, si tu l'enregistres, ton jeton Hugging Face.

Signature du code (code signing policy) : voir
[docs/POLITIQUE-SIGNATURE.md](docs/POLITIQUE-SIGNATURE.md).

Pour signaler une faille : voir [SECURITY.md](SECURITY.md).

## Limites à connaître

Ce que l'appli ne fait pas.

Signature : l'exe n'est pas signé. SmartScreen avertit avant de le lancer, et un PC où Smart App Control est actif le
bloque : l'appli ne s'y lance pas (voir « Si ça ne marche pas »).
Moteurs : llama.cpp a besoin du runtime Visual C++ de Microsoft, que l'appli n'installe pas. Il est présent sur la plupart
des PC ; s'il manque, le chargement d'un modèle le dit et donne le lien.

Agent : une commande PowerShell acceptée n'est pas enfermée dans le dossier de travail et ne s'annule pas : lis-la
avant. Elle tourne avec tes droits, cinq minutes au plus.

Linux isolé : tes disques n'y sont pas montés et les programmes de Windows ne s'y lancent pas, mais il partage son
noyau avec WSL : ce n'est pas une machine virtuelle étanche. Une commande avec réseau, une fois acceptée, peut lancer des
scripts que l'agent a préparés là, et envoyer sur Internet ce qui s'y trouve ; elle atteint aussi ton réseau local.

GitHub : avec « Livrer sur GitHub », l'agent livreur agit avec ton compte, sans te demander : il pousse et fusionne
quand la CI est verte. La CI exécute ce qui a été écrit, avec les droits que tes workflows lui donnent. La détection de secrets ne
reconnaît que les formes courantes. Protège ta branche principale par un ruleset.

Souvenirs : ils sont gardés en clair dans ton dossier, et le modèle reçoit à chaque demande ta fiche et jusqu'à 40
souvenirs. Le refus des mots de passe, clés, cartes et IBAN ne reconnaît que les formes courantes : ne les dis pas au
modèle. Quand la conversation n'a lu que toi, il retient sans demander (tu le vois et tu peux annuler) ; après un fichier,
une page ou un outil, il demande. Un texte que tu colles toi-même compte comme venant de toi. Ce qu'il sait de toi peut
se retrouver dans ce qu'il écrit, cherche ou envoie à un outil : relis ce qui sort, et coche « Privée » quand il ne
doit rien savoir. La reprise de la 0.27 garde dans `sauvegardes\` une copie de ses fichiers tels quels, y compris les souvenirs non
repris. Un souvenir supprimé reste dans les anciennes conversations où il a été dit, et dans les copies de
sauvegarde.

Lecture à voix haute : par défaut, c'est la voix française de Windows qui parle, donc sa qualité est la sienne ; sans voix française installée et sans voix premium, le bouton « Lire » n'apparaît pas (« Réglages › Voix » dit où en ajouter une). La voix premium ne tourne que sur une carte NVIDIA, prend environ 3 Go de mémoire vidéo pendant qu'elle lit, a besoin du runtime Visual C++ de Microsoft, ne se règle pas en vitesse et parle français avec des voix intégrées anglaises (UK_Charlotte, UK_George, US_Emma), donc avec un léger accent. Un bloc de code est annoncé, pas lu ; les tableaux, les liens, les images et les émojis ne sont pas lus non plus.

Serveur local : c'est le modèle chargé dans Atrium qui répond, quel que soit le nom de modèle que le programme demande ; sans modèle chargé, le programme reçoit « 503 ». Pendant que tu discutes dans Atrium, les demandes des autres programmes attendent (« 429 ») et leurs kits réessaient d'eux-mêmes. Un petit modèle local déçoit souvent avec Claude Code : il lui faut les outils et un long contexte. Le jeton est chiffré pour ton compte Windows, mais un programme lancé sous ton compte peut le lire ; le serveur ne sort jamais de `127.0.0.1`. L'API d'Anthropic demande un moteur récent : sur un moteur trop ancien, « Réglages », « Moteurs » le met à jour.

Dictée : le modèle se trompe parfois, surtout sur les noms propres, les chiffres et les mots techniques : relis ce qui arrive dans la saisie. Il occupe de 0,7 à 1,3 Go de mémoire pendant que tu dictes, puis jusqu'au délai réglé (5 minutes d'office), et il est rangé avec le moteur dans le dossier commun %USERPROFILE%\.Aria. Le micro s'ouvre par WebView2, avec l'autorisation de Windows (« Confidentialité et sécurité », « Microphone »). Les poids du modèle sont de NVIDIA, sous licence CC BY 4.0 ; le moteur (sherpa-onnx, ONNX Runtime) n'est pas signé, et les empreintes vérifiées au téléchargement ne protègent pas d'un programme lancé sous ton compte.

Vérification : ta commande exécute le code du dossier avec tes droits. Après des écritures que tu as vues, elle part
seule ; après des écritures non relues, elle te demande d'abord.

Agents : avec « Écrire sans demander », le modèle et ses agents écrivent dans le dossier sans accord ; chaque écriture
se défait dans l'onglet « Modifs ». Un agent peut se tromper ou inventer : son rapport se vérifie. Les commandes PowerShell demandent toujours.

Compétences : le modèle suit ce qu'elles disent. Relis en entier une compétence venue d'ailleurs, ou rédigée par le
modèle, avant de l'enregistrer.

Extensions MCP : un serveur est un programme qui tourne avec tes droits, hors de tout bac à sable ; il lit et écrit ce
qu'il veut et se connecte où il veut, que le modèle l'appelle ou non. N'ajoute que ceux en qui tu as confiance. Ses
jetons sont chiffrés par Windows, ce qui ne protège pas d'un autre programme lancé sous ton compte. Ce qu'il renvoie
peut tromper le modèle.

Navigateur piloté (éteint d'office) : le modèle agit sur de vrais sites, avec les connexions que tu y as ouvertes. Il
demande avant d'envoyer, payer ou supprimer, en reconnaissant les formulaires et les mots des boutons : un bouton qui
agit sans en avoir l'air peut passer sans demander, alors garde un œil sur la fenêtre. Une page peut aussi tromper le
modèle. Les CAPTCHA, c'est toi qui les fais. Google peut refuser la connexion à un compte dans cette fenêtre.

Artefacts : leurs scripts tournent dès l'affichage, dans un cadre sans accès à tes fichiers, à l'appli ni au réseau.
Ce cadre ne ferme pas WebRTC : une page piégée pourrait par là faire sortir ce qu'elle contient. Méfie-toi d'une page
née d'un fichier ou d'un site douteux.

Jeton Hugging Face : prends-en un de type « Read », qui ne peut rien modifier sur ton compte. Pour le couper, retire-le
dans « Découvrir » et révoque-le sur Hugging Face.

Modèles téléchargés : l'empreinte vérifiée est celle que Hugging Face annonce. Elle prouve que le fichier est intact,
pas que son auteur est de confiance.

Recherche web : les requêtes partent de ton PC vers des moteurs de recherche, avec ton adresse IP. Après « Toujours
ici », les suivantes de la conversation partent sans être montrées : un fichier ou une page piégée pourrait alors y
faire glisser des données. Certains moteurs refusent parfois les requêtes automatiques.

Moteurs : il faut une carte graphique NVIDIA. Ils viennent des releases GitHub de llama.cpp et de PrismML ;
l'empreinte vérifiée est celle que GitHub annonce : elle prouve que le téléchargement est intact, pas que la release
est saine. Les anciennes versions restent sur le disque, dans `%USERPROFILE%\.Aria\moteurs`.

Si tu viens de la 0.27 (Aria Pilote) : son dossier, `%USERPROFILE%\.Aria-Pilote`, n'est pas celui de cette version.
Il n'est jamais modifié, et « Désinstaller » ne l'efface pas : il reste, avec ses modèles et son Python, tant que tu ne le
supprimes pas toi-même. Pour garder tes modèles quand tu le feras, range-les d'abord dans le dossier commun (« Réglages »,
onglet « Modèles ») : il n'est jamais effacé.

Mises à jour : l'empreinte SHA-256 vérifie que le téléchargement est intact, pas
d'où il vient. La provenance repose sur le compte GitHub de l'auteur, sur les
releases immuables (une version publiée ne change plus) et sur l'attestation de
provenance que GitHub enregistre pour chaque zip (`gh attestation verify`, voir
les notes de version). Si le compte de l'auteur était compromis, une version
piégée pourrait quand même être proposée.

Projet personnel, sans audit de sécurité indépendant.

## Provenance des composants

Section à garder seulement si l'appli embarque un composant tiers. Le détail
est dans [LICENCES-TIERS.txt](LICENCES-TIERS.txt).

## Compiler soi-même

Il faut Rust, installé par [rustup](https://rustup.rs), et Node.js 24 (la version
exacte, celle de la CI, est dans `.node-version`). Puis, dans
le dossier du dépôt :

```powershell
rustup toolchain install
.\tools\tester.ps1
.\build.ps1
```

`rustup toolchain install` prend la version de Rust écrite dans
`rust-toolchain.toml`.

Pour le contrôle des dépendances Rust que fait aussi la CI (licences, failles
connues), installe cargo-deny : `cargo install cargo-deny --version 0.20.2 --locked`.
Sans lui, `tester.ps1` saute ce contrôle et le dit.

`tester.ps1` lance les contrôles et les tests de l'interface et du Rust ;
`build.ps1` construit l'exe dans `.work\sortie\`. Comment vérifier que l'exe
obtenu est le bon.

## Structure

```text
appli/        l'exe Tauri : identité de l'appli et ses propres commandes, posées sur le socle partagé
  capabilities/   ce que la fenêtre principale a le droit d'appeler, en plus de ce que le socle autorise
interface/    l'interface en Svelte et TypeScript (pages, dialogues, composants)
tools/        contrôles, version, zip de release
docs/         logo, fiche du projet, contrat, notes de version
build.ps1     construction de l'exe
```

Les règles communes à toutes les applis Aria (données, réseau, installation, mises
à jour, interface) sont dans [docs/CONTRAT.md](docs/CONTRAT.md), et le guide commun
(installer, mettre à jour, revenir en arrière, désinstaller) dans
[docs/GUIDE.md](docs/GUIDE.md). Le socle partagé
qui les tient (crate `aria-coeur` : dossier de données, réglages, journal, secrets,
installation, mises à jour, icône, désinstallation) vient du dépôt modèle, à la
version épinglée dans `appli/Cargo.toml`. Chaque semaine, le workflow « Monter le
socle » ouvre une PR quand une version plus récente est publiée.

## Licence

MIT : voir [LICENSE](LICENSE). Les composants embarqués gardent leur propre
licence : voir [LICENCES-TIERS.txt](LICENCES-TIERS.txt).
