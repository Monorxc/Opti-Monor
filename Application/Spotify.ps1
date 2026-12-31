# « Spotify personnalisé », dans les onglets Outils et Mises à jour : installer Spicetify et sa boutique Marketplace, les tenir à jour, ou revenir
# au Spotify normal. Chargé par Application.ps1. Le travail est fait par SpicetifyAuto.ps1, à part : la fenêtre reste libre, et rien ne part sans un clic.

$FichierSpotify = Join-Path $Donnees 'spotify.json'          # où en est SpicetifyAuto.ps1
$JournalSpotify = Join-Path $Donnees 'spotify.log'
$PageSpicetify = 'https://spicetify.app/'
$script:SpotifyEnCours = $null   # @{ Retour; Texte; Pid } pendant le travail. Pid : seulement s'il a été lancé avant l'ouverture de cette fenêtre
$MinuteurSpotify = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(400) }

function Format-VersionSpotify([string]$Version) { $Version -replace '\.g[0-9a-f]+$' }   # 1.3.14.3042.gfdd7fef95d9f

# Où il en est, d'après la dernière lecture du PC (Outils.ps1) et la dernière recherche : @{ Lu; Etat; Nouveau; Texte; Installee; Derniere }.
# Etat : Inconnu (le PC est en train d'être lu), Absent, Store (la version du Microsoft Store, que Spicetify gère mal), Normal (enlevé exprès), Parti (Spotify s'est mis à jour), Incomplet ou Pret.
function Get-EtatSpotify {
    $s = $script:OutilsPresents.Spicetify
    $lu = $script:Maj.Spicetify
    $etat = if (-not $s -and $script:Inventaire) { 'Inconnu' } elseif (-not $s -or (-not $s.Cli -and -not $s.Store)) { 'Absent' } elseif (-not $s.Spotify) { if ($s.Store) { 'Store' } else { 'Absent' } }
    elseif ($s.Apps -eq 'Modifie') { if ($s.Marketplace) { 'Pret' } else { 'Incomplet' } }
    elseif ($s.Apps -eq 'Origine' -and $s.BackupVersion) { if ($s.BackupVersion -ne $s.Spotify) { 'Parti' } else { 'Normal' } }
    else { 'Incomplet' }
    $versions = @(
        if ($s.Cli) { @{ Nom = 'Spicetify'; Ici = $s.Cli; Derniere = "$($lu.Version)" } }
        if ($s.Marketplace) { @{ Nom = 'Marketplace'; Ici = $s.Marketplace; Derniere = "$($lu.Marketplace)" } }
    )
    $neuves = @($versions | Where-Object { $_.Derniere -and (Test-PlusRecent $_.Derniere $_.Ici) })
    @{
        Cle       = 'Spicetify'; Lu = $s; Etat = $etat
        Installee = if ($s.Cli) { $s.Cli } else { '' }
        Neuves    = $neuves
        Nouveau   = $etat -eq 'Parti' -or ($etat -eq 'Pret' -and [bool]$neuves)
        Derniere  = if ($lu.Version -and (-not $lu.Erreur -or $neuves)) { "$($lu.Version)" } else { '' }
        Erreur    = "$($lu.Erreur)"
        Ici       = (@(if ($s.Spotify) { "Spotify $(Format-VersionSpotify $s.Spotify)" }) + @($versions | ForEach-Object { "$($_.Nom) $($_.Ici)" })) -join ', '
    }
}

function Format-EtatSpotify($Etat) {
    if ($script:SpotifyEnCours) { return "$($script:SpotifyEnCours.Texte)..." }
    if ($Etat.Etat -eq 'Inconnu') { return }
    switch ($Etat.Etat) {
        'Absent' { if ($Etat.Lu.Spotify) { "Spotify $(Format-VersionSpotify $Etat.Lu.Spotify) est là, sans personnalisation." }; return }
        'Store' { return 'Tu as le Spotify du Microsoft Store : Spicetify marche mal avec. Désinstalle-le d''abord, la version classique sera installée à la place.' }
        'Parti' { return "Spotify s'est mis à jour en $(Format-VersionSpotify $Etat.Lu.Spotify) et a perdu sa personnalisation. Tes thèmes et extensions sont gardés." }
        'Normal' { return "$($Etat.Ici). Spotify est dans sa version normale, tes thèmes et extensions sont gardés." }
        'Incomplet' { return "$($Etat.Ici). L'installation n'est pas finie." }
    }
    "$($Etat.Ici)$(if ($Etat.Neuves) { ". $((@($Etat.Neuves | ForEach-Object { "$($_.Nom) $($_.Derniere)" }) -join ' et ')) disponible$(if ($Etat.Neuves.Count -gt 1) { 's' })." } else { '.' })"
}

