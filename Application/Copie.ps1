# Onglet Opti Monor, « Tes réglages » : garder une copie de ses profils et de ses choix dans un fichier, et la retrouver sur un autre PC ou après
# avoir réinstallé Windows. Chargé par Application.ps1.
# Le fichier est choisi par la personne et ne part nulle part. En le relisant, chaque valeur est contrôlée : il peut venir de quelqu'un d'autre.

$FichierAvantCopie = Join-Path $Donnees 'avant-copie.json'   # ce qu'il y avait ici avant d'avoir repris une copie
$TailleCopieMaximum = 5MB

# Les fenêtres de Windows. Les tests les remplacent.
function Select-NouvelleCopie {
    $choix = [Microsoft.Win32.SaveFileDialog]@{ Title = 'Où garder ta copie ?'; Filter = 'Copie d''Opti Monor (*.json)|*.json'; FileName = "Mes réglages Opti Monor $(Get-Date -Format 'yyyy-MM-dd').json"; InitialDirectory = [Environment]::GetFolderPath('MyDocuments') }
    if ($choix.ShowDialog($Fenetre)) { $choix.FileName }
}
function Select-Copie {
    $choix = [Microsoft.Win32.OpenFileDialog]@{ Title = 'Choisis ta copie'; Filter = 'Copie d''Opti Monor (*.json)|*.json'; CheckFileExists = $true; InitialDirectory = [Environment]::GetFolderPath('MyDocuments') }
    if ($choix.ShowDialog($Fenetre)) { $choix.FileName }
}

# ---------------------------------------------------------------- Garder ------

function New-Copie {
    $jeux = Get-ChoixJeux; $options = Read-Options; $origine = (Read-Suivi).Origine
    [ordered]@{
        Format    = 'CopieOptiMonor'; Version = 1
        Date      = (Get-Date).ToString('s'); Application = Get-VersionOptiMonor
        Langue    = [Langue]::Code   # celle des noms des profils de base
        Profils   = @{ Liste = @($script:Profils.Liste); Choix = $script:Profils.Choix; Modeles = @($script:Profils.Modeles) }
        Jeux      = @{ Choix = $jeux.Choix; Ajoutes = @($jeux.Ajoutes) }
        Apparence = $script:Apparence
        Options   = @{ RechercheAuto = [bool]$options.RechercheAuto; MajIgnorees = @(Get-MajIgnorees) }
        # Seulement ceux qui ont été changés ici.
        Reglages  = @($Rangees.Keys | Where-Object { $origine[$_] -and $Rangees[$_].Lu -in 'Active', 'Desactive' } | ForEach-Object { @{ Id = $_; Etat = $Rangees[$_].Lu } })
    }
}
function Save-Copie([string]$Fichier) { [IO.File]::WriteAllText($Fichier, (ConvertTo-Json -InputObject (New-Copie) -Depth 8), [Text.UTF8Encoding]::new($true)) }

