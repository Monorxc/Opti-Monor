# « Tout mettre à jour », dans l'onglet Mises à jour : une mise à jour après l'autre. Chargé par Application.ps1.
# Rien ne s'installe en silence : l'installation de chaque logiciel s'ouvre, comme avec son propre bouton. Le pilote passe par AMD Software
# ou NVIDIA App, et Opti Monor vient en dernier : l'application se ferme pour se remplacer.

$script:FileMaj = $null   # @{ Reste; En; Rang; Total; Faits }

function Get-ChoixMaj {
    $rang = @{ Outil = 0; Autre = 0; Revo = 1; Spicetify = 1; Pilote = 2; Site = 2; OptiMonor = 3 }
    Get-MajDisponibles | Sort-Object { $rang[$_.Genre] } | ForEach-Object {
        $logiciel = if ($_.Genre -eq 'Pilote') { Get-LogicielCarte }
        if ($_.Genre -eq 'Pilote' -and -not $logiciel -and -not $_.Etat.Page) { return }
        $obstacle = if ($_.Genre -eq 'OptiMonor') { Get-ObstacleMaj }
        @{
            Cle = $_.Cle; Nom = $_.Nom; Genre = $_.Genre; Id = $_.Id; Page = $(if ($_.Genre -eq 'Site') { $_.Outil.Site } else { $_.Etat.Page }); Logiciel = $logiciel
            Avant = if ($_.Etat.Etat -eq 'Parti') { 'normal' } elseif ($_.Etat.Neuves) { $_.Etat.Neuves[0].Ici } else { $_.Etat.Installee }
            Apres = if ($_.Etat.Etat -eq 'Parti') { 'personnalisé' } elseif ($_.Etat.Neuves) { $_.Etat.Neuves[0].Derniere } else { $_.Etat.Derniere }
            Coche = -not $obstacle; Bloque = [bool]$obstacle
            Note = switch ($_.Genre) {
                'Revo' { 'Son installation s''ouvrira : suis les étapes.' }
                'Spicetify' { if (Test-SpotifyOuvert) { 'Spotify se fermera, puis se rouvrira tout seul.' } }
                'Pilote' { if ($logiciel) { "$($logiciel.Nom) s'ouvrira : clique sur la mise à jour qu'il propose." } else { 'La page officielle s''ouvrira.' } }
                'Site' { 'Sans installation : son site s''ouvrira, et tu remplaceras le fichier.' }
                'OptiMonor' { if ($obstacle) { $obstacle } else { 'En dernier : l''application se ferme, puis se rouvre toute seule.' } }
            }
        }
    }
}

# Le bouton lance la file, ou l'arrête quand elle tourne.
function Invoke-ToutMaj {
    if ($script:FileMaj) { $script:FileMaj.Reste.Clear(); $script:FileMaj.Arret = $true; Update-PiedMaj; return Set-Statut "Arrêt demandé : je m'arrête après $($script:FileMaj.En.Nom)." }
    if ($script:Installation) { return Set-Statut "$($script:Installation.Nom) d'abord : une installation à la fois." }
    $script:ChoixMaj = @(Get-ChoixMaj)
    if (-not $script:ChoixMaj) { return Set-Statut 'Rien à mettre à jour pour le moment.' }
    Show-ChoixMaj
}

function Show-ChoixMaj {
    Show-Fiche @{
        Titre   = 'Tout mettre à jour ?'
        Texte   = 'L''un après l''autre : une installation s''ouvre, tu la suis jusqu''au bout, puis la suivante arrive. Ferme avant les logiciels de la liste, et décoche ce que tu veux laisser de côté.'
        Lignes  = @(foreach ($c in $script:ChoixMaj) {
                @{ Nom = $c.Nom; Detail = $c.Note; Avant = $c.Avant; Apres = $c.Apres; Controle = New-Bascule "Mettre à jour $($c.Nom)" $c.Coche $c { param($c, $actif) $c.Coche = $actif; $UI.ValiderFiche.IsEnabled = [bool]@($script:ChoixMaj | Where-Object { $_.Coche }).Count } }
            })
        Valider = 'Mettre à jour'; Action = { Start-FileMaj @($script:ChoixMaj | Where-Object { $_.Coche }) }; Fermer = 'Annuler'
        # Pour n'en faire que deux ou trois dans une longue liste. La fenêtre se referme et se rouvre aussitôt, avec les nouveaux choix.
        Autre   = if (@($script:ChoixMaj | Where-Object { -not $_.Bloque }).Count -lt 2) { '' } elseif (@($script:ChoixMaj | Where-Object { $_.Coche }).Count) { 'Tout décocher' } else { 'Tout cocher' }
        ActionAutre = { $tous = $UI.AutreFiche.Content -eq 'Tout cocher'; foreach ($c in $script:ChoixMaj) { $c.Coche = $tous -and -not $c.Bloque }; Show-ChoixMaj }
    }
    $UI.ValiderFiche.IsEnabled = [bool]@($script:ChoixMaj | Where-Object { $_.Coche }).Count
}