# Dans l'onglet Mises à jour : la même chose, avec le résultat de la recherche.
function Format-MajSpotify($Etat) {
    if (-not $script:SpotifyEnCours -and ($script:Recherche -or $script:RechercheUne.Cle -eq 'Spicetify')) { return "$($Etat.Ici). Recherche en cours..." }
    $texte = Format-EtatSpotify $Etat
    if ($script:SpotifyEnCours -or $Etat.Nouveau) { return $texte }
    if ($Etat.Derniere) { $texte -replace '\.$', ', à jour.' } elseif ($Etat.Erreur) { "$texte Recherche impossible : $($Etat.Erreur)." } else { "$texte Pas encore vérifié." }
}

function Get-ActionsSpotify($Etat, [switch]$MajSeule) {
    if (-not $MajSeule -and $Etat.Etat -eq 'Absent') { New-Bouton 'Site' $PageSpicetify { param($a) Open-Page $a } }
    $boutons = @(
        if (-not $MajSeule) {
            if ($Etat.Etat -eq 'Store') { New-Bouton 'Désinstaller des applis' $null { try { Start-Process -FilePath 'ms-settings:appsfeatures' } catch { Set-Statut 'Les paramètres de Windows n''ont pas été ouverts.' } } }
            if ($Etat.Etat -in 'Pret', 'Incomplet' -and $Etat.Lu.Apps -eq 'Modifie') { New-Bouton 'Revenir au Spotify normal' $null { Show-RetourSpotify } }
        }
        $texte = switch ($Etat.Etat) { 'Absent' { 'Installer' } 'Parti' { 'Remettre' } 'Normal' { 'Remettre' } 'Incomplet' { 'Finir l''installation' } 'Pret' { if ($Etat.Nouveau) { 'Mettre à jour' } } }
        if ($texte -and (-not $MajSeule -or $Etat.Nouveau)) { New-Bouton $texte $null { Show-Spotify } }
    )
    foreach ($b in $boutons) { $b.IsEnabled = -not $script:SpotifyEnCours -and -not $script:Installation }
    $boutons
    if (-not $MajSeule -and $Etat.Lu.Exe -and -not $script:SpotifyEnCours) { New-Bouton 'Ouvrir' $Etat.Lu.Exe { param($f) Open-Outil $f } }
}

function Test-SpotifyOuvert { $session = (Get-Process -Id $PID).SessionId; [bool](Get-Process -Name Spotify -ErrorAction SilentlyContinue | Where-Object { $_.SessionId -eq $session }) }

# Ce qui va se passer, avant de le faire.
function Show-Spotify {
    $e = Get-EtatSpotify
    $s = $e.Lu
    $neuf = $e.Etat -in 'Absent', 'Incomplet'
    Show-Fiche @{
        Titre   = switch ($e.Etat) { 'Absent' { 'Installer Spotify personnalisé ?' } 'Incomplet' { 'Finir l''installation ?' } 'Pret' { 'Mettre à jour Spotify personnalisé ?' } default { 'Remettre la personnalisation ?' } }
        Texte   = "$(if ($neuf) { 'Spicetify ajoute à Spotify une boutique gratuite, Marketplace, pour changer de thème et prendre des extensions. C''est un projet libre, qui n''est pas fait par Spotify : après une mise à jour de Spotify, il peut falloir quelques jours pour qu''il s''adapte. ' })$(if (Test-SpotifyOuvert) { 'Spotify va se fermer, puis se rouvrir. ' })Tu pourras revenir au Spotify normal quand tu veux."
        Lignes  = @(
            if (-not $s.Spotify) { @{ Nom = 'Spotify'; Detail = 'Pas sur ce PC : la version officielle sera installée, puis tu t''y connecteras.' } }
            if (-not $s.Cli) { @{ Nom = 'Spicetify'; Detail = 'Pris sur sa page GitHub officielle.' } }
            if (-not $s.Marketplace) { @{ Nom = 'Marketplace'; Detail = 'Pris sur sa page GitHub officielle.' } }
            foreach ($n in $e.Neuves) { @{ Nom = $n.Nom; Avant = $n.Ici; Apres = $n.Derniere } }
            if (-not $neuf -and -not $e.Neuves) { @{ Nom = 'Spotify'; Avant = 'version normale'; Apres = 'personnalisé' } }
        )
        Valider = if ($neuf) { 'Installer' } elseif ($e.Etat -eq 'Pret') { 'Mettre à jour' } else { 'Remettre' }; Action = { Start-Spotify }; Fermer = 'Annuler'
    }
}
function Show-RetourSpotify {
    Show-Fiche @{
        Titre   = 'Revenir au Spotify normal ?'
        Texte   = "$(if (Test-SpotifyOuvert) { 'Spotify va se fermer, puis se rouvrir. ' })Tes thèmes et extensions restent rangés : « Remettre » les ramènera."
        Lignes  = @(@{ Nom = 'Spotify'; Avant = 'personnalisé'; Apres = 'version normale' })
        Valider = 'Revenir'; Action = { Start-Spotify -Retour }; Fermer = 'Annuler'
    }
}

