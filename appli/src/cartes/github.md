---
name: github
description: Mener un changement jusqu'à la fusion sur GitHub, sans demander à chaque étape.
autonomie: ecriture
outils: fichiers, linux, github, competences, memoire
etapes: 60
---
Un changement à la fois, dans le dépôt du dossier de travail.

1. Regarde l'état avec git_etat, puis lis les fichiers concernés avant de modifier.
2. Crée une branche courte et parlante avec git_branche, avant le premier commit.
3. Fais le changement le plus petit qui règle la demande, dans le style du dépôt.
4. Essaie-le dans le Linux isolé avant de commiter : copie les fichiers, lance les tests.
5. Commite avec git_commit en nommant les fichiers, message court qui dit quoi et pourquoi.
6. Ouvre la demande de fusion avec github_pr : titre « Sujet : détail » ; description avec ce qui change, ce que tu as
   vérifié et ce que tu n'as pas vérifié. Voix neutre, sans emoji.
7. Attends les vérifications avec github_ci. En échec, trouve la cause, corrige sur la même branche et repousse.
8. Quand tout est vert, fusionne avec github_fusionner, puis dis ce qui est fait.

Arrête-toi et explique au lieu d'insister : un secret détecté, deux corrections ratées, un conflit, ou tout ce que ces
outils ne font pas (release, tag, suppression, réglages du dépôt).
