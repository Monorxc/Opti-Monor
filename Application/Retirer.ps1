# Onglet Opti Monor, « Retirer Opti Monor » : remet le PC comme avant, puis montre le dossier à supprimer. Chargé par Application.ps1.
# Rien n'est effacé tout seul : ni les profils, ni le dossier. Ce qui reste est toujours relu dans Windows, jamais supposé.
# Relancé en administrateur, il fait tout en une seule autorisation :
#   Retirer.ps1 -ServicesRemis "nom=Depart|..." -CompteRemis <fichier> -AppareilsCoupes "id|id" -AppareilsRemis "id|id" -ReglagesRemis "Id,Id" -SidRetrait <compte>
param([string]$ServicesRemis, [string]$CompteRemis, [string]$AppareilsCoupes, [string]$AppareilsRemis, [string]$ReglagesRemis, [string]$SidRetrait)

if ($MyInvocation.InvocationName -ne '.') {
    # Chacun à part : si l'un échoue, les autres sont faits quand même.
    $lancerRetrait = { param($fichier, $arguments) & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot $fichier) @arguments | Out-Null }
    if ($ServicesRemis) { & $lancerRetrait 'Services.ps1' @('-ServicesVoulus', $ServicesRemis, '-CompteServices', $CompteRemis) }
    $appareils = @(if ($AppareilsCoupes) { '-PeripheriquesCoupes', $AppareilsCoupes }) + @(if ($AppareilsRemis) { '-PeripheriquesRemis', $AppareilsRemis })
    if ($appareils) { & $lancerRetrait 'Peripheriques.ps1' $appareils }
    if ($ReglagesRemis) { & $lancerRetrait 'Moteur.ps1' @('-Retablir', $ReglagesRemis, '-Sid', $SidRetrait) }
    exit 0
}

$NomsRestes = [ordered]@{
    Reglages  = 'Réglages de Windows'
    Services  = 'Services'
    Appareils = 'Appareils'
    Programme = 'Programme en arrière-plan'
    Barre     = 'Taille de la barre des tâches'
    Liens     = 'Raccourcis'
}

# ------------------------------------------------------------ Ce qui reste ------

# À part, sans figer la fenêtre : @{ Services; Appareils; Spotify; Liens }. Les deux premiers : @{ Id; Nom; Avant; Voulu }, seulement ce qui n'est plus comme avant.
function Read-RestesWindows {
    $restes = @{ Services = @(); Appareils = @(); Redemarrer = @(); Spotify = $false; Liens = Read-Liens }
    $avant = Read-DepartsAvant
    $restes.Services = @(foreach ($n in $avant.Keys) {
            $actuel = Read-DepartService $n
            if ($actuel -and $actuel -ne $avant[$n]) { @{ Id = $n; Nom = $(try { (Get-Service -Name $n -ErrorAction Stop).DisplayName } catch { $n }); Avant = $actuel; Voulu = $avant[$n] } }
        })
    $origine = Read-OriginePeripheriques
    if ($origine.Count) { $restes.Appareils = @(foreach ($a in Read-Peripheriques) { if ($origine[$a.Id] -and $origine[$a.Id] -ne $a.Etat) { @{ Id = $a.Id; Nom = $a.Nom; Avant = $a.Etat; Voulu = $origine[$a.Id] } }; if ($origine[$a.Id] -and $a.Attente) { $restes.Redemarrer += $a.Nom } }) }
    $restes.Spotify = try { & { . (Join-Path $PSScriptRoot 'SpicetifyAuto.ps1'); function Write-Log { }; [IO.File]::Exists($SpotifyExe) -and (Get-AppsState (Join-Path $SpotifyDir 'Apps')) -eq 'Modifie' } } catch { $false }
    $restes
}

# Le programme des logos, des jeux et des icônes : ce qu'il fait encore.
function Get-RolesProgramme {
    $b = Read-Barre
    if ($b.Actif) { 'logos des batteries' }
    if ($b.Jeux) { 'profil qui change tout seul' }
    if ($b.Icones) { 'icônes toujours visibles' }
    if (Test-Raccourcis $b) { 'icône d''Opti Monor' }
    if ($b.Rig) { 'batterie du casque RIG' }
}

