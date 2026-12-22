# Feuille de route d'Aria Atrium

Demande du 2026-12-07 : les fonctions de Claude Code (travailler dans des fichiers, tester dans un Linux isolé et sur
Windows, recherche web) et les réglages qu'on trouve dans Goose ou LM Studio (modèles, agent, voix). Ce fichier dit où
on en est ; il se met à jour à chaque lot.

## Décisions prises

| Sujet | Choix |
| --- | --- |
| Exécution | Une distribution WSL réservée à Atrium, isolée ; sur Windows, chaque commande attend un accord |
| Recherche web | SearXNG sur le PC, dans la distribution WSL |
| Modèles | 100 % locaux, aucun fournisseur en ligne |
| Voix | Dictée et lecture, en local, sur le processeur : la carte graphique reste au modèle |
| Souvenirs | Ce que l'utilisateur dit lui-même ; tout se voit, se corrige et s'efface |

## Lots, dans l'ordre

| Lot | Contenu | État | Ce qu'il faut de l'utilisateur |
| --- | --- | --- | --- |
| 1. Fichiers | Dossier de travail par conversation ; lire, lister, chercher ; écrire et modifier avec différences affichées, accord, copie et annulation ; onglets « Plan » et « Modifications » | fait, à essayer | des essais |
| 2. Commandes Windows | PowerShell dans le dossier de travail, accord à chaque commande, arrêt, sortie en direct, onglets « Terminal » et « Arrière-plan » : fait | fait, à essayer | des essais |
| 3. Linux isolé | Distribution WSL créée par Atrium, disques Windows non montés ; commandes sans accord et sans réseau à l'intérieur, fichiers passés explicitement ; mise à jour à chaque ouverture | fait, à essayer | des essais |
| 4. Recherche web | SearXNG installé à la demande dans la distribution (non embarqué : licence AGPL), lecture d'une page, accord par requête avec « Toujours ici » | fait, à essayer | des essais |
| 5. Compétences et artefacts | `SKILL.md` (créer, importer, appliquer avec « / »), mémoire de projet, artefacts isolés du réseau et des fichiers | fait, à essayer | des essais |
| 6. Extensions MCP | Serveurs locaux, accord par outil, jetons chiffrés par DPAPI : fait. Restent les serveurs distants (HTTP) | en partie | tes serveurs à brancher, et dire s'il t'en faut de distants |
| 7. Réglages complets | Fiche par modèle, instructions, question, vérification, résumé, pièces jointes, outils GitHub, recherche Hugging Face : fait. Serveur local compatible OpenAI et Claude : fait (essai.16) | fait, à essayer | des essais |
| 8. Voix, essai.13 à essai.15 | Dictée par Parakeet TDT 0.6B v3 (sherpa-onnx), texte relu avant l'envoi ; lecture des réponses avec la voix de Windows et la voix premium Ming 3.0, Charlotte, installée sur clic (essai.14) ; voix premium corrigée : un seul timbre, un premier son plus rapide (essai.15) | fait, à essayer | des essais |
| 9. Sous-agents et tâches longues | Quatre agents appelés par le modèle, en parallèle en lecture : fait. Notifications : fait (essai.9, #158) | fait, à essayer | des essais |
| 10. PowerShell administrateur | Sur plan validé : une décision dans Aria-Modele d'abord (fiche, « Écarts au contrat ») | à faire | ta décision |
| 10 bis. Navigateur piloté | Pour les formulaires et les pages à CAPTCHA : une fenêtre visible de l'appli, avec un profil à part ; l'utilisateur valide lui-même un CAPTCHA puis le modèle reprend, et peut prendre la main à tout moment ; accord avant tout envoi, publication, suppression ou achat ; mots de passe et cartes tapés par lui, jamais lus par le modèle ; réseau local bloqué sauf exceptions ajoutées. La recherche reste à SearXNG. Référence : le navigateur de la 0.27 | fait, à essayer | des essais sur de vrais sites |
| 11. Version d'essai | Socle à jour, README, licences, notes, zip `1.0.0-essai.N` | fait (essai.19), puis la 1.0.0 | son accord sur la publication |
| 12. Parité avec Claude Code, Goose et Bionic, essai.9 | « Résumer maintenant » (#156), export en Markdown (#157), notifications (#158), lecture des PDF (#159) | fait, à essayer | des essais |
| 13. Parité, essai.10 | « Rembobiner » qui défait les fichiers (#160), mode « Plan d'abord » (#161), décodage spéculatif mesuré avant d'être retenu (#162) | fait, à essayer | des essais ; ton modèle pour la mesure |
| 14. Parité, essai.11 | Plusieurs réponses en même temps (#163), agents et skills créés par l'utilisateur (#164) | fait, à essayer | des essais |
| 15. Souvenirs, essai.12 | Fiche « Toi », souvenirs retenus par le modèle avec « Annuler », page pour les corriger, conversation privée, reprise de la 0.27 | fait, à essayer | des essais |

Ordre arrêté le 2026-12-17, découpé le 2026-12-18 : le lot 15 (essai.12, sorti), puis le lot 8 (dictée en essai.13, sortie ; lecture avec la voix de Windows et la voix premium en essai.14, sortie ; correctifs de la voix premium en essai.15). Puis le serveur local compatible OpenAI et Claude (reste du lot 7, cadré le 2026-12-19) en essai.16, sorti.

## Restent hors du plan tant qu'ils ne sont pas demandés

Contrôle du PC, personas, conversation mains libres, mot de réveil.

## Vérifié pour la 1.0

Joués au bac : l'installation par le bouton « Installer » et la désinstallation, l'annulation d'un téléchargement de
moteur (le journal garde « téléchargement annulé ; il reprendra où il en était »).

Joués le 2026-12-22 avec l'exe de l'essai.19 et un vrai modèle (Gemma 4 26B, profil jetable, données de la 0.27
fabriquées avec son code) : la reprise de la 0.27, le chargement et son annulation, la réponse au fil de l'eau,
« Régénérer », une écriture de l'agent après accord, la restauration d'une copie depuis le Journal, le refus d'une pièce
jointe trop grosse.

Reste : la mise à jour intégrée, qui demande une version publiée plus récente que celle installée. Elle se joue de
l'essai.19 vers la 1.0.0, une fois celle-ci publiée.
