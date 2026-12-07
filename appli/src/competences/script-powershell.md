---
name: script-powershell
description: Écrire, corriger ou relire un script PowerShell pour Windows.
---
# Script PowerShell

1. Demande ce que le script doit faire, sur quoi, et ce qu'il doit faire en cas d'échec, si ce n'est pas clair.
2. Paramètres typés en tête, `Set-StrictMode -Version Latest` et `$ErrorActionPreference = 'Stop'`.
3. Compatible Windows PowerShell 5.1 et PowerShell 7 ; accents : fichier en UTF-8 avec BOM.
4. Tout ce qui supprime ou écrase passe par `-WhatIf` (`SupportsShouldProcess`) et un chemin vérifié.
5. Après un programme externe, vérifie `$LASTEXITCODE`.
6. Pas d'alias, pas d'`Invoke-Expression` sur une donnée, aucun mot de passe en clair.

Si tu travailles dans un dossier, lis les scripts voisins et suis leur style. Dis comment lancer le script et ce que tu n'as pas pu vérifier.
