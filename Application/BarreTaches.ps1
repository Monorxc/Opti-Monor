# Onglet Barre des tâches : les icônes à côté de l'horloge toujours visibles (Lanceur\Icones.cs), et la taille de la barre et des icônes.
# Pour les tailles, c'est TrayCompact qui travaille : un programme à part, fourni dans Lanceur\TrayCompact. Il se met en place tout seul au premier
# réglage, dans les programmes de l'utilisateur, car il doit continuer de tourner sans Opti Monor. Rien n'est fait tant que rien n'est réglé.

$FournisseurBarre = Join-Path $PSScriptRoot 'Lanceur\TrayCompact'
$DossierBarre = Join-Path $env:LOCALAPPDATA 'Programs\TrayCompact'
$RaccourciBarre = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\TrayCompact.lnk'
$NomBarre = 'TrayCompact'            # dans la liste de démarrage de Windows
$VersionReglable = [version]'1.2.2'  # la première qui se règle d'ici
# En pixels, comme dans TrayCompact. Icones : au moins 12 de moins que la barre, il s'en occupe.
$LimitesBarre = @{ Barre = 32, 64; Icones = 14, 32; Ecart = 18, 32 }
$OrigineBarre = @{ Ecart = 32; Barre = 48; Icones = 16; IconesEgales = 20; Meme = $false }
$script:TailleBarre = $null          # ce que TrayCompact affiche. Absente = $true tant qu'il n'est pas en place
$script:SuiteBarre = $null           # le réglage qui attend que TrayCompact soit en place : @{ Arguments; Texte }
$script:AttenteBarre = $null   # un curseur bouge encore

# ------------------------------------------- Points de contact avec Windows : les tests les remplacent ------

function Invoke-Icones([string]$Action) { [void](Invoke-Programme Batteries "icones $Action" 'Le réglage des icônes') }
function Test-Windows11 { [Environment]::OSVersion.Version.Build -ge 22000 }

function Read-ReglageBarre {
    $exe = Join-Path $DossierBarre 'TrayCompact.exe'
    if (-not [IO.File]::Exists($exe)) { return }
    $fichier = Join-Path $DossierBarre 'TrayCompact.ini'
    $b = ConvertFrom-ReglageBarre $(if ([IO.File]::Exists($fichier)) { [IO.File]::ReadAllText($fichier) })
    $b.Version = [version](Get-VersionExe $exe)
    $b.Ouvert = Test-TrayCompact
    $octets = (Get-ItemProperty -LiteralPath $CleAutorisations -ErrorAction SilentlyContinue).$NomBarre   # premier octet impair : coupé dans le Gestionnaire des tâches
    $b.Demarrage = [bool]((Get-ItemProperty -LiteralPath $CleDemarrage -ErrorAction SilentlyContinue).$NomBarre) -and -not ($octets -and $octets[0] % 2)
    $b
}
# Un fichier venu d'Internet garde une marque, même copié : Windows demanderait « Voulez-vous vraiment exécuter ce logiciel ? » à chaque réglage, et à
# chaque démarrage. TrayCompact est fourni avec Opti Monor : la marque est retirée de sa copie, et il est lancé directement, sans l'Explorateur.
function Unlock-Barre { Get-ChildItem -LiteralPath $DossierBarre -Filter 'TrayCompact*' -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue }
# À chaque ouverture : ceux d'Opti Monor, et le TrayCompact qui part avec Windows, même s'il a été mis en place ailleurs par une ancienne version.
function Unlock-Programmes {
    Unlock-Barre
    $dossiers = @((Join-Path $PSScriptRoot 'Lanceur'), $FournisseurBarre)
    if ("$((Get-ItemProperty -LiteralPath $CleDemarrage -Name $NomBarre -ErrorAction SilentlyContinue).$NomBarre)" -match '^"?([A-Za-z]:\\.+?\\TrayCompact\.exe)') { $dossiers += Split-Path $matches[1] }
    Get-ChildItem -LiteralPath $dossiers -File -ErrorAction SilentlyContinue | Where-Object { $_.Extension -in '.exe', '.dll' -and ($_.DirectoryName -in $dossiers[0..1] -or $_.Name -like 'TrayCompact*') } | Unblock-File -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath (Split-Path $PSScriptRoot) -Filter 'Opti Monor.exe' -File -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue
}
function Send-ReglageBarre([string]$Arguments) {
    Unlock-Barre
    [void][Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = Join-Path $DossierBarre 'TrayCompact.exe'; Arguments = $Arguments; UseShellExecute = $false })
}

