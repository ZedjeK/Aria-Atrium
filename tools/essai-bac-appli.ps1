<#
.SYNOPSIS
Le parcours propre à Aria Atrium dans Windows Sandbox : conversations et souvenirs, gardés puis effacés.

.DESCRIPTION
Fichier de l'appli, pas du socle : essai-bac-passage.ps1 le charge après les gestes communs (essai-bac-outils.ps1) et
appelle ses trois scénarios. Il ne se lance pas seul :

    .\tools\essai-bac.ps1 -Zip <zip> -Ancien <zip de la version d'avant>

Il pose dans le dossier de données deux conversations et un souvenir, écrits comme l'appli les écrit : aucun modèle ne
tourne dans le bac. Puis il vérifie que l'appli les montre, que la mise à jour ne les change pas, que « Ouvrir le dossier
des données » l'ouvre dans l'Explorateur, et que le dialogue « Désinstaller » cite tout ce que « Supprimer aussi mes
données » efface.

À blanc, ces fichiers ne s'écrivent pas et rien n'est lu.
#>
#Requires -Version 5.1

$conversationsPosees = @(
    @{ Id = 1; Titre = 'Recette de cidre'; Demande = 'Combien de temps laisser fermenter ?'; Reponse = 'Trois semaines à la cave.' }
    @{ Id = 2; Titre = 'Courrier du soir'; Demande = 'Relis ma lettre à la mairie.'; Reponse = 'Elle est claire et polie.' }
)
$souvenirPose = 'Habite près de Caen, avec un pommier'
# Ce que déclare CONTENU_DES_DONNEES (appli\src\main.rs), puis ce que le socle ajoute.
$contenuCite = 'conversations, souvenirs, fiche « Toi », compétences, agents, artefacts, connecteurs, ' +
'données du navigateur piloté, disque du Linux isolé, réglages, journal, sauvegardes et secrets'