# Les parties où il reste quelque chose, avec le nom de chaque chose.
function Get-Restes($Windows) {
    $origine = (Read-Suivi).Origine
    $noms = @{
        Reglages  = @($Rangees.Keys | Where-Object { $origine[$_] } | ForEach-Object { $Rangees[$_].Reglage.Nom })
        Services  = @($Windows.Services | ForEach-Object { $_.Nom })
        Appareils = @($Windows.Appareils | ForEach-Object { $_.Nom })
        Programme = @(Get-RolesProgramme)
        Barre     = @(if ([IO.File]::Exists((Join-Path $DossierBarre 'TrayCompact.exe'))) { 'TrayCompact' })
        Liens     = @($PlacesLien.Keys | Where-Object { @($Windows.Liens.$_ | Where-Object { $_.Ici }) } | ForEach-Object { $PlacesLien[$_].Court })
    }
    foreach ($cle in $NomsRestes.Keys) { if ($noms[$cle]) { @{ Cle = $cle; Nom = $NomsRestes[$cle]; Noms = $noms[$cle] } } }
}
function Format-NomsRestes($Noms) { $l = @($Noms); if ($l.Count -gt 6) { "$($l[0..4] -join ', ') et $($l.Count - 5) autres" } else { $l -join ', ' } }

# ------------------------------------------------------------- Le choix ------

$TexteGarde = 'La souris, les écrans, l''alimentation, la carte graphique, les programmes au démarrage et les éléments de la barre gardent ce que tu as choisi : ce sont tes réglages, ils marchent sans Opti Monor.'

# $Passer : la personne veut continuer même si des valeurs d'avant le jeu attendent encore.
function Start-Retirer([bool]$Passer) {
    if ($script:Occupe -or $script:Essai) { return Set-Statut 'Encore un instant : un changement est en cours.' }
    if ($script:EnJeu) {
        return Show-Fiche @{
            Titre = 'Repasse d''abord en Bureautique'; Texte = 'Le mode Jeu est actif : des services sont en pause et des applis attendent d''être rouvertes. Reviens ici ensuite.'
            Valider = 'Repasser en Bureautique'; Action = { Show-Passage Bureau }; Fermer = 'Annuler'
        }
    }
    # Un profil de jeu s'est appliqué tout seul, ou une valeur d'avant n'a pas encore pu être remise : après, plus rien ne le ferait.
    $a = $script:Profils.Avant
    if (-not $Cartes.Count -and ($a.Ecrans.Count -or $a.Resolutions.Count -or $a.Hdr.Count)) { Show-Ecrans }
    if (-not $Passer -and ((Read-Partie) -or (Test-Avant))) {
        return Show-Fiche @{
            Titre = 'Repasse d''abord en Bureautique'; Texte = 'La souris, les écrans ou l''alimentation ont encore les valeurs de ton jeu. Repasse en Bureautique pour retrouver celles d''avant, puis reviens ici.'
            Valider = 'Repasser en Bureautique'; Action = { Show-Passage Bureau }; Autre = 'Continuer quand même'; ActionAutre = { Start-Retirer $true }; Fermer = 'Annuler'
        }
    }
    if (-not (Confirm-Attente 'de retirer Opti Monor' { Start-Retirer $true })) { return }
    $LignesApplication.Retirer.Droite.Children[0].IsEnabled = $false
    $script:CopieRetrait = $null; $script:ChoixRetrait = @()
    Set-Statut 'Je regarde ce qu''Opti Monor a changé…'
    Read-Apart Read-RestesWindows { param($lecture)
        $LignesApplication.Retirer.Droite.Children[0].IsEnabled = $true
        Set-Statut ''
        if ($lecture.Erreur) { return Set-Statut "Windows n'a pas répondu : $($lecture.Erreur)" }
        if (-not $UI.OngletApplication.IsChecked -or $UI.Fiche.Visibility -eq 'Visible') { return }   # parti ailleurs entre-temps : rien ne s'ouvre par-dessus
        $script:RestesWindows = $lecture.Lu | Select-Object -Last 1
        Show-Retirer @(Get-Restes $script:RestesWindows)
    }
}