# Rend une ligne à montrer dans une fiche, ou rien si c'est annulé.
function Save-MaCopie {
    $fichier = Select-NouvelleCopie
    if (-not $fichier) { return }
    try {
        Save-Copie $fichier
        if ($fichier.StartsWith("$DossierApplication\", [StringComparison]::OrdinalIgnoreCase)) { @{ Nom = 'Copie de tes réglages'; Souci = 'Elle est dans le dossier d''Opti Monor : elle partirait avec lui. Garde-la ailleurs.' }; return Set-Statut 'Copie gardée, mais dans le dossier d''Opti Monor : mets-la ailleurs, elle partirait avec lui.' }
        @{ Nom = 'Copie de tes réglages'; Detail = "Gardée : $(Split-Path $fichier -Leaf)." }; Set-Statut "Copie gardée : $(Split-Path $fichier -Leaf). Mets-la sur une clé USB ou dans ton espace en ligne avant de changer de PC."
    }
    catch { @{ Nom = 'Copie de tes réglages'; Souci = "Pas enregistrée : $($_.Exception.GetBaseException().Message)" }; Set-Statut "La copie n'a pas pu être enregistrée : $($_.Exception.GetBaseException().Message)" }
}

# ---------------------------------------------------------------- Relire ------

# Le même écran n'a pas le même numéro sur un autre PC, ni sur une autre prise : il se reconnaît à son modèle, s'il n'y en a qu'un comme lui.
function Get-ModeleEcran([string]$Id) { if ($Id -match '^\\\\\?\\DISPLAY#([^#]+)#') { $matches[1] } }
function Find-EcranIci([string]$Id, [string[]]$Pris) {
    if ($Cartes[$Id]) { return $Id }
    $modele = Get-ModeleEcran $Id
    $pareils = @(if ($modele) { $Cartes.Keys | Where-Object { $_ -notin $Pris -and (Get-ModeleEcran $_) -eq $modele } })
    if ($pareils.Count -eq 1) { $pareils[0] } else { $Id }
}

function Test-Nombre($Valeur, [long]$Minimum, [long]$Maximum) { $Valeur -is [ValueType] -and $Valeur -isnot [bool] -and $Valeur -ge $Minimum -and $Valeur -le $Maximum }

# Ce qui protège le PC ou l'ouvre à d'autres, et ce qui a un avertissement dans l'onglet Réglages (couper le Wi-Fi...) : jamais repris sans le dire.
function Test-Risque($Reglage, [string]$Voulu) { [bool]($Reglage.HorsPartage -or $Reglage.Defender -or $(if ($Voulu -eq 'Desactive') { $Reglage.AlerteDesactiver } else { $Reglage.AlerteActiver })) }

# Un profil lu dans une copie, ramené à ce qu'un profil a le droit de contenir. Rien s'il est inutilisable.
# Ce qui touche aux protections du PC est mis de côté dans $Proteges (Id du profil -> réglages) : la personne choisit.
function ConvertFrom-ProfilCopie($Lu, [hashtable]$Proteges) {
    if ($Lu.Mode -notin 'Jeu', 'Bureau' -or "$($Lu.Id)" -notmatch '^[0-9a-f]{8}$') { return }
    $p = Convert-Profil $Lu
    $p.Nom = ("$($Lu.Nom)" -replace '[\p{C}]+', '').Trim(); if ($p.Nom.Length -gt 30) { $p.Nom = $p.Nom.Substring(0, 30).Trim() }
    if (-not $p.Nom) { return }
    if ($null -ne $p.Souris.Frequence -and $p.Souris.Frequence -notin (@(0) + $FrequencesConnues)) { $p.Souris.Frequence = $NePasChanger }
    if (-not (Test-Nombre $p.Souris.Dpi 50 65000)) { $p.Souris.Dpi = $null }
    $pris = @($p.Ecrans.Liste | ForEach-Object { "$($_.Id)" })
    $p.Ecrans.Liste = @(foreach ($e in $p.Ecrans.Liste) {
            if (-not $e.Id) { continue }
            $e.Id = Find-EcranIci "$($e.Id)" $pris; $pris += $e.Id
            if ($Cartes[$e.Id]) { $e.Titre = $Cartes[$e.Id].Titre }
            if ("$($e.Resolution)" -notmatch '^\d{3,5}x\d{3,5}$') { $e.Resolution = $null }
            if ($null -ne $e.Frequence -and -not (Test-Nombre $e.Frequence 0 1000)) { $e.Frequence = $NePasChanger }
            if ($e.Hdr -isnot [bool]) { $e.Hdr = $null }
            $e
        })
    foreach ($cle in @($p.Alimentation.Keys)) {
        $bon = if ($cle -eq 'Mode') { "$($p.Alimentation[$cle])" -in $ModesPuissance.Keys } else { $cle -in 'Ecran', 'Veille' -and "$($p.Alimentation[$cle])" -match '^\d{1,5}(,\d{1,5})?$' }
        if (-not $bon) { $p.Alimentation.Remove($cle) }
    }
    $date = [datetime]::MinValue; if (-not [datetime]::TryParse("$($p.Date)", [Globalization.CultureInfo]::InvariantCulture, 'None', [ref]$date)) { $p.Date = $null }
    # Ces noms vont dans une ligne de commande : ni guillemet, ni séparateur.
    foreach ($partie in 'Applis', 'Taches', 'Services') {
        foreach ($nom in @($p.$partie.Keys)) { if ($nom -notmatch '^[^"|\p{C}]{1,260}$' -or $nom.EndsWith('\') -or ($partie -ne 'Services' -and $p.$partie[$nom] -notin 'Fermer', 'Garder', 'Rouvrir', 'Laisser')) { $p.$partie.Remove($nom) } elseif ($partie -eq 'Services') { $p.Services[$nom] = "$($p.Services[$nom])" } }
    }
    $cotes = @{}
    foreach ($id in @($p.Reglages.Etats.Keys)) {
        $r = $Rangees[$id].Reglage; $etat = $p.Reglages.Etats[$id]
        if ($r -and (Test-ReglagePartage $r) -and $etat -in 'Active', 'Desactive') { continue }
        if ($r -and (Test-ReglageProfil $r) -and $etat -in 'Active', 'Desactive') { $cotes[$r.Id] = $etat }
        $p.Reglages.Etats.Remove($id)
    }
    if ($cotes.Count) { $Proteges[$p.Id] = $cotes }
    if ($p.Lanceur -and $p.Lanceur -notin (Get-Lanceurs).Id) { $p.Lanceur = '' }
    $p
}

# @{ Erreur } ou @{ Date; Application; Profils; Choix; Modeles; Jeux; Ajoutes; Apparence; Options; Reglages; Protections; Proteges }
function Read-Copie([string]$Fichier) {
    try {
        if ([IO.FileInfo]::new($Fichier).Length -gt $TailleCopieMaximum) { throw 'trop gros' }
        $lu = [IO.File]::ReadAllText($Fichier) | ConvertFrom-Json
    }
    catch { $lu = $null }
    if ($lu.Format -ne 'CopieOptiMonor' -or -not (Test-Nombre $lu.Version 1 99)) { return @{ Erreur = 'Ce fichier n''est pas une copie faite par Opti Monor, ou il est abîmé.' } }
    if ($lu.Version -gt 1) { return @{ Erreur = 'Cette copie vient d''une version plus récente d''Opti Monor. Mets l''application à jour, puis recommence.' } }
    if (-not $Cartes.Count) { Show-Ecrans }
    $date = [datetime]::MinValue; [void][datetime]::TryParse("$($lu.Date)", [ref]$date)
    $c = @{ Date = $date; Application = "$($lu.Application)" -replace '[^\d.]'; Profils = @(); Choix = @{}; Jeux = @{}; Ajoutes = @(); Reglages = @(); Protections = @(); Proteges = @{} }
    foreach ($p in @($lu.Profils.Liste | Select-Object -First 100)) { $bon = try { ConvertFrom-ProfilCopie $p $c.Proteges } catch { }; if ($bon -and $bon.Id -notin @($c.Profils | ForEach-Object { $_.Id })) { $c.Profils += $bon } }
    Convert-NomsBase $c.Profils "$($lu.Langue)"
    $ids = @($c.Profils | ForEach-Object { $_.Id })
    foreach ($mode in 'Bureau', 'Jeu') { $id = "$($lu.Profils.Choix.$mode)"; if (@($c.Profils | Where-Object { $_.Id -eq $id -and $_.Mode -eq $mode })) { $c.Choix[$mode] = $id } }
    $c.Modeles = @($lu.Profils.Modeles | Where-Object { $_ -in (Get-Lanceurs).Id })
    $c.Ajoutes = @($lu.Jeux.Ajoutes | Where-Object { "$($_.Chemin)" -match '^[A-Za-z]:\\.+\.exe$' -and [IO.File]::Exists($_.Chemin) } | ForEach-Object { [pscustomobject]@{ Nom = "$($_.Nom)"; Chemin = "$($_.Chemin)" } })
    $choix = ConvertTo-Table $lu.Jeux.Choix
    foreach ($cle in $choix.Keys) { if ($choix[$cle] -in (@('aucun', '') + $ids)) { $c.Jeux[$cle] = "$($choix[$cle])" } }
    $c.Apparence = ConvertTo-Table $lu.Apparence
    $c.Options = @{ RechercheAuto = $lu.Options.RechercheAuto -ne $false; MajIgnorees = @($lu.Options.MajIgnorees | Where-Object { "$_" -match '^[\w.+ -]{1,60}$' }) }
    # Déjà dans cet état ici, ou absents de ce PC : rien à faire.
    foreach ($r in @($lu.Reglages)) {
        $ici = $Rangees["$($r.Id)"]
        if (-not $ici -or $r.Etat -notin 'Active', 'Desactive' -or $ici.Lu -in 'Absent', 'Verrouille', $r.Etat) { continue }
        $demande = @{ Id = $ici.Reglage.Id; Nom = $ici.Reglage.Nom; Voulu = $r.Etat }
        if (Test-Risque $ici.Reglage $r.Etat) { $c.Protections += $demande } else { $c.Reglages += $demande }
    }
    $c
}

# ------------------------------------------------------------- Retrouver ------

function Open-Copie {
    if ($script:Occupe -or $script:Essai) { return Set-Statut 'Encore un instant : un changement est en cours.' }
    if ($script:EnJeu) { return Set-Statut 'Repasse d''abord en Bureautique, puis recommence.' }
    if (-not (Confirm-Attente 'de reprendre une copie' { Open-Copie })) { return }
    $fichier = Select-Copie
    if (-not $fichier) { return }
    $copie = Read-Copie $fichier
    if ($copie.Erreur) { return Set-Statut $copie.Erreur }
    Show-Copie $copie
}

function Get-ProfilsRemplaces($Copie) { @($script:Profils.Liste | Where-Object { $ici = $_; @($Copie.Profils | Where-Object { $_.Id -eq $ici.Id -or ($_.Mode -eq $ici.Mode -and $_.Nom -eq $ici.Nom) }) }) }

function Show-Copie($Copie) {
    $etats = { param($liste) @($liste | ForEach-Object { "$($_.Nom) ($(Format-EtatReglage $_.Voulu))" }) }
    $remplaces = @(Get-ProfilsRemplaces $Copie)
    $dansProfils = @($Copie.Proteges.Values | ForEach-Object { $_.Keys } | Sort-Object -Unique | ForEach-Object { $Rangees[$_].Reglage.Nom })
    $parties = @(
        if ($Copie.Profils) { @{ Cle = 'Profils'; Coche = $true; Nom = "$($Copie.Profils.Count) profil$(if ($Copie.Profils.Count -gt 1) { 's' })"; Detail = "$(Format-NomsRestes @($Copie.Profils | ForEach-Object { "$($_.Nom)$(if ($_.Nom -ne $NomsModes[$_.Mode]) { " ($($NomsModes[$_.Mode]))" })" })).$(if ($remplaces) { " Ceux qui ont le même nom ici sont remplacés : $(Format-NomsRestes @($remplaces | ForEach-Object { $_.Nom }))." })$(if ($Copie.Jeux.Count) { " Avec le profil choisi pour chaque jeu." })" } }
        @{ Cle = 'Allure'; Coche = $true; Nom = 'Apparence et options'; Detail = 'Thème, transparence, et mises à jour laissées de côté.' }
        if ($Copie.Reglages) { @{ Cle = 'Reglages'; Coche = $true; Nom = 'Réglages de Windows'; Detail = "$(Format-NomsRestes (& $etats $Copie.Reglages))." } }
        if ($Copie.Protections -or $dansProfils) { @{ Cle = 'Protections'; Coche = $false; Nom = 'Réglages à risque'; Detail = (@(if ($Copie.Protections) { "$((& $etats $Copie.Protections) -join ', ')." }; if ($dansProfils) { "Dans les profils : $($dansProfils -join ', ')." }) -join ' '); Souci = 'Coche seulement si cette copie est bien la tienne.' } }
    )
    $script:CopieLue = @{ Copie = $Copie; Parties = $parties }
    Show-Fiche @{
        Titre   = 'Retrouver mes réglages'
        Texte   = "Copie$(if ($Copie.Date -gt [datetime]'2020-01-01') { " du $($Copie.Date.ToString('d MMMM yyyy', [Globalization.CultureInfo]'fr-FR'))" })$(if ($Copie.Application) { ", faite avec la version $($Copie.Application)" }). Décoche ce que tu ne veux pas. $(if ((Read-Barre).Jeux) { 'Comme « Changer de profil tout seul » est activé, les profils repris s''appliqueront dès qu''un jeu s''ouvrira ou se fermera.' } else { 'Un profil ne change rien tant qu''il n''est pas appliqué.' })"
        Lignes  = @(foreach ($p in $parties) { @{ Nom = $p.Nom; Detail = $p.Detail; Souci = $p.Souci; Controle = New-Bascule "Reprendre : $($p.Nom)" $p.Coche $p { param($p, $actif) $p.Coche = $actif } } })
        Valider = 'Retrouver'; Action = { Restore-Copie $script:CopieLue.Copie @($script:CopieLue.Parties | Where-Object { $_.Coche } | ForEach-Object { $_.Cle }) }; Fermer = 'Annuler'
    }
}

function Restore-Copie($Copie, [string[]]$Parties) {
    if (-not $Parties) { return }
    try {
        Save-Copie $FichierAvantCopie   # de quoi revenir en arrière
        if ('Profils' -in $Parties) { Restore-ProfilsCopie $Copie ('Protections' -in $Parties) }
        if ('Allure' -in $Parties) {
            Write-Json $FichierApparence $Copie.Apparence; $voulue = Read-Apparence   # ramenée à des valeurs possibles
            foreach ($cle in @($voulue.Keys)) { Set-Apparence $cle $voulue[$cle] }
            $o = Read-Options; foreach ($cle in $Copie.Options.Keys) { $o[$cle] = $Copie.Options[$cle] }; Save-Options $o; Update-Recherche
        }
    }
    catch { Write-Erreur $_; return Set-Statut "Ta copie n'a pas pu être reprise en entier : $($_.Exception.GetBaseException().Message)" }
    Set-Statut 'Ta copie est reprise. Ce qu''il y avait avant est gardé dans « Application\Donnees\avant-copie.json ».'
    $demandes = @(if ('Reglages' -in $Parties) { $Copie.Reglages }) + @(if ('Protections' -in $Parties) { $Copie.Protections })
    if ($demandes) { Start-Changements @($demandes | ForEach-Object { @{ Id = $_.Id; Voulu = $_.Voulu } }) }
}

function Restore-ProfilsCopie($Copie, [bool]$AvecProtections) {
    $p = $script:Profils; $jeux = Get-ChoixJeux
    if ($AvecProtections) { foreach ($profil in $Copie.Profils) { $cotes = $Copie.Proteges[$profil.Id]; foreach ($id in @($cotes.Keys)) { if ($id) { $profil.Reglages.Etats[$id] = $cotes[$id] } } } }
    foreach ($ancien in Get-ProfilsRemplaces $Copie) {
        $nouveau = $Copie.Profils | Where-Object { $_.Id -eq $ancien.Id } | Select-Object -First 1
        if (-not $nouveau) { $nouveau = $Copie.Profils | Where-Object { $_.Mode -eq $ancien.Mode -and $_.Nom -eq $ancien.Nom } | Select-Object -First 1 }
        # Ce qui désignait l'ancien désigne maintenant celui qui le remplace.
        foreach ($cle in @($jeux.Choix.Keys)) { if ($jeux.Choix[$cle] -eq $ancien.Id) { $jeux.Choix[$cle] = $nouveau.Id } }
        foreach ($mode in @($p.Choix.Keys)) { if ($p.Choix[$mode] -eq $ancien.Id) { $p.Choix[$mode] = $nouveau.Id } }
        $p.Liste = @($p.Liste | Where-Object { $_.Id -ne $ancien.Id })
    }
    $p.Liste = @($p.Liste) + @($Copie.Profils)
    foreach ($mode in $Copie.Choix.Keys) { $p.Choix[$mode] = $Copie.Choix[$mode] }
    foreach ($mode in 'Bureau', 'Jeu') { $possibles = @(Get-ProfilsMode $mode); if (-not $possibles) { $p.Liste += New-Profil $NomsModes[$mode] $mode; $possibles = @(Get-ProfilsMode $mode) }; if ($p.Choix[$mode] -notin $possibles.Id) { $p.Choix[$mode] = $possibles[0].Id } }
    $p.Modeles = @(@($p.Modeles) + $Copie.Modeles | Where-Object { $_ } | Select-Object -Unique)
    foreach ($cle in $Copie.Jeux.Keys) { $jeux.Choix[$cle] = $Copie.Jeux[$cle] }
    foreach ($a in $Copie.Ajoutes) {
        if (@($jeux.Trouves | Where-Object { Test-MotifJeu $a.Chemin $_.Motif })) { continue }
        $jeux.Ajoutes = @($jeux.Ajoutes) + $a
        $jeux.Trouves = @($jeux.Trouves) + (New-Jeu "exe:$((ConvertTo-Motif $a.Chemin).ToLower())" $a.Nom '' (ConvertTo-Motif $a.Chemin))
    }
    $script:ProfilVu = $null
    Save-Profils; Save-ChoixJeux
    Update-Profils; Update-Vue; Update-LignesAutomatique
}

function Connect-Copie {
    $LignesApplication.Garder = New-Ligne 'Garder une copie' 'Tes profils, l''apparence et les réglages de Windows que tu as changés, dans un fichier. Pour un nouveau PC, ou avant de réinstaller Windows.' (New-Bouton 'Enregistrer' $null { Save-MaCopie })
    $LignesApplication.Retrouver = New-Ligne 'Retrouver une copie' 'Tu vois ce qu''elle contient et tu choisis ce que tu reprends. Les logos des batteries et la taille de la barre se remettent dans leur onglet.' (New-Bouton 'Choisir le fichier' $null { Open-Copie })
    foreach ($cle in 'Garder', 'Retrouver') { [void]$UI.ListeCopie.Children.Add($LignesApplication[$cle].Bloc) }
}