function Ecrire-Json([string]$nom, $objet) {
    $chemin = Join-Path $donnees $nom
    $null = New-Item -ItemType Directory -Path (Split-Path -Parent $chemin) -Force
    [IO.File]::WriteAllText($chemin, ($objet | ConvertTo-Json -Depth 6), $utf8)
}
# Appli fermée : elle ne doit rien réécrire par-dessus.
function Poser-Contenu {
    if ($Montrer) { return }
    $date = 1766480000000
    $liste = @($conversationsPosees | ForEach-Object {
            [ordered]@{ id = $_.Id; titre = $_.Titre; section = $null; epinglee = $false; archivee = $false; creee = $date + $_.Id } })
    Ecrire-Json 'conversations\index.json' ([ordered]@{ format = 1; prochain = 3; sections = @(); conversations = $liste })
    foreach ($c in $conversationsPosees) {
        Ecrire-Json "conversations\$($c.Id).json" ([ordered]@{ format = 1; messages = @(
                    [ordered]@{ role = 'user'; contenu = $c.Demande; date = $date }
                    [ordered]@{ role = 'assistant'; contenu = $c.Reponse; date = $date + 1000 }) })
    }
    Ecrire-Json 'souvenirs.json' ([ordered]@{ format = 1; actifs = $true; prochain = 2; souvenirs = @(
                [ordered]@{ id = 1; sujet = 'maison'; texte = $souvenirPose; categorie = 'toi'; cree = $date; modifie = $date }) })
}
# Une ligne par fichier posé, avec son empreinte ; un fichier absent se voit.
function Relever-Contenu {
    if ($Montrer) { return }
    foreach ($nom in @('conversations\index.json', 'souvenirs.json') + @($conversationsPosees | ForEach-Object { "conversations\$($_.Id).json" })) {
        $chemin = Join-Path $donnees $nom
        "$nom $(if (Test-Path -LiteralPath $chemin) { (Get-FileHash -LiteralPath $chemin).Hash } else { 'absent' })"
    }
}
function Lire-Ligne { return ((Lire-Texte) -replace '\s+', ' ') }
# Chaque conversation s'ouvre et montre ses deux messages, puis le souvenir se lit dans les Réglages.
function Verifier-Contenu([string]$repere) {
    $null = Aller 'Conversations'
    foreach ($c in $conversationsPosees) {
        $null = Cliquer "^$([regex]::Escape($c.Titre))`$" -Premier
        $lu = Attendre { $t = Lire-Ligne; $t.Contains($c.Demande) -and $t.Contains($c.Reponse) }
        Verifier $lu "la conversation « $($c.Titre) » montre ses messages ($repere)"
    }
    Capturer "atrium-$repere-conversation"
    $null = Aller 'Réglages'
    $null = Cliquer '^Souvenirs$'
    Verifier (Attendre { (Lire-Ligne).Contains($souvenirPose) }) "le souvenir se lit dans les Réglages ($repere)"
    Capturer "atrium-$repere-souvenirs"
}
function Rouvrir-AvecContenu {
    Quitter-Appli
    Poser-Contenu
    $null = Ouvrir-Appli
    Exiger (Attendre { @(Chercher-Actif '^Paramètres$').Count -gt 0 } 60) "l'appli s'ouvre sur les données posées"
}
# Les fenêtres de l'Explorateur ouvertes sur le dossier de données : leur titre commence par son nom. Un chemin perdu
# en route ouvrirait « Documents ».
function Lister-Explorateur {
    if ($Montrer) { return @() }
    $classe = New-Object Windows.Automation.PropertyCondition ($uia::ClassNameProperty), 'CabinetWClass'
    $debut = Split-Path -Leaf $donnees
    return @($uia::RootElement.FindAll([Windows.Automation.TreeScope]::Children, $classe) |
            Where-Object { try { "$($_.Current.Name)".StartsWith($debut) } catch { $false } })
}
function Verifier-DossierOuvert {
    Verifier (Attendre { (Lire-Texte).Contains($donnees) }) 'les Paramètres montrent le chemin du dossier des données' $donnees
    $avant = @(Lister-Explorateur).Count
    $null = Cliquer '^Ouvrir le dossier des données$'
    Verifier (Attendre { @(Lister-Explorateur).Count -gt $avant } 30) "« Ouvrir le dossier des données » l'ouvre dans l'Explorateur"
    Capturer 'atrium-dossier-ouvert' -Secondes 5
    foreach ($f in @(Lister-Explorateur)) {
        try { $f.GetCurrentPattern([Windows.Automation.WindowPattern]::Pattern).Close() }
        catch { Noter "la fenêtre de l'Explorateur ne s'est pas fermée : $($_.Exception.Message)" }
    }
    Patienter 1
    Activer-Fenetre
}

function Scenario-Appli {
    Rouvrir-AvecContenu
    Verifier-Contenu 'neuve'
    $null = Aller 'Paramètres'
    Verifier-DossierOuvert
    $null = Cliquer '^Désinstaller$'
    # Deux fois : là où sont les données, et sous la case.
    $cite = Attendre { [regex]::Matches((Lire-Ligne), [regex]::Escape($contenuCite)).Count -ge 2 }
    Verifier $cite 'le dialogue cite tout ce que « Supprimer aussi mes données » efface' $contenuCite
    $null = Garder-Texte 'atrium-dialogue'
    Capturer 'atrium-dialogue-grand'
    Dimensionner 900 600
    Capturer 'atrium-dialogue-petit'
    Dimensionner 1200 800
    $null = Cliquer '^Annuler$'
    Verifier (Attendre { @(Chercher '^Supprimer aussi mes données').Count -eq 0 -and @(Chercher-Actif '^Paramètres$').Count -gt 0 }) 'Annuler le ferme, rien ne part'
}
function Scenario-Ancienne {
    Rouvrir-AvecContenu
    Verifier-Contenu 'ancienne'
    $script:donneesAvant = @(Relever-Contenu)
}
function Scenario-MiseAJour {
    $apres = @(Relever-Contenu)
    $perdues = @($donneesAvant | Where-Object { $apres -notcontains $_ })
    Verifier ($donneesAvant.Count -eq 4 -and $perdues.Count -eq 0) "conversations et souvenirs sont les mêmes, à l'octet près" "$($donneesAvant.Count) fichiers, changés ou absents : $($perdues -join ' ; ')"
    Verifier-Contenu 'mise-a-jour'
}