function Show-Retirer($Restes) {
    if (-not $Restes) { return Show-FinRetrait @() }
    $script:RestesVus = $Restes
    # Le programme est dans le dossier à supprimer : il s'arrête dans tous les cas. Le reste marche aussi sans Opti Monor.
    $gardes = @($script:ChoixRetrait | Where-Object { -not $_.Coche } | ForEach-Object { $_.Cle })   # déjà décochés avant d'enregistrer une copie
    $script:ChoixRetrait = @(foreach ($r in $Restes) { @{ Cle = $r.Cle; Nom = $r.Nom; Coche = $r.Cle -notin $gardes } })
    Show-Fiche @{
        Titre   = 'Retirer Opti Monor'
        Texte   = "Voici ce qu'Opti Monor a changé et peut remettre comme avant. Décoche ce que tu veux garder. $TexteGarde"
        Lignes  = @(for ($i = 0; $i -lt $Restes.Count; $i++) {
                $c = $script:ChoixRetrait[$i]
                $noms = Format-NomsRestes $Restes[$i].Noms
                if ($c.Cle -eq 'Programme') { @{ Nom = $c.Nom; Detail = "Il s'arrête dans tous les cas : $noms." } }
                else { @{ Nom = $c.Nom; Detail = "$noms."; Controle = New-Bascule "Remettre : $($c.Nom)" $c.Coche $c { param($c, $actif) $c.Coche = $actif } } }
            }) + @($script:CopieRetrait | Where-Object { $_ })
        Valider = 'Remettre comme avant'; Action = { Start-Retrait @($script:ChoixRetrait | Where-Object { $_.Coche } | ForEach-Object { $_.Cle }) }; Fermer = 'Annuler'
        # Avant de remettre : la copie contient encore les réglages de Windows.
        Autre   = $(if (-not $script:CopieRetrait.Detail) { 'Garder une copie' }); ActionAutre = { $script:CopieRetrait = Save-MaCopie; Show-Retirer $script:RestesVus }
    }
}

# --------------------------------------------------------------- Remettre ------

function Start-Retrait([string[]]$Parties) {
    $script:Retrait = @{ Parties = $Parties; Soucis = @{}; Refus = $false }
    if ('Programme' -in $Parties) { try { Stop-Programme } catch { $script:Retrait.Soucis.Programme = $_.Exception.GetBaseException().Message } }
    if ('Reglages' -in $Parties) {
        $origine = (Read-Suivi).Origine
        $directs = @($Rangees.Keys | Where-Object { $origine[$_] -and -not $Rangees[$_].Reglage.Admin } | ForEach-Object { @{ Id = $_; Voulu = 'Origine' } })
        if ($directs) { $script:Retrait.Soucis.Reglages = Join-Soucis (Invoke-Changements $directs) }
    }
    if ('Liens' -in $Parties) { try { foreach ($p in $PlacesLien.Values) { Remove-Liens $p.Dossier } } catch { $script:Retrait.Soucis.Liens = $_.Exception.GetBaseException().Message } }
    if ('Barre' -notin $Parties) { return Start-RetraitAdmin }
    Set-Statut 'La barre des tâches reprend sa taille…'
    $script:Occupe = $true; Update-Pied   # ni fermeture ni autre changement avant la suite
    Start-TravailBarre 'Enlever' { param($probleme)
        $script:Occupe = $false; Update-Pied
        $probleme = "$($probleme | Select-Object -Last 1)"
        if (-not $probleme) { try { Set-DemarrageBarre $false } catch { $probleme = $_.Exception.GetBaseException().Message } }
        $script:Retrait.Soucis.Barre = $probleme
        Start-RetraitAdmin
    }
}
function Join-Soucis($Resultats) { @($Resultats | Where-Object { -not $_.Ok } | ForEach-Object { "$($_.Nom) : $($_.Message)" }) -join ' ; ' }