function Set-DemarrageBarre([bool]$Actif) {
    if ($Actif) { Set-ItemProperty -LiteralPath $CleDemarrage -Name $NomBarre -Value "`"$(Join-Path $DossierBarre 'TrayCompact.exe')`" --background" }
    else { Remove-ItemProperty -LiteralPath $CleDemarrage -Name $NomBarre -ErrorAction SilentlyContinue }
    Remove-ItemProperty -LiteralPath $CleAutorisations -Name $NomBarre -ErrorAction SilentlyContinue
}

# Installe, met à jour ou enlève, sans figer la fenêtre. $Ensuite reçoit le problème rencontré, vide si tout va bien.
function Start-TravailBarre([string]$Quoi, [scriptblock]$Ensuite) {
    Start-Lecture {
        param($x)
        $ErrorActionPreference = 'Stop'
        $exe = Join-Path $x.Dossier 'TrayCompact.exe'
        # Comme Send-ReglageBarre : sans la question de Windows.
        $lancer = { param($arguments) Get-ChildItem -LiteralPath $x.Dossier -Filter 'TrayCompact*' -File | Unblock-File -ErrorAction SilentlyContinue
            [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $exe; Arguments = $arguments; UseShellExecute = $false }) }
        try {
            if ([IO.File]::Exists($exe)) {
                # --leave : il s'arrête sans rien changer à la barre. --quit : il remet d'abord celle de Windows.
                $p = & $lancer $(if ($x.Quoi -eq 'Enlever') { '--quit' } else { '--leave' })
                if (-not $p.WaitForExit(8000) -or $p.ExitCode) { throw 'TrayCompact ne s''est pas fermé. Ferme sa fenêtre puis réessaie.' }
                foreach ($essai in 1..30) { if (-not (Get-Process -Name TrayCompact -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })) { break }; Start-Sleep -Milliseconds 100 }
            }
            # Un module encore tenu par l'Explorateur ne s'efface pas : il partira la fois suivante, après un redémarrage de Windows.
            Get-ChildItem -LiteralPath $x.Dossier -Filter 'TrayCompact-*.dll' -ErrorAction SilentlyContinue | Remove-Item -ErrorAction SilentlyContinue
            if ($x.Quoi -eq 'Enlever') { foreach ($f in $exe, $x.Raccourci) { if ([IO.File]::Exists($f)) { Remove-Item -LiteralPath $f } }; return '' }
            [void][IO.Directory]::CreateDirectory($x.Dossier)
            Copy-Item -LiteralPath (Join-Path $x.Source 'TrayCompact.exe') -Destination $exe -Force
            foreach ($dll in Get-ChildItem -LiteralPath $x.Source -Filter 'TrayCompact-*.dll') { $cible = Join-Path $x.Dossier $dll.Name; if (-not [IO.File]::Exists($cible)) { Copy-Item -LiteralPath $dll.FullName -Destination $cible } }
            $lien = (New-Object -ComObject WScript.Shell).CreateShortcut($x.Raccourci)
            $lien.TargetPath = $exe; $lien.WorkingDirectory = $x.Dossier; $lien.Description = 'Taille de la barre des tâches et de ses icônes'; $lien.Save()
            # La première fois, la barre garde l'allure de Windows : rien ne change tant que tu n'as rien réglé.
            [void](& $lancer $(if ($x.Quoi -eq 'Installer') { '--profil 0' } else { '--background' }))
            foreach ($essai in 1..30) { if ([IO.File]::Exists((Join-Path $x.Dossier 'TrayCompact.ini'))) { break }; Start-Sleep -Milliseconds 100 }
            Start-Sleep -Milliseconds 600   # il note son réglage une demi-seconde après l'avoir changé
            ''
        }
        catch { $_.Exception.GetBaseException().Message }
    } @{ Quoi = $Quoi; Source = $FournisseurBarre; Dossier = $DossierBarre; Raccourci = $RaccourciBarre } $Ensuite
}

# --------------------------------------------------------------- Réglage ------

# Le fichier de TrayCompact : le réglage en cours, puis ses profils.
function ConvertFrom-ReglageBarre([string]$Texte) {
    $parties = @{}; $ici = @{}
    foreach ($ligne in $Texte -split '\r?\n') {
        if ($ligne -match '^\[(.+)\]\s*$') { $ici = @{}; $parties[$matches[1]] = $ici }
        elseif ($ligne -match '^(\w+)=(.*)$') { $ici[$matches[1]] = $matches[2].Trim().Trim('"') }
    }
    $nombre = { param($texte, $defaut) $n = 0; if ([int]::TryParse("$texte", [ref]$n)) { $n } else { $defaut } }
    $lire = { param($partie)
        $r = @{ Meme = (& $nombre $partie.MemeTaille 0) -ne 0; Ecart = & $nombre $partie.Ecart 24 }   # 24 : ce que TrayCompact prend sans rien de noté
        foreach ($cle in 'Barre', 'Icones', 'IconesEgales') { $r[$cle] = & $nombre $partie.$cle $OrigineBarre[$cle] }
        $r
    }
    $general = if ($parties.TrayCompact) { $parties.TrayCompact } else { @{} }
    $b = & $lire $general
    $b.Profils = @(for ($i = 1; $i -le (& $nombre $general.Profils 0) -and $parties["Profil $i"]; $i++) { $p = & $lire $parties["Profil $i"]; $p.Nom = $parties["Profil $i"].Nom; $p })
    $b.Profil = [math]::Max(0, [math]::Min((& $nombre $general.Profil 0), $b.Profils.Count))
    $b
}

function Test-BarreOrigine($Barre) { $Barre.Ecart -eq 32 -and $Barre.Barre -eq 48 -and $Barre.Icones -eq 16 -and -not $Barre.Meme }
function Format-Barre($Barre) { "Barre de $($Barre.Barre) pixels, icônes de $(if ($Barre.Meme) { $Barre.IconesEgales } else { $Barre.Icones }), écart de $($Barre.Ecart)." }

# Un curseur envoie une valeur par pixel : TrayCompact ne reçoit que la dernière.
function Set-Barre([string]$Cle, $Valeur) {
    $script:TailleBarre[$Cle] = $Valeur
    if (-not $script:AttenteBarre) {
        $script:AttenteBarre = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(180) }
        $script:AttenteBarre.Add_Tick({ $script:AttenteBarre.Stop(); Complete-Barre })
    }
    $script:AttenteBarre.Stop(); $script:AttenteBarre.Start()
}
# Ce qui est réglé se garde dans le profil choisi. TrayCompact fait pareil de son côté.
function Update-ProfilBarre { $b = $script:TailleBarre; if ($b.Profil) { foreach ($cle in $OrigineBarre.Keys) { $b.Profils[$b.Profil - 1][$cle] = $b[$cle] } } }
function Complete-Barre {
    $b = $script:TailleBarre
    if (-not $b) { return }
    Update-ProfilBarre
    Send-Barre "--regler $($b.Ecart) $($b.Barre) $(if ($b.Meme) { $b.IconesEgales } else { $b.Icones }) $([int]$b.Meme)" "$(Format-Barre $b)$(if ($b.Profil) { " Gardé dans « $($b.Profils[$b.Profil - 1].Nom) »." })"
}

# Au premier réglage, TrayCompact est mis en place ; s'il est plus vieux que celui d'Opti Monor, il est remplacé. Le réglage part juste après.
function Send-Barre([string]$Arguments, [string]$Texte) {
    $script:SuiteBarre = @{ Arguments = $Arguments; Texte = $Texte }
    if ($script:TravailBarre) { return }
    if ($script:TailleBarre.Absente) { return Invoke-TravailBarre Installer }
    if ((Get-VersionBarre) -gt $script:TailleBarre.Version) { return Invoke-TravailBarre MettreAJour }
    Complete-Envoi
}
function Complete-Envoi {
    $suite = $script:SuiteBarre; $script:SuiteBarre = $null
    try { Send-ReglageBarre $suite.Arguments; $script:TailleBarre.Ouvert = $true; Set-Statut $suite.Texte }
    catch { Set-Statut "La barre n'a pas pu être changée : $($_.Exception.GetBaseException().Message)" }
}

function Set-ProfilBarre($Numero) {
    $b = $script:TailleBarre
    $choisi = if ($Numero) { $b.Profils[$Numero - 1] } else { $OrigineBarre }
    foreach ($cle in $OrigineBarre.Keys) { $b[$cle] = $choisi[$cle] }
    $b.Profil = $Numero
    Send-Barre "--profil $Numero" "$(if ($Numero) { "Profil « $($choisi.Nom) » : " } else { 'Barre d''origine de Windows : ' })$((Format-Barre $b).Substring(0, 1).ToLower())$((Format-Barre $b).Substring(1))"
    Update-TailleBarre
}

function Set-IconesVisibles([bool]$Actif) {
    $b = Read-Barre
    try {
        Invoke-Icones $(if ($Actif) { 'montrer' } else { 'rendre' })
        $b.Icones = $Actif
        Save-Barre $b
        Set-Demarrage (Test-DemarrageVoulu $b)
        if ($Actif) { Start-Logos }   # c'est lui qui s'occupe des prochaines
        Set-Statut $(if (-not $Actif) { 'Les icônes redeviennent comme avant, visibles ou derrière la flèche.' } elseif (Test-Windows11) { 'Toutes les icônes restent visibles, même celles des prochains programmes.' } else { 'Toutes les icônes seront visibles à la prochaine ouverture de session.' })
    }
    catch { Set-Statut "Les icônes n'ont pas pu être changées : $($_.Exception.GetBaseException().Message)"; Update-Icones }
}

function Set-Raccourcis([bool]$Actif) {
    $b = Read-Barre
    $b.Raccourcis = $Actif
    try {
        Save-Barre $b
        Set-Demarrage (Test-DemarrageVoulu $b)
        if ($Actif) { Start-Logos }
        Set-Statut $(if ($Actif) { 'L''icône d''Opti Monor arrive à côté de l''horloge. Fais un clic droit dessus.' } else { 'L''icône d''Opti Monor est retirée.' })
    }
    catch { Set-Statut "L'icône n'a pas pu être changée : $($_.Exception.GetBaseException().Message)" }
    Update-Icones
}

# ------------------------------------------------------- Mettre en place, enlever ------

function Show-RisquesBarre {
    Show-Fiche @{
        Titre  = 'Comment la barre change de taille'
        Texte  = 'TrayCompact, un petit programme fourni avec Opti Monor, s''en charge. Il se met en place au premier réglage, s''ouvre avec Windows et tourne même quand Opti Monor est fermé.'
        Lignes = @(
            @{ Nom = 'Il charge un module dans l''Explorateur Windows'; Detail = 'C''est lui qui dessine la barre. Aucun fichier de Windows n''est modifié.' }
            @{ Nom = 'Une grande mise à jour de Windows peut lui faire perdre son effet'; Detail = 'La barre reprend alors sa taille d''origine, le temps d''une nouvelle version.' }
            @{ Nom = 'En cas de problème, il se coupe tout seul'; Detail = 'Si l''Explorateur s''arrête deux fois de suite, il laisse la barre de Windows et te prévient.' }
            @{ Nom = 'Un antivirus peut s''en méfier'; Detail = 'Il n''a pas de signature payante. Il ne touche à aucun jeu, mais on ne peut rien promettre pour chaque anti-triche.' }
        )
    }
}
function Show-EnleverBarre {
    Show-Fiche @{
        Titre = 'Enlever TrayCompact ?'; Texte = 'La barre des tâches reprend tout de suite sa taille d''origine. Tes profils de barre restent, si tu la règles à nouveau un jour.'
        Valider = 'Enlever'; Action = { Invoke-TravailBarre Enlever }; Fermer = 'Annuler'
    }
}
function Invoke-TravailBarre([string]$Quoi) {
    $script:TravailBarre = $Quoi
    Set-Statut $(switch ($Quoi) { Installer { 'La barre se prépare, ça prend une seconde ou deux...' } MettreAJour { 'TrayCompact se met à jour, ça prend une seconde ou deux...' } Enlever { 'TrayCompact s''en va...' } })
    if ($Quoi -eq 'Enlever') { Update-TailleBarre }   # sinon un curseur est peut-être encore sous la souris : on n'y touche pas
    Start-TravailBarre $Quoi {
        param($probleme)
        $quoi = $script:TravailBarre; $script:TravailBarre = ''
        $probleme = "$($probleme | Select-Object -Last 1)"
        if (-not $probleme -and $quoi -ne 'MettreAJour') { try { Set-DemarrageBarre ($quoi -eq 'Installer') } catch { Write-Erreur $_ } }
        $voulu = $script:TailleBarre
        Read-TailleBarre
        if ($probleme -or $quoi -eq 'Enlever') { $script:SuiteBarre = $null; Set-Statut $(if ($probleme) { "TrayCompact : $probleme" } else { 'TrayCompact est enlevé. La barre a repris sa taille d''origine.' }) }
        elseif ($script:SuiteBarre) {
            foreach ($cle in @($OrigineBarre.Keys) + 'Profil') { $script:TailleBarre[$cle] = $voulu[$cle] }   # ce qui a été demandé entre-temps
            Update-ProfilBarre
            Complete-Envoi
        }
        Update-TailleBarre
    }
}

# ----------------------------------------------------------------- Onglet ------

function Add-LigneBarre([string]$Liste, [string]$Titre, [string]$Detail, $Controles) { [void]$UI[$Liste].Children.Add((New-Ligne $Titre $Detail $Controles -Horizontal).Bloc) }

function Update-Icones {
    $UI.ListeIcones.Children.Clear()
    Add-LigneBarre ListeIcones 'Icône d''Opti Monor' 'À côté de l''horloge. Un clic ouvre Opti Monor. Un clic droit : passer en mode Jeu ou Bureautique, changer les Hz et les DPI de la souris, rechercher les mises à jour, quitter.' (New-Bascule 'Icône d''Opti Monor' (Test-Raccourcis (Read-Barre)) $null { param($rien, $actif) Set-Raccourcis $actif })
    Add-LigneBarre ListeIcones 'Toujours visibles' "Plus besoin de la flèche : toutes les icônes restent affichées, même celles des prochains programmes. Si tu en caches une ensuite, elle reste cachée.$(if (-not (Test-Windows11)) { ' Sur Windows 10, ça se voit à la prochaine ouverture de session.' })" (New-Bascule 'Icônes toujours visibles' (Read-Barre).Icones $null { param($rien, $actif) Set-IconesVisibles $actif })
    Add-LigneBarre ListeIcones 'Choisir une par une' 'Dans les réglages de Windows, à « Autres icônes de la barre d''état système ».' (New-Bouton 'Ouvrir ce réglage Windows' $null { Open-PageWindows 'ms-settings:taskbar' })
    Add-LigneBarre ListeIcones 'Logos des batteries' 'Leur taille, leur place et leurs écrans se règlent dans l''onglet Batteries.' (New-Bouton 'Ouvrir Batteries' $null { $UI.OngletBatteries.IsChecked = $true })
}

function Update-TailleBarre {
    $b = $script:TailleBarre
    $UI.ListeTaille.Children.Clear()
    if (-not (Test-Windows11)) { return Add-LigneBarre ListeTaille 'Taille de la barre et des icônes' 'Seulement sur Windows 11.' }
    $UI.ListeTaille.IsEnabled = -not $script:TravailBarre
    if ($b.Version -lt $VersionReglable -and (Get-VersionBarre) -lt $VersionReglable) { return Add-LigneBarre ListeTaille 'Taille de la barre et des icônes' 'Il manque le dossier Application\Lanceur\TrayCompact. Un antivirus l''a peut-être retiré.' }
    if ($b.Absente) { Add-LigneBarre ListeTaille 'Bouge un curseur, la barre suit' 'La première fois, ça prend une seconde ou deux. Tant que tu n''as rien réglé, la barre reste celle de Windows.' (New-Bouton 'Comment ça marche' $null { Show-RisquesBarre }) }
    else {
        $origine = -not $b.Profil -and (Test-BarreOrigine $b)
        $choix = @(@{ Texte = 'Windows d''origine'; Valeur = 0 }; for ($i = 1; $i -le $b.Profils.Count; $i++) { @{ Texte = $b.Profils[$i - 1].Nom; Valeur = $i } }; if (-not $b.Profil -and -not $origine) { @{ Texte = 'Sans profil'; Valeur = 'libre' } })
        $menu = New-Choix 'Profil de la barre' $choix $(if ($b.Profil) { $b.Profil } elseif ($origine) { 0 } else { 'libre' }) $null { param($rien, $numero) if ($numero -ne 'libre') { Set-ProfilBarre $numero } }
        Add-LigneBarre ListeTaille 'Profil de la barre' 'Ce que tu règles ci-dessous se garde dans le profil choisi.' $menu
    }
    $l = $LimitesBarre
    Add-LigneBarre ListeTaille 'Taille de la barre' '48 pixels dans Windows.' (New-Curseur 'Taille de la barre' $l.Barre[0] $l.Barre[1] $b.Barre 'px' { param($v) Set-Barre Barre $v })
    Add-LigneBarre ListeTaille 'Taille des icônes à côté de l''horloge' '16 pixels dans Windows. Elles gardent toujours un peu de place dans la barre.' (New-Curseur 'Taille des icônes' $l.Icones[0] $l.Icones[1] $(if ($b.Meme) { $b.IconesEgales } else { $b.Icones }) 'px' { param($v) Set-Barre $(if ($script:TailleBarre.Meme) { 'IconesEgales' } else { 'Icones' }) $v })
    Add-LigneBarre ListeTaille 'Écart entre ces icônes' 'La place donnée à chacune : 32 pixels dans Windows, 24 à sa sortie.' (New-Curseur 'Écart entre les icônes' $l.Ecart[0] $l.Ecart[1] $b.Ecart 'px' { param($v) Set-Barre Ecart $v })
    Add-LigneBarre ListeTaille 'Tout à la même taille' 'Les icônes de tes programmes prennent la taille de celles de l''horloge.' (New-Bascule 'Tout à la même taille' $b.Meme $null { param($rien, $actif) Set-Barre Meme $actif; Update-TailleBarre })
    if ($b.Absente) { return }
    Add-LigneBarre ListeTaille 'Garder ces tailles au démarrage de Windows' 'Sinon, la barre reprend sa taille d''origine au prochain démarrage.' (New-Bascule 'Garder ces tailles au démarrage de Windows' $b.Demarrage $null { param($rien, $actif)
            try { Set-DemarrageBarre $actif; $script:TailleBarre.Demarrage = $actif; Set-Statut $(if ($actif) { 'La barre gardera ces tailles à chaque démarrage.' } else { 'La barre reprendra sa taille d''origine au prochain démarrage.' }) }
            catch { Set-Statut "Ce choix n'a pas pu être enregistré : $($_.Exception.GetBaseException().Message)"; Update-BarreTaches } })
    $boutons = @(
        New-Bouton 'Ouvrir' $null { try { Send-ReglageBarre '' } catch { Set-Statut 'TrayCompact n''a pas été ouvert.' } }
        New-Bouton 'Enlever' $null { Show-EnleverBarre }
    )
    $detail = if (-not $b.Ouvert) { 'Il est fermé : la barre a sa taille d''origine. Change un réglage, ou ouvre-le, pour qu''il reprenne.' }
    else { "C'est lui, fourni avec Opti Monor, qui tient la barre à cette taille, même quand Opti Monor est fermé. Ouvre-le pour créer ou renommer tes profils de barre. Version $($b.Version)." }
    Add-LigneBarre ListeTaille 'TrayCompact' $detail $boutons
}

# La version fournie avec Opti Monor, vide si elle manque.
function Get-VersionBarre { $exe = Join-Path $FournisseurBarre 'TrayCompact.exe'; if ([IO.File]::Exists($exe)) { [version](Get-VersionExe $exe) } }

function Read-TailleBarre {
    $script:TailleBarre = Read-ReglageBarre
    if (-not $script:TailleBarre) { $script:TailleBarre = $OrigineBarre + @{ Profils = @(); Profil = 0; Version = $null; Ouvert = $false; Demarrage = $false; Absente = $true } }
}
function Update-BarreTaches { Read-TailleBarre; Update-TailleBarre }
function Show-BarreTaches { Unlock-Barre; Update-Icones; Update-Elements; if (-not $script:TravailBarre) { Update-BarreTaches } }