function Start-FileMaj($Choix) {
    if (-not $Choix -or $script:FileMaj -or $script:Installation -or $script:Reception -or (Test-NettoyageTemp)) { return }
    $reste = [Collections.Queue]::new()
    foreach ($c in $Choix) { if ($c.Genre -ne 'OptiMonor') { $reste.Enqueue($c) } }
    $script:FileMaj = @{ Reste = $reste; En = $null; Rang = 0; Total = $reste.Count; Faits = @(); OptiMonor = [bool]@($Choix | Where-Object { $_.Genre -eq 'OptiMonor' }).Count; Arret = $false }
    Step-FileMaj
}

function Step-FileMaj {
    $f = $script:FileMaj
    if (-not $f) { return }
    if (-not $f.Reste.Count) { return Complete-FileMaj }
    $c = $f.En = $f.Reste.Dequeue()
    $f.Rang++
    switch ($c.Genre) {
        'Revo' {
            Start-SetupRevo $c.Apres
            # Le téléchargement tourne à part : la suite l'attend.
            $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(400) }
            $minuteur.Add_Tick({ param($source) if (-not $script:Reception) { $source.Stop(); Add-FaitMaj $script:SetupOuvert $UI.Statut.Text } })
            $minuteur.Start()
        }
        'Spicetify' {
            Start-Spotify   # Complete-Spotify appelle Add-FaitMaj
            if (-not $script:SpotifyEnCours) { Add-FaitMaj $false $UI.Statut.Text }
        }
        'Pilote' {
            if ($c.Logiciel) { Open-Logiciel $c.Logiciel; Add-FaitMaj $true "$($c.Logiciel.Nom) est ouvert : clique sur la mise à jour qu'il propose." }
            else { Open-Page $c.Page; Add-FaitMaj $true 'La page officielle est ouverte.' }
        }
        'Site' { Open-Page $c.Page; Add-FaitMaj $true 'Son site est ouvert : télécharge le fichier et mets-le à la place de l''ancien.' }
        default {
            Start-Winget @{ Id = $c.Id; Nom = $c.Nom; Cle = $c.Cle; Nouveau = $false }   # Complete-Winget appelle Add-FaitMaj
            if (-not $script:Installation) { Add-FaitMaj $false $UI.Statut.Text }
        }
    }
}

# Une mise à jour est finie, ou n'a pas marché : on la note, et on passe à la suivante.
function Add-FaitMaj([bool]$Ok, [string]$Texte) {
    $f = $script:FileMaj
    if (-not $f) { return }
    $c = $f.En
    $texte = "$Texte" -replace "^$([regex]::Escape($c.Nom)) : "
    if ($texte) { $texte = $texte.Substring(0, 1).ToUpper() + $texte.Substring(1) }
    $f.Faits += @{ Ok = $Ok; Ligne = $(if ($c.Genre -in 'Revo', 'Pilote', 'Site') { @{ Nom = $c.Nom; Detail = $(if ($Ok) { $texte }); Souci = $(if (-not $Ok) { $texte }) } } elseif ($Ok) { @{ Nom = $c.Nom; Avant = $c.Avant; Apres = $c.Apres } } else { @{ Nom = $c.Nom; Souci = $texte } }) }
    Step-FileMaj
}

function Complete-FileMaj {
    $f = $script:FileMaj
    $script:FileMaj = $null
    Update-Recherche
    $ok = @($f.Faits | Where-Object { $_.Ok }).Count
    $manque = $f.Total - $f.Faits.Count
    $texte = if (-not $f.Total) { '' } elseif ($ok -eq $f.Total) { 'Tout est fait.' } elseif ($manque) { "Arrêté avant la fin : il reste $manque mise$(if ($manque -gt 1) { 's' }) à jour." } else { 'Une partie seulement est faite : le reste se fait avec les boutons de chaque ligne.' }
    Set-Statut $texte
    if ($f.OptiMonor -and -not $f.Arret) {
        if (-not $f.Total) { return Start-MajApp }
        return Show-Fiche @{ Titre = 'Il reste Opti Monor'; Texte = "$texte L'application va se fermer, se remplacer, puis se rouvrir. Finis d'abord les installations encore ouvertes."; Lignes = @($f.Faits.Ligne); Valider = 'Mettre à jour Opti Monor'; Action = { Start-MajApp }; Fermer = 'Plus tard' }
    }
    if ($f.Faits) { Show-Fiche @{ Titre = 'Mises à jour'; Texte = $texte; Lignes = @($f.Faits.Ligne) } }
}

function Update-PiedToutMaj {
    $f = $script:FileMaj
    $n = $script:NombreMaj
    $UI.BoutonToutMaj.Visibility = if ($f -or $n) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonToutMaj.Content = if (-not $f) { if ($n -gt 1) { "Tout mettre à jour ($n)" } else { 'Mettre à jour' } } elseif ($f.Arret) { 'Arrêt après celui-ci' } else { "Arrêter ($($f.Rang) sur $($f.Total))" }
    $UI.BoutonToutMaj.IsEnabled = if ($f) { -not $f.Arret } else { -not $script:Recherche -and -not $script:RechercheUne -and -not $script:Installation -and -not $script:Reception }
}
function Connect-ToutMaj { $UI.BoutonToutMaj.Add_Click({ Invoke-ToutMaj }) }