# Le programme relit son fichier chaque seconde : plus rien à faire, il s'arrête de lui-même.
function Stop-Programme {
    $b = Read-Barre
    if ($b.Icones) { Invoke-Icones 'rendre' }
    foreach ($cle in 'Actif', 'Jeux', 'Icones', 'Raccourcis', 'Rig') { $b[$cle] = $false }
    Save-Barre $b
    Set-Demarrage $false
    if (Get-CommandeDemarrage) { throw 'Windows le lance encore à chaque démarrage.' }
}

# Ce qui demande les droits administrateur, en une seule autorisation.
function Start-RetraitAdmin {
    $parties = $script:Retrait.Parties
    $origine = (Read-Suivi).Origine
    $arguments = ''
    if ('Services' -in $parties -and $script:RestesWindows.Services) {
        [IO.File]::Delete($FichierCompteServices)
        $arguments += " -ServicesRemis `"$(@($script:RestesWindows.Services | ForEach-Object { "$($_.Id)=$($_.Voulu)" }) -join '|')`" -CompteRemis `"$FichierCompteServices`""
    }
    if ('Appareils' -in $parties) {
        foreach ($sens in @{ Etat = 'Desactive'; Nom = 'AppareilsCoupes' }, @{ Etat = 'Active'; Nom = 'AppareilsRemis' }) {
            $ids = @($script:RestesWindows.Appareils | Where-Object { $_.Voulu -eq $sens.Etat } | ForEach-Object { $_.Id })
            if ($ids) { $arguments += " -$($sens.Nom) `"$($ids -join '|')`"" }
        }
    }
    if ('Reglages' -in $parties) {
        $ids = @($Rangees.Keys | Where-Object { $origine[$_] -and $Rangees[$_].Reglage.Admin })
        if ($ids) { [IO.File]::Delete($FichierResultat); $arguments += " -ReglagesRemis `"$($ids -join ',')`" -SidRetrait $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)" }
    }
    if (-not $arguments) { return Complete-Retrait }
    $lance = Start-Tache -Admin 'Tout revient comme avant. La virtualisation peut prendre quelques minutes.' "-File `"$(Join-Path $PSScriptRoot 'Retirer.ps1')`"$arguments" { param($p)
        # Parenthèses : ConvertFrom-Json envoie le tableau d'un bloc.
        if ([IO.File]::Exists($FichierResultat)) { $rate = Join-Soucis @(([IO.File]::ReadAllText($FichierResultat) | ConvertFrom-Json) | ForEach-Object { Read-Traduit $_ }); $script:Retrait.Soucis.Reglages = @($script:Retrait.Soucis.Reglages, $rate | Where-Object { $_ }) -join ' ; ' }
        Complete-Retrait
    }
    if (-not $lance) { $script:Retrait.Refus = $true; Complete-Retrait }
}

# Tout est relu dans Windows : ce qui n'a pas pu être remis est dit.
function Complete-Retrait {
    foreach ($c in $Rangees.Values) { $c.Voulu = $null }
    Reset-DefenderCache; Update-Etats
    if ('Barre' -in $script:Retrait.Parties) { Update-BarreTaches }
    Read-Apart Read-RestesWindows { param($lecture)
        if (-not $lecture.Erreur) {
            $script:RestesWindows = $lecture.Lu | Select-Object -Last 1
            # Revenu comme avant : plus rien à retenir.
            foreach ($f in @{ Fichier = $FichierDeparts; Restes = $script:RestesWindows.Services; Partie = 'Services' }, @{ Fichier = $FichierPeripheriques; Restes = $script:RestesWindows.Appareils; Partie = 'Appareils' }) {
                if ($f.Partie -notin $script:Retrait.Parties) { continue }
                $table = ConvertTo-Table (Read-JsonGarde $f.Fichier)
                foreach ($n in @($table.Keys)) { if ($n -notin @($f.Restes | ForEach-Object { $_.Id })) { $table.Remove($n) } }
                Write-Json $f.Fichier $table -Garder
            }
        }
        $attentes = @{ Reglages = @($Rangees.Values | Where-Object { $_.Attente } | ForEach-Object { $_.Reglage.Nom }); Appareils = @($script:RestesWindows.Redemarrer | Where-Object { $_ }) }
        $script:RedemarrerFin = [bool]@('Reglages', 'Appareils' | Where-Object { $_ -in $script:Retrait.Parties -and $attentes[$_] })
        $restes = @{}; foreach ($r in Get-Restes $script:RestesWindows) { $restes[$r.Cle] = $r.Noms }
        Show-FinRetrait @(foreach ($cle in $NomsRestes.Keys) {
                $souci = "$($script:Retrait.Soucis[$cle])"
                if ($cle -notin $script:Retrait.Parties) { if ($restes[$cle]) { @{ Nom = $NomsRestes[$cle]; Detail = "Gardé, comme tu l'as choisi : $(Format-NomsRestes $restes[$cle])." } } }
                elseif (-not $restes[$cle] -and -not $souci) { @{ Nom = $NomsRestes[$cle]; Detail = $(if ($cle -eq 'Programme') { 'Arrêté.' } elseif ($cle -eq 'Liens') { 'Enlevés.' } elseif ($attentes[$cle]) { "Comme avant au prochain redémarrage : $(Format-NomsRestes $attentes[$cle])." } else { 'Comme avant.' }) } }
                elseif (-not $restes[$cle]) { @{ Nom = $NomsRestes[$cle]; Souci = $souci } }
                elseif ($script:Retrait.Refus -and $cle -in 'Reglages', 'Services', 'Appareils') { @{ Nom = $NomsRestes[$cle]; Souci = "Autorisation refusée. Reste à remettre : $(Format-NomsRestes $restes[$cle])." } }
                else { @{ Nom = $NomsRestes[$cle]; Souci = "Pas remis : $(Format-NomsRestes $restes[$cle]).$(if ($souci) { " $souci" })" } }
            })
    }
}

# $Lignes : ce qui vient d'être fait. Vide : il n'y avait rien à remettre.
function Show-FinRetrait($Lignes) {
    $rates = @($Lignes | Where-Object { $_.Souci }).Count
    Set-Statut ''
    Update-Pied
    $script:LignesFin = $Lignes
    Show-Fiche @{
        Titre   = if ($rates) { 'Il reste quelque chose à remettre' } elseif ($Lignes) { 'C''est fait' } else { 'Il n''y a rien à remettre' }
        Texte   = "$(if ($rates) { 'Tu peux recommencer, ou continuer quand même. ' })Pour finir, supprime le dossier d'Opti Monor$(if ($Lignes -and $script:RedemarrerFin) { ' et redémarre le PC' }).$(if (-not $script:CopieRetrait.Detail) { ' Tes profils sont dedans : gardes-en une copie si tu comptes revenir.' })$(if ($script:RestesWindows.Spotify) { ' Spotify a encore ses thèmes : « Revenir au Spotify normal », dans l''onglet Applis, avant de supprimer le dossier.' })"
        Lignes  = @($Lignes) + @($script:CopieRetrait) | Where-Object { $_ }
        Valider = 'Fermer et montrer le dossier'; Action = { Show-Dossier (Join-Path $DossierApplication 'Opti Monor.exe'); Close-Application }
        Autre   = $(if ($rates) { 'Recommencer' } elseif (-not $script:CopieRetrait.Detail) { 'Garder une copie' })
        ActionAutre = if ($rates) { { Start-Retirer } } else { { $script:CopieRetrait = Save-MaCopie; Show-FinRetrait $script:LignesFin } }
        Fermer  = 'Garder Opti Monor'
    }
}

function Connect-Retirer {
    $LignesApplication.Retirer = New-Ligne 'Retirer Opti Monor' 'Remet le PC comme avant : réglages de Windows, services, appareils, programme en arrière-plan et barre des tâches. Tu choisis quoi, puis tu supprimes le dossier.' (New-Bouton 'Commencer' $null { Start-Retirer })
    [void]$UI.ListeRetirer.Children.Add($LignesApplication.Retirer.Bloc)
}
