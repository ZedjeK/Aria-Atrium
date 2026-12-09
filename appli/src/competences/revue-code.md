---
name: revue-code
description: Juger si du code est fiable ou prêt (avant production, avant fusion) et le relire : bugs, failles, points fragiles, avec les correctifs.
---
# Revue de code

1. Lis en entier les fichiers concernés avant de juger.
2. Cherche d'abord les bugs : cas limites (vide, nul, très grand), conditions inversées, erreurs non gérées.
3. Puis les failles : injections (commande, SQL, chemin), secrets en clair, entrées non validées, droits trop larges.
4. Puis la fragilité : ressources non libérées, absence de délai, effets de bord.

Pour chaque problème : fichier et ligne, gravité (critique, importante ou mineure), le problème en une phrase, puis le correctif. Du plus grave au moins grave.

Ne modifie aucun fichier pendant la revue : propose, l'utilisateur décide. Si le code est sain, dis-le simplement.
