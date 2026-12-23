# Onglet Barre des tâches : les icônes à côté de l'horloge toujours visibles (Lanceur\Icones.cs), et la taille de la barre et des icônes.
# Pour les tailles, c'est TrayCompact qui travaille : un programme à part, fourni dans Lanceur\TrayCompact. Il ne s'installe qu'au clic, dans les
# programmes de l'utilisateur, car il doit continuer de tourner sans Opti Monor.

$FournisseurBarre = Join-Path $PSScriptRoot 'Lanceur\TrayCompact'
$DossierBarre = Join-Path $env:LOCALAPPDATA 'Programs\TrayCompact'
$RaccourciBarre = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\TrayCompact.lnk'
$NomBarre = 'TrayCompact'            # dans la liste de démarrage de Windows
$VersionReglable = [version]'1.2.2'  # la première qui se règle d'ici
# En pixels, comme dans TrayCompact. Icones : au moins 12 de moins que la barre, il s'en occupe.
$LimitesBarre = @{ Barre = 32, 64; Icones = 14, 32; Ecart = 18, 32 }
$OrigineBarre = @{ Ecart = 32; Barre = 48; Icones = 16; IconesEgales = 20; Meme = $false }
$script:TailleBarre = $null          # ce que TrayCompact affiche, $null s'il n'est pas installé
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
function Send-ReglageBarre([string]$Arguments) { $p = @{ FilePath = Join-Path $DossierBarre 'TrayCompact.exe' }; if ($Arguments) { $p.ArgumentList = $Arguments }; Start-Process @p }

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
        try {
            if ([IO.File]::Exists($exe)) {
                # --leave : il s'arrête sans rien changer à la barre. --quit : il remet d'abord celle de Windows.
                $p = Start-Process -FilePath $exe $(if ($x.Quoi -eq 'Enlever') { '--quit' } else { '--leave' }) -PassThru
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
            Start-Process -FilePath $exe $(if ($x.Quoi -eq 'Installer') { '--profil 0' } else { '--background' })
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
function Complete-Barre {
    $b = $script:TailleBarre
    if (-not $b) { return }
    if ($b.Profil) { foreach ($cle in $OrigineBarre.Keys) { $b.Profils[$b.Profil - 1][$cle] = $b[$cle] } }   # TrayCompact fait pareil de son côté
    try {
        Send-ReglageBarre "--regler $($b.Ecart) $($b.Barre) $(if ($b.Meme) { $b.IconesEgales } else { $b.Icones }) $([int]$b.Meme)"
        $b.Ouvert = $true
        Set-Statut "$(Format-Barre $b)$(if ($b.Profil) { " Gardé dans « $($b.Profils[$b.Profil - 1].Nom) »." })"
    }
    catch { Set-Statut "La barre n'a pas pu être changée : $($_.Exception.GetBaseException().Message)" }
}

function Set-ProfilBarre($Numero) {
    $b = $script:TailleBarre
    $choisi = if ($Numero) { $b.Profils[$Numero - 1] } else { $OrigineBarre }
    try { Send-ReglageBarre "--profil $Numero" } catch { Set-Statut "Le profil n'a pas pu être appliqué : $($_.Exception.GetBaseException().Message)"; return Update-BarreTaches }
    foreach ($cle in $OrigineBarre.Keys) { $b[$cle] = $choisi[$cle] }
    $b.Profil = $Numero; $b.Ouvert = $true
    Set-Statut "$(if ($Numero) { "Profil « $($choisi.Nom) » : " } else { 'Barre d''origine de Windows : ' })$((Format-Barre $b).Substring(0, 1).ToLower())$((Format-Barre $b).Substring(1))"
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

# ------------------------------------------------------- Installer, enlever ------

function Show-InstallationBarre {
    Show-Fiche @{
        Titre   = 'Installer TrayCompact ?'
        Texte   = 'Ce petit programme, fourni avec Opti Monor, règle la barre des tâches. Il s''ouvre avec Windows et tourne même quand Opti Monor est fermé. La barre ne change pas tant que tu n''as rien choisi.'
        Lignes  = @(
            @{ Nom = 'Il charge un module dans l''Explorateur Windows'; Detail = 'C''est lui qui dessine la barre. Aucun fichier de Windows n''est modifié.' }
            @{ Nom = 'Une grande mise à jour de Windows peut lui faire perdre son effet'; Detail = 'La barre reprend alors sa taille d''origine, le temps d''une nouvelle version.' }
            @{ Nom = 'En cas de problème, il se coupe tout seul'; Detail = 'Si l''Explorateur s''arrête deux fois de suite, il laisse la barre de Windows et te prévient.' }
            @{ Nom = 'Un antivirus peut s''en méfier'; Detail = 'Il n''a pas de signature payante. Il ne touche à aucun jeu, mais on ne peut rien promettre pour chaque anti-triche.' }
        )
        Valider = 'Installer'; Action = { Invoke-TravailBarre Installer }; Fermer = 'Annuler'
    }
}
function Show-EnleverBarre {
    Show-Fiche @{
        Titre = 'Enlever TrayCompact ?'; Texte = 'La barre des tâches reprend tout de suite sa taille d''origine. Tes profils de barre restent, si tu le réinstalles un jour.'
        Valider = 'Enlever'; Action = { Invoke-TravailBarre Enlever }; Fermer = 'Annuler'
    }
}
function Invoke-TravailBarre([string]$Quoi) {
    $script:TravailBarre = $Quoi
    Set-Statut $(switch ($Quoi) { Installer { 'Installation de TrayCompact...' } MettreAJour { 'Mise à jour de TrayCompact...' } Enlever { 'TrayCompact s''en va...' } })
    Update-TailleBarre
    Start-TravailBarre $Quoi {
        param($probleme)
        $quoi = $script:TravailBarre; $script:TravailBarre = ''
        $probleme = "$($probleme | Select-Object -Last 1)"
        if (-not $probleme -and $quoi -ne 'MettreAJour') { try { Set-DemarrageBarre ($quoi -eq 'Installer') } catch { Write-Erreur $_ } }
        Set-Statut $(if ($probleme) { "TrayCompact : $probleme" } else { switch ($quoi) { Installer { 'TrayCompact est installé. Choisis un profil, ou règle la barre toi-même.' } MettreAJour { 'TrayCompact est à jour.' } Enlever { 'TrayCompact est enlevé. La barre a repris sa taille d''origine.' } } })
        $script:TailleBarre = Read-ReglageBarre
        Update-TailleBarre
    }
}

# ----------------------------------------------------------------- Onglet ------

function Add-LigneBarre([string]$Liste, [string]$Titre, [string]$Detail, $Controles) { [void]$UI[$Liste].Children.Add((New-Ligne $Titre $Detail $Controles -Horizontal).Bloc) }

function Update-Icones {
    $UI.ListeIcones.Children.Clear()
    Add-LigneBarre ListeIcones 'Toujours visibles' "Plus besoin de la flèche : toutes les icônes restent affichées, même celles des prochains programmes. Si tu en caches une ensuite, elle reste cachée.$(if (-not (Test-Windows11)) { ' Sur Windows 10, ça se voit à la prochaine ouverture de session.' })" (New-Bascule 'Icônes toujours visibles' (Read-Barre).Icones $null { param($rien, $actif) Set-IconesVisibles $actif })
    Add-LigneBarre ListeIcones 'Choisir une par une' 'Dans les réglages de Windows, à « Autres icônes de la barre d''état système ».' (New-Bouton 'Ouvrir ce réglage Windows' $null { Open-PageWindows 'ms-settings:taskbar' })
    Add-LigneBarre ListeIcones 'Logos des batteries' 'Leur taille, leur place et leurs écrans se règlent dans l''onglet Batteries.' (New-Bouton 'Ouvrir Batteries' $null { $UI.OngletBatteries.IsChecked = $true })
}

function Update-TailleBarre {
    $b = $script:TailleBarre
    $UI.ListeTaille.Children.Clear()
    if (-not (Test-Windows11)) { return Add-LigneBarre ListeTaille 'Taille de la barre et des icônes' 'Seulement sur Windows 11.' }
    $fournie = Get-VersionBarre
    if (-not $b) {
        $bouton = New-Bouton 'Installer' $null { Show-InstallationBarre } -Principal
        $bouton.IsEnabled = -not $script:TravailBarre -and $fournie
        return Add-LigneBarre ListeTaille 'Taille de la barre et des icônes' $(if ($fournie) { 'Une barre plus fine ou plus haute, des icônes plus petites ou plus grandes, moins de vide entre elles. TrayCompact, fourni avec Opti Monor, s''en charge.' } else { 'Il manque le dossier Application\Lanceur\TrayCompact. Un antivirus l''a peut-être retiré.' }) $bouton
    }
    $reglable = $b.Version -ge $VersionReglable
    if ($reglable) {
        $origine = -not $b.Profil -and (Test-BarreOrigine $b)
        $choix = @(@{ Texte = 'Windows d''origine'; Valeur = 0 }; for ($i = 1; $i -le $b.Profils.Count; $i++) { @{ Texte = $b.Profils[$i - 1].Nom; Valeur = $i } }; if (-not $b.Profil -and -not $origine) { @{ Texte = 'Sans profil'; Valeur = 'libre' } })
        $menu = New-Choix 'Profil de la barre' $choix $(if ($b.Profil) { $b.Profil } elseif ($origine) { 0 } else { 'libre' }) $null { param($rien, $numero) if ($numero -ne 'libre') { Set-ProfilBarre $numero } }
        Add-LigneBarre ListeTaille 'Profil de la barre' 'Ce que tu règles ci-dessous se garde dans le profil choisi.' $menu
        $l = $LimitesBarre
        Add-LigneBarre ListeTaille 'Taille de la barre' '48 pixels dans Windows.' (New-Curseur 'Taille de la barre' $l.Barre[0] $l.Barre[1] $b.Barre 'px' { param($v) Set-Barre Barre $v })
        Add-LigneBarre ListeTaille 'Taille des icônes à côté de l''horloge' '16 pixels dans Windows. Elles gardent toujours un peu de place dans la barre.' (New-Curseur 'Taille des icônes' $l.Icones[0] $l.Icones[1] $(if ($b.Meme) { $b.IconesEgales } else { $b.Icones }) 'px' { param($v) Set-Barre $(if ($script:TailleBarre.Meme) { 'IconesEgales' } else { 'Icones' }) $v })
        Add-LigneBarre ListeTaille 'Écart entre ces icônes' 'La place donnée à chacune : 32 pixels dans Windows, 24 à sa sortie.' (New-Curseur 'Écart entre les icônes' $l.Ecart[0] $l.Ecart[1] $b.Ecart 'px' { param($v) Set-Barre Ecart $v })
        Add-LigneBarre ListeTaille 'Tout à la même taille' 'Les icônes de tes programmes prennent la taille de celles de l''horloge.' (New-Bascule 'Tout à la même taille' $b.Meme $null { param($rien, $actif) Set-Barre Meme $actif; Update-TailleBarre })
        Add-LigneBarre ListeTaille 'Garder ces tailles au démarrage de Windows' 'Sinon, la barre reprend sa taille d''origine au prochain démarrage.' (New-Bascule 'Garder ces tailles au démarrage de Windows' $b.Demarrage $null { param($rien, $actif)
                try { Set-DemarrageBarre $actif; $script:TailleBarre.Demarrage = $actif; Set-Statut $(if ($actif) { 'La barre gardera ces tailles à chaque démarrage.' } else { 'La barre reprendra sa taille d''origine au prochain démarrage.' }) }
                catch { Set-Statut "Ce choix n'a pas pu être enregistré : $($_.Exception.GetBaseException().Message)"; Update-BarreTaches } })
    }
    $boutons = @(
        if ($fournie -and $fournie -gt $b.Version) { New-Bouton 'Mettre à jour' $null { Invoke-TravailBarre MettreAJour } -Principal:(-not $reglable) }
        New-Bouton 'Ouvrir' $null { try { Send-ReglageBarre '' } catch { Set-Statut 'TrayCompact n''a pas été ouvert.' } }
        New-Bouton 'Enlever' $null { Show-EnleverBarre }
    )
    foreach ($bouton in $boutons) { $bouton.IsEnabled = -not $script:TravailBarre }
    $detail = if (-not $reglable) { "Version $($b.Version) installée. Mets-le à jour pour régler la barre d'ici : ta barre et tes profils ne changent pas." }
    elseif (-not $b.Ouvert) { 'Il est fermé : la barre a sa taille d''origine. Change un réglage, ou ouvre-le, pour qu''il reprenne.' }
    else { "Version $($b.Version). Il tourne à part, avec son icône à côté de l'horloge. Ouvre-le pour créer ou renommer tes profils de barre." }
    Add-LigneBarre ListeTaille 'TrayCompact' $detail $boutons
}

# La version fournie avec Opti Monor, vide si elle manque.
function Get-VersionBarre { $exe = Join-Path $FournisseurBarre 'TrayCompact.exe'; if ([IO.File]::Exists($exe)) { [version](Get-VersionExe $exe) } }

function Update-BarreTaches { $script:TailleBarre = Read-ReglageBarre; Update-TailleBarre }
function Show-BarreTaches { Update-Icones; if (-not $script:TravailBarre) { Update-BarreTaches } }