function Start-Spotify([switch]$Retour) {
    if ($script:SpotifyEnCours) { return }
    if ($script:Installation) { return Set-Statut "$($script:Installation.Nom) d'abord : une installation à la fois." }
    if (Test-NettoyageTemp) { return }
    if (Test-Admin) { return Set-Statut 'Opti Monor est ouvert en administrateur, et Spotify ne le supporte pas. Ferme-le, rouvre-le normalement, puis réessaie.' }
    New-DossierDonnees
    [IO.File]::Delete($FichierSpotify)
    # Fermé et déjà installé : on ne l'ouvre pas pour rien.
    $options = "$(if ($Retour) { '-Restore ' })$(if ($script:OutilsPresents.Spicetify.Spotify -and -not (Test-SpotifyOuvert)) { '-NoLaunch ' })"
    try { [void](Start-Fond 'SpicetifyAuto.ps1' "$options-StatusFile `"$FichierSpotify`" -LogPath `"$JournalSpotify`"" { Complete-Spotify } 3600) }
    catch { return Set-Statut "Spotify : $($_.Exception.Message)" }
    Watch-Spotify @{ Retour = [bool]$Retour; Texte = 'Je regarde ce qu''il y a à faire' }
    Set-Statut 'Spotify personnalisé : c''est parti. Tu peux continuer à te servir d''Opti Monor.'
}
# Compte comme une installation : winget et le nettoyage du dossier temporaire attendent la fin.
function Watch-Spotify($Travail) {
    $script:SpotifyEnCours = $Travail
    $script:Installation = @{ Cle = 'Spicetify'; Nom = 'Spotify personnalisé' }
    $MinuteurSpotify.Start()
    Update-Recherche
}
# À l'ouverture : lancé avant de fermer Opti Monor, il travaille peut-être encore.
function Resume-Spotify {
    $lu = Read-SuiviSpotify
    if ($lu.State -eq 'work' -and (Test-ProcessusOuvert $lu.Pid)) { Watch-Spotify @{ Retour = $lu.Text -match 'Spotify normal|normal Spotify'; Texte = $lu.Text; Pid = [int]$lu.Pid } }
}

function Read-SuiviSpotify { if ([IO.File]::Exists($FichierSpotify)) { try { Read-Traduit ([IO.File]::ReadAllText($FichierSpotify) | ConvertFrom-Json) } catch { } } }

# Pendant le travail : seulement le texte des deux lignes, sans toucher au reste de la fenêtre.
function Update-SuiviSpotify {
    $lu = Read-SuiviSpotify
    if ($script:SpotifyEnCours.Pid -and -not (Test-ProcessusOuvert $script:SpotifyEnCours.Pid)) { return Complete-Spotify }
    if (-not $script:SpotifyEnCours -or $lu.State -ne 'work') { return }
    $texte = $script:SpotifyEnCours.Texte = $lu.Text -replace ' \(spicetify .*\)$'
    if ($LignesOutils.Spicetify) { Set-Texte $LignesOutils.Spicetify.Etat "$texte..." }
    if ($LignesMaj.Spicetify) { Set-Detail $LignesMaj.Spicetify "$texte..." }
}
$MinuteurSpotify.Add_Tick({ Update-SuiviSpotify })

function Complete-Spotify {
    $MinuteurSpotify.Stop()
    $lu = Read-SuiviSpotify
    $retour = $script:SpotifyEnCours.Retour
    $script:SpotifyEnCours = $script:Installation = $null
    $script:Inventaire = $null; Start-Inventaire   # ce qui est sur le PC a changé
    Update-Recherche
    $texte = switch ("$($lu.State)") {
        'done' { if ($retour) { 'il est revenu à sa version normale.' } else { 'c''est prêt. La boutique Marketplace est dans le menu de Spotify.' } }
        'login' { 'Spotify est ouvert. Connecte-toi, attends une minute, puis clique encore sur « Installer » : il restera à ajouter la boutique.' }
        { $_ -in 'error', 'kept' } { "$($lu.Text)".TrimEnd('.') + '.' }   # kept : l'ancienne version reste, et marche toujours
        default { 'le travail s''est arrêté avant la fin. Réessaie.' }
    }
    Set-Statut "Spotify personnalisé : $texte"
    Add-FaitMaj ($lu.State -eq 'done') $UI.Statut.Text   # « Tout mettre à jour » passe au suivant
}
