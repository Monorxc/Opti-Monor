# Onglet Batteries : niveau des appareils sans fil, et leurs logos dans la barre des tâches de chaque écran.
# Chargé par Application.ps1. La lecture et les logos sont dans Lanceur\Batteries.exe ; ici, l'affichage et les options.

$ExeBatteries = Join-Path $PSScriptRoot 'Lanceur\Batteries.exe'
$FichierBarre = Join-Path $Donnees 'batteries.json'
$CleDemarrage = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
# Les choix faits dans l'onglet « Applications de démarrage » du Gestionnaire des tâches : premier octet impair = désactivé.
$CleAutorisations = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$NomDemarrage = 'Opti Monor Batteries'
# Logiciels qui affichent eux aussi des batteries. Clé = nom du processus, Demarrage = son nom dans la liste de démarrage de Windows, Exe = où il s'installe.
$AutresLogiciels = [ordered]@{
    BatteryHub             = @{ Nom = 'BatteryHub'; Demarrage = 'WirelessBattery'; Exe = { "$env:ProgramFiles\BatteryHub\BatteryHub.exe" } }
    'Battery Hub'          = @{ Nom = 'Battery Hub'; Demarrage = 'electron.app.Battery Hub'; Exe = { Get-ExeBatteryHub } }
    Cloud2BatteryMonitorUI = @{ Nom = 'HyperX Cloud 2 Battery Monitor'; Demarrage = 'Cloud2BatteryMonitor' }
}
$script:Batteries = $null          # dernière lecture, $null tant qu'il n'y en a pas eu
$script:ErreurBatteries = ''
$script:LectureBatteries = $null   # lecture en cours
$script:EssaiRig = @{ Etat = ''; Pourcent = 0; Charge = $false; Environ = $false }   # casque RIG : rien, attente, faux, ou le résultat de Rig.cs

$ModeleNiveau = @'
<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Width="180">
  <TextBlock x:Name="Niveau" FontFamily="Bahnschrift, Segoe UI" FontSize="22" TextAlignment="Right"/>
  <Border Height="6" CornerRadius="3" Margin="0,5,0,0" Background="{DynamicResource Trait}">
    <Border x:Name="Jauge" CornerRadius="3" HorizontalAlignment="Left"/>
  </Border>
</StackPanel>
'@

# Une carte : le dessin de l'appareil au milieu d'un anneau qui se vide, le pourcentage juste dessous.
$ModeleAnneau = @'
<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"
        Width="200" Margin="0,0,14,14" Padding="14,20,14,18" Background="{DynamicResource Panneau}" BorderBrush="{DynamicResource Trait}" BorderThickness="1" CornerRadius="14">
  <StackPanel x:Name="Contenu">
    <Grid x:Name="Anneau" Width="112" Height="112">
      <Ellipse Stroke="{DynamicResource Trait}" StrokeThickness="8"/>
      <Path x:Name="Jauge" StrokeThickness="8" StrokeStartLineCap="Round" StrokeEndLineCap="Round"/>
    </Grid>
    <TextBlock x:Name="Niveau" FontFamily="Bahnschrift, Segoe UI" FontSize="28" TextAlignment="Center" Margin="0,8,0,0"/>
    <TextBlock x:Name="Titre" FontWeight="SemiBold" TextAlignment="Center" TextWrapping="Wrap" Margin="0,6,0,0"/>
    <Border x:Name="EnCharge" Background="#2A6CCB5F" CornerRadius="9" Padding="10,1,10,3" HorizontalAlignment="Center" Margin="0,7,0,1" Visibility="Collapsed">
      <TextBlock x:Name="TexteCharge" FontSize="12.5" Foreground="{DynamicResource Charge}"/>
    </Border>
    <TextBlock x:Name="Detail" FontSize="12.5" TextAlignment="Center" TextWrapping="Wrap" Foreground="{DynamicResource Discret}" Margin="0,4,0,0"/>
  </StackPanel>
</Border>
'@

# ------------------------------------------- Points de contact avec Windows : les tests les remplacent ------

# Lit les batteries sans figer la fenêtre, puis appelle Complete-Batteries.
function Read-Batteries {
    if ($script:LectureBatteries) { return }   # déjà en cours
    if (-not (Test-Path -LiteralPath $ExeBatteries)) { return Complete-Batteries @() 'Il manque le fichier Application\Lanceur\Batteries.exe.' }
    try { $p = [Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $ExeBatteries; Arguments = 'lire'; UseShellExecute = $false; CreateNoWindow = $true; RedirectStandardOutput = $true; StandardOutputEncoding = [Text.Encoding]::UTF8 }) }
    catch { return Complete-Batteries @() $_.Exception.GetBaseException().Message }
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(100) }
    $script:LectureBatteries = @{ Processus = $p; Texte = $p.StandardOutput.ReadToEndAsync(); Minuteur = $minuteur; Debut = [datetime]::Now }
    $minuteur.Add_Tick({
            $l = $script:LectureBatteries
            $trop = ([datetime]::Now - $l.Debut).TotalSeconds -gt 8
            if (-not $l.Texte.IsCompleted -and -not $trop) { return }
            $l.Minuteur.Stop()
            $script:LectureBatteries = $null
            if ($l.Texte.IsCompleted -and -not $l.Texte.IsFaulted) { Complete-Batteries @(ConvertFrom-Batteries $l.Texte.Result) '' }
            else { try { $l.Processus.Kill() } catch { }; Complete-Batteries @() 'La lecture des batteries n''a pas répondu.' }
            $l.Processus.Dispose()
        })
    $minuteur.Start()
}

# Des logos lancés par une autre copie de l'application suivraient ses réglages à elle : ils laissent la place.
function Stop-AnciensLogos {
    Get-Process -Name Batteries -ErrorAction SilentlyContinue | Where-Object { $_.Product -eq 'Opti Monor' -and $_.Path -ne $ExeBatteries } | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(3000) }
}

# Sans effet s'ils tournent déjà.
function Start-Logos { Stop-AnciensLogos; [void][Diagnostics.Process]::Start([Diagnostics.ProcessStartInfo]@{ FileName = $ExeBatteries; UseShellExecute = $false }) }

# Le lancement avec Windows. Une tâche planifiée part dès l'ouverture de session, alors que la liste « Applications de démarrage » attend
# son tour, parfois une demi-minute. Si Windows refuse la tâche, les logos passent par cette liste.
function Get-Planificateur { $s = New-Object -ComObject Schedule.Service; $s.Connect(); $s.GetFolder('\') }
function Get-TacheLogos {
    $moi = [Security.SecurityElement]::Escape([Security.Principal.WindowsIdentity]::GetCurrent().Name)
    @"
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>Opti Monor</Author><Description>Affiche les batteries et l'icône d'Opti Monor dans la barre des tâches, et applique le profil des jeux. Se règle dans Opti Monor, onglets Batteries, Barre des tâches et Profils.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>$moi</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>$moi</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
  <Actions Context="Author"><Exec><Command>$([Security.SecurityElement]::Escape($ExeBatteries))</Command><Arguments>demarrage</Arguments></Exec></Actions>
</Task>
"@
}
function Set-Demarrage([bool]$Actif) {
    Remove-ItemProperty -LiteralPath $CleDemarrage -Name $NomDemarrage -ErrorAction SilentlyContinue   # l'ancienne façon de faire
    if (-not $Actif) { try { (Get-Planificateur).DeleteTask($NomDemarrage, 0) } catch { }; return }
    try { [void](Get-Planificateur).RegisterTask($NomDemarrage, (Get-TacheLogos), 6, $null, $null, 3) }   # 6 = créer ou remplacer, 3 = dans la session ouverte
    catch {
        Unblock-File -LiteralPath $ExeBatteries -ErrorAction SilentlyContinue   # sinon Windows demanderait à chaque démarrage s'il faut vraiment l'ouvrir
        Set-ItemProperty -LiteralPath $CleDemarrage -Name $NomDemarrage -Value "`"$ExeBatteries`" demarrage"
        Remove-ItemProperty -LiteralPath $CleAutorisations -Name $NomDemarrage -ErrorAction SilentlyContinue   # coupé un jour dans le Gestionnaire des tâches
    }
}
# Le programme que Windows lancera, vide s'il n'y en a pas.
function Get-CommandeDemarrage {
    try { return "$((Get-Planificateur).GetTask("\$NomDemarrage").Definition.Actions.Item(1).Path)" } catch { }
    ''
}

# Boutons au centre (Windows 11) : le début de la barre est vide.
function Test-BarreCentree { [Environment]::OSVersion.Version.Build -ge 22000 -and (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -ErrorAction SilentlyContinue).TaskbarAl -ne 0 }

# Windows peut n'afficher la barre que sur l'écran principal.
function Test-BarrePartout { (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' -ErrorAction SilentlyContinue).MMTaskbarEnabled -ne 0 }

function Read-AutresLogiciels {
    $demarrage = Get-ItemProperty -LiteralPath $CleDemarrage -ErrorAction SilentlyContinue
    $choix = Get-ItemProperty -LiteralPath $CleAutorisations -ErrorAction SilentlyContinue
    foreach ($cle in $AutresLogiciels.Keys) {
        $a = $AutresLogiciels[$cle]
        $commande = "$($demarrage.($a.Demarrage))"
        $processus = @(Get-Process -Name $cle -ErrorAction SilentlyContinue)[0]
        $exe = if ($commande -match '^\s*"([^"]+)"' -or $commande -match '^\s*(.+?\.exe)') { $matches[1] } elseif ($processus.Path) { $processus.Path } elseif ($a.Exe) { & $a.Exe }
        if (-not $processus -and -not ($exe -and [IO.File]::Exists($exe))) { continue }   # pas sur ce PC
        $octets = $choix.($a.Demarrage)
        @{ Cle = $cle; Nom = $a.Nom; Commande = $commande; Exe = $exe; Ouvert = [bool]$processus; Demarre = [bool]($commande -and -not ($octets -and $octets[0] % 2)) }
    }
}

# L'ouvre maintenant, ou le ferme.
function Set-AutreOuvert($Autre, [bool]$Ouvrir) {
    if (-not $Ouvrir) { Get-Process -Name $Autre.Cle -ErrorAction SilentlyContinue | ForEach-Object { $_.Kill(); [void]$_.WaitForExit(3000) }; return }
    $options = @{ FilePath = $Autre.Exe }
    if ($Autre.Commande -match '\.exe"?\s+(\S.*)$') { $options.ArgumentList = $matches[1] }
    Start-Process @options
}
# L'ouvre avec Windows, ou plus. Comme le Gestionnaire des tâches : sa ligne de démarrage reste en place, elle est seulement mise en pause.
function Set-AutreDemarrage($Autre, [bool]$Actif) {
    $nom = $AutresLogiciels[$Autre.Cle].Demarrage
    if (-not $Autre.Commande) { if ($Actif) { Set-ItemProperty -LiteralPath $CleDemarrage -Name $nom -Value "`"$($Autre.Exe)`"" } else { return } }
    $octets = New-Object byte[] 12
    $octets[0] = if ($Actif) { 2 } else { 3 }
    if (-not $Actif) { [BitConverter]::GetBytes([datetime]::Now.ToFileTime()).CopyTo($octets, 4) }
    if (-not (Test-Path -LiteralPath $CleAutorisations)) { [void](New-Item -Path $CleAutorisations) }
    Set-ItemProperty -LiteralPath $CleAutorisations -Name $nom -Value $octets -Type Binary
}

# Le récepteur du casque RIG a déjà été branché ici.
function Test-RigConnu { Test-Path -LiteralPath 'HKLM:\SYSTEM\CurrentControlSet\Enum\USB\VID_3285&PID_0A75' }
# Lui demande sa batterie, une fois. Tout est dans Lanceur\Rig.cs.
function Read-EssaiRig { & $ExeBatteries rig | ForEach-Object { $_ } }
function Open-DetailRig { Start-Process notepad.exe -ArgumentList "`"$(Join-Path $Donnees 'essai-rig.txt')`"" }

# ---------------------------------------------------------------- Lecture ------

# Une ligne par appareil : nom, type, niveau, en charge, minutes, source, heures restantes, en veille, niveau approximatif.
function ConvertFrom-Batteries([string]$Texte) {
    foreach ($ligne in $Texte -split '\r?\n' | Where-Object { $_ }) {
        $v = $ligne -split "`t"
        [pscustomobject]@{ Nom = $v[0]; Type = $v[1]; Pourcent = [int]$v[2]; Charge = $v[3] -eq '1'; Age = [int]$v[4]; Source = $v[5]; Heures = [int]$v[6]; Veille = $v[7] -eq '1'; Environ = $v[8] -eq '1' }
    }
}

function Complete-Batteries($Liste, [string]$Erreur) {
    if (-not $Erreur -or $null -eq $script:Batteries) { $script:Batteries = @($Liste | Where-Object { $_ }) }   # lecture ratée : les derniers niveaux restent
    $script:ErreurBatteries = $Erreur
    if ($UI.OngletBatteries.IsChecked) { Update-ListeBatteries }
    if ($UI.OngletAccueil.IsChecked) { Update-TuileBatteries }
}

# Les mêmes couleurs que dans la barre des tâches (Teinte, TeinteDessin et TeinteJauge dans Lanceur\Batteries.cs).
# Le pourcentage : vert en charge, rouge sous 15 %, orange sous 30 %, jaune jusqu'à 50 %.
function Get-TeinteBatterie($Batterie) {
    if ($Batterie.Charge -and -not $Batterie.Veille) { 'Charge' } elseif ($Batterie.Pourcent -lt 15) { 'Critique' } elseif ($Batterie.Pourcent -lt 30) { 'Basse' } elseif ($Batterie.Pourcent -le 50) { 'Moyenne' } else { 'Texte' }
}
# Au-dessus de 50 %, le dessin et la jauge sont bleus. En charge, le dessin est bleu aussi, mais la jauge reste verte.
function Get-TeinteJauge($Batterie) { $t = Get-TeinteBatterie $Batterie; if ($t -eq 'Texte') { 'Haute' } else { $t } }
function Get-TeinteDessin($Batterie) { $t = Get-TeinteJauge $Batterie; if ($t -eq 'Charge') { 'Haute' } else { $t } }

function Format-Age([int]$Minutes) {
    if ($Minutes -lt 2) { 'à l''instant' } elseif ($Minutes -lt 90) { "il y a $Minutes min" } elseif ($Minutes -lt 2880) { "il y a $([math]::Round($Minutes / 60)) h" } else { "il y a $([math]::Round($Minutes / 1440)) jours" }
}

function Format-Mesure($Batterie) {
    $etat = if ($Batterie.Veille) { 'Éteint ou en veille.' }
    elseif ($Batterie.Charge) { if ($Batterie.Pourcent -ge 100) { 'Chargé, sur son câble.' } else { 'En charge.' } }
    elseif ($Batterie.Heures) { "Encore $($Batterie.Heures) h environ." }
    "$etat $(Format-Source $Batterie)".Trim()
}
function Format-Source($Batterie) { "Lu par $($Batterie.Source) $(Format-Age $Batterie.Age)$(if ($Batterie.Environ) { ', niveau approximatif' })." }

# ---------------------------------------------------------------- Options ------

function Read-Barre {
    $b = @{ Actif = $false; Demarrage = $true; Prevenir = $true; Gauche = $false; Taille = $null; Masques = @(); Jeux = $false; Icones = $false; Raccourcis = $null; Rig = $false }   # Jeux : voir Automatique.ps1. Icones, Raccourcis : voir BarreTaches.ps1. Rig : son casque peut être lu
    if ($lu = Read-JsonGarde $FichierBarre) { $b.Actif = [bool]$lu.Actif; $b.Demarrage = $lu.Demarrage -ne $false; $b.Prevenir = $lu.Prevenir -ne $false; $b.Gauche = [bool]$lu.Gauche; $b.Taille = $lu.Taille; $b.Masques = @($lu.Masques | Where-Object { $_ }); $b.Jeux = [bool]$lu.Jeux; $b.Icones = [bool]$lu.Icones; $b.Raccourcis = $lu.Raccourcis; $b.Rig = $lu.Rig -eq $true }
    $b
}

# Le programme des logos relit ce fichier chaque seconde.
function Save-Barre($Barre) {
    Write-Json $FichierBarre -Garder @{ Actif = [bool]$Barre.Actif; Demarrage = [bool]$Barre.Demarrage; Prevenir = [bool]$Barre.Prevenir; Gauche = [bool]$Barre.Gauche; Taille = $Barre.Taille; Masques = [string[]]@($Barre.Masques); Jeux = [bool]$Barre.Jeux; Icones = [bool]$Barre.Icones; Raccourcis = $Barre.Raccourcis; Rig = [bool]$Barre.Rig }
}

# Le même programme affiche les logos, voit les jeux s'ouvrir, garde les icônes visibles et montre celle d'Opti Monor.
function Test-DemarrageVoulu($Barre) { ($Barre.Actif -and $Barre.Demarrage) -or $Barre.Jeux -or $Barre.Icones -or [bool]$Barre.Raccourcis }
# L'icône d'Opti Monor vient avec le reste, tant que personne ne l'a coupée.
function Test-Raccourcis($Barre) { if ($null -ne $Barre.Raccourcis) { [bool]$Barre.Raccourcis } else { $Barre.Actif -or $Barre.Jeux -or $Barre.Icones } }

function Set-LogosBarre([bool]$Actif) {
    $b = Read-Barre
    $b.Actif = $Actif
    try {
        Save-Barre $b
        Set-Demarrage (Test-DemarrageVoulu $b)
        if ($Actif) { Start-Logos } else { Stop-AnciensLogos }   # ceux de cette copie s'arrêtent tout seuls, en lisant le fichier
        Set-Statut $(if (-not $Actif) { 'Logos retirés de la barre des tâches.' } elseif ($b.Demarrage) { 'Les logos arrivent dans la barre des tâches. Ils reviendront à chaque démarrage de Windows.' } else { 'Les logos arrivent dans la barre des tâches.' })
    }
    catch { Set-Statut "Les logos n'ont pas pu être changés : $($_.Exception.Message)" }
    Update-Barres
}

function Set-DemarrageLogos([bool]$Actif) {
    $b = Read-Barre
    $b.Demarrage = $Actif
    Save-Barre $b
    try { Set-Demarrage (Test-DemarrageVoulu $b); Set-Statut $(if ($Actif) { 'Les logos s''afficheront dès l''ouverture de Windows.' } else { 'Les logos ne s''afficheront plus tout seuls au démarrage de Windows.' }) }
    catch { Set-Statut "Le démarrage des logos n'a pas pu être changé : $($_.Exception.Message)" }
}

function Set-LogosEcran([string]$Id, [bool]$Actif) {
    $b = Read-Barre
    $b.Masques = @($b.Masques | Where-Object { $_ -ne $Id }) + @(if (-not $Actif) { $Id })
    Save-Barre $b
    $titre = $Cartes[$Id].Titre
    Set-Statut $(if ($Actif) { "Logos affichés sur $titre." } else { "Logos masqués sur $titre." })
}

function Set-PlaceLogos([bool]$Gauche) {
    $b = Read-Barre
    $b.Gauche = $Gauche
    Save-Barre $b
    Set-Statut $(if ($Gauche) { 'Logos au début de la barre des tâches.' } else { 'Logos à côté de l''horloge.' })
}

# 0 : la taille des icônes à côté de l'horloge, même quand elle change. Sinon en pixels, comme Mini, Maxi et Origine dans Lanceur\Batteries.cs.
# Tant que rien n'est choisi, les logos suivent les icônes seulement si TrayCompact, qui les règle, est ouvert.
function Test-TrayCompact { [bool](Get-Process -Name TrayCompact -ErrorAction SilentlyContinue) }
function Get-TailleLogos($Barre) { if ($null -ne $Barre.Taille) { $Barre.Taille } elseif (Test-TrayCompact) { 0 } else { $TailleLogos.Depart } }
$TailleLogos = @{ Mini = 14; Maxi = 32; Depart = 20 }
function Set-TailleLogos([int]$Taille) {
    $b = Read-Barre
    $b.Taille = $Taille
    Save-Barre $b
    Set-Statut $(if ($Taille) { "Logos en $Taille pixels." } else { 'Logos à la même taille que les icônes de la barre des tâches.' })
}

function Set-Prevenir([bool]$Actif) {
    $b = Read-Barre
    $b.Prevenir = $Actif
    Save-Barre $b
    Set-Statut $(if ($Actif) { 'Windows te préviendra quand une batterie passe sous 15 %.' } else { 'Plus de message quand une batterie est faible.' })
}

# À l'ouverture : les logos reviennent s'ils s'étaient arrêtés. Si le dossier de l'application a été déplacé, Windows les cherche encore à l'ancien endroit.
function Repair-Demarrage {
    $b = Read-Barre
    if (-not $b.Actif -and -not $b.Jeux -and -not $b.Icones -and -not $b.Raccourcis) { return }
    try {
        if ($b.Actif -and ($b.Jeux -or $b.Icones -or $b.Raccourcis) -and -not $b.Demarrage) { Save-Barre $b }   # lancé par Windows, il n'attendait que ça pour montrer les logos
        Start-Logos
        if ((Test-DemarrageVoulu $b) -and (Get-CommandeDemarrage) -ne $ExeBatteries) { Set-Demarrage $true }
    }
    catch { Write-Erreur $_ }
}

# ----------------------------------------------------------------- Onglet ------

function New-LigneBatterie($b) {
    $niveau = [Windows.Markup.XamlReader]::Parse($ModeleNiveau)
    $niveau.FindName('Niveau').Text = "$($b.Pourcent) %"
    $niveau.FindName('Niveau').SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, (Get-TeinteBatterie $b))
    $niveau.FindName('Jauge').Width = 180 * [math]::Min(100, $b.Pourcent) / 100
    $niveau.FindName('Jauge').SetResourceReference([Windows.Controls.Border]::BackgroundProperty, (Get-TeinteJauge $b))
    $bloc = (New-Ligne $b.Nom (Format-Mesure $b) $niveau).Bloc
    $bloc.FindName('Contenu').Children.Insert(0, (New-Forme $b.Type 26 (Get-TeinteDessin $b) '0,0,16,0'))
    if ($b.Veille) { $bloc.FindName('Contenu').Opacity = 0.55 }
    $bloc
}

# L'arc de l'anneau, qui part du haut (centre 56, rayon 52). Un tour complet est un cercle : WPF ne sait pas le dessiner comme un arc.
function Get-Arc([double]$Pourcent) {
    $p = [math]::Max(1, $Pourcent)
    if ($p -ge 100) { return [Windows.Media.EllipseGeometry]::new([Windows.Point]::new(56, 56), 52, 52) }
    $angle = 2 * [math]::PI * $p / 100
    [Windows.Media.Geometry]::Parse("M56,4 A52,52 0 $([int]($p -gt 50)) 1 $([math]::Round(56 + 52 * [math]::Sin($angle), 2)),$([math]::Round(56 - 52 * [math]::Cos($angle), 2))")
}

function New-CarteBatterie($b) {
    $bloc = [Windows.Markup.XamlReader]::Parse($ModeleAnneau)
    $bloc.Uid = 'Ligne'   # pour la recherche
    $bloc.FindName('Jauge').Data = Get-Arc $b.Pourcent
    $bloc.FindName('Jauge').SetResourceReference([Windows.Shapes.Shape]::StrokeProperty, (Get-TeinteJauge $b))
    $forme = New-Forme $b.Type 46 (Get-TeinteDessin $b)
    $forme.HorizontalAlignment = 'Center'
    [void]$bloc.FindName('Anneau').Children.Add($forme)
    $bloc.FindName('Niveau').Text = "$($b.Pourcent) %"
    $bloc.FindName('Niveau').SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, (Get-TeinteBatterie $b))
    $bloc.FindName('Titre').Text = [Langue]::Lire($b.Nom)
    $bloc.FindName('Detail').Text = Format-Mesure $b
    if ($b.Charge -and -not $b.Veille) {
        $bloc.FindName('EnCharge').Visibility = 'Visible'
        $bloc.FindName('TexteCharge').Text = if ($b.Pourcent -ge 100) { 'Chargé' } else { 'En charge' }
        $bloc.FindName('Detail').Text = Format-Source $b   # le badge a déjà dit le reste
        $bloc.SetResourceReference([Windows.Controls.Border]::BorderBrushProperty, 'Charge')
    }
    if ($b.Veille) { $bloc.FindName('Contenu').Opacity = 0.55 }
    $bloc
}

function Set-VueBatteries([string]$Vue) {
    $o = Read-Options
    $o.VueBatteries = $Vue
    Save-Options $o
    Update-ListeBatteries
}

function Update-ListeBatteries {
    $enListe = (Read-Options).VueBatteries -eq 'Liste'
    $avant = $script:Affichage
    $script:Affichage = $true; $UI[$(if ($enListe) { 'VueListe' } else { 'VueCartes' })].IsChecked = $true; $script:Affichage = $avant
    $UI.CartesBatteries.Children.Clear()
    $UI.ListeBatteries.Children.Clear()
    foreach ($b in $script:Batteries) { if ($enListe) { [void]$UI.ListeBatteries.Children.Add((New-LigneBatterie $b)) } else { [void]$UI.CartesBatteries.Children.Add((New-CarteBatterie $b)) } }
    $UI.AucuneBatterie.Visibility = if ($script:Batteries -and -not $script:ErreurBatteries) { 'Collapsed' } else { 'Visible' }
    $UI.AucuneBatterie.Text = if ($null -eq $script:Batteries) { 'Lecture en cours...' } elseif ($script:ErreurBatteries) { "$($script:ErreurBatteries)$(if ($script:Batteries) { ' Voici les derniers niveaux connus.' })" } else { 'Aucune batterie trouvée. Allume tes appareils sans fil, puis clique sur « Actualiser ». Quelques marques ne sont pas encore lues.' }
}

function Update-Barres {
    $barre = Read-Barre
    $UI.ListeBarres.Children.Clear()
    $general = New-Ligne 'Afficher les logos' 'Un petit logo par appareil à côté de l''horloge, avec son pourcentage. Ils restent même quand Opti Monor est fermé.' (New-Bascule 'Afficher les logos dans la barre des tâches' $barre.Actif $null { param($rien, $actif) Set-LogosBarre $actif })
    [void]$UI.ListeBarres.Children.Add($general.Bloc)

    $bascule = New-Bascule 'Afficher les logos au démarrage de Windows' $barre.Demarrage $null { param($rien, $actif) Set-DemarrageLogos $actif }
    $bascule.IsEnabled = $barre.Actif
    [void]$UI.ListeBarres.Children.Add((New-Ligne 'Les afficher au démarrage de Windows' 'Ils apparaissent dès l''ouverture de session, avec les derniers niveaux connus, puis se mettent à jour.' $bascule).Bloc)

    if (Test-BarreCentree) {
        $bascule = New-Bascule 'Mettre les logos à gauche' $barre.Gauche $null { param($rien, $actif) Set-PlaceLogos $actif }
        $bascule.IsEnabled = $barre.Actif
        [void]$UI.ListeBarres.Children.Add((New-Ligne 'Les mettre à gauche' 'Au début de la barre, dans la place vide. Pratique si tu as souvent beaucoup de fenêtres ouvertes : près de l''horloge, ils cachent alors un bout du dernier bouton.' $bascule).Bloc)
    }

    $partout = Test-BarrePartout
    foreach ($id in $script:OrdreEcrans) {
        $c = $Cartes[$id]
        if (-not $c) { continue }
        if (-not $partout -and -not $c.Ecran.Principal) {
            $bouton = New-Bouton 'Ouvrir ce réglage Windows' $null { Start-Process 'ms-settings:taskbar' }
            $ligne = New-Ligne $c.Titre 'Windows n''affiche pas la barre des tâches sur cet écran. Coche « Afficher ma barre des tâches sur tous les affichages ».' $bouton
        }
        else {
            $bascule = New-Bascule "Logos sur $($c.Titre)" ($id -notin $barre.Masques) $id { param($ecran, $actif) Set-LogosEcran $ecran $actif }
            $bascule.IsEnabled = $barre.Actif
            $ligne = New-Ligne $c.Titre $c.Ecran.Nom $bascule
        }
        [void]$UI.ListeBarres.Children.Add($ligne.Bloc)
    }

    $taille = Get-TailleLogos $barre
    $bascule = New-Bascule 'Logos à la même taille que les icônes' (-not $taille) $null { param($rien, $actif) Set-TailleLogos $(if ($actif) { 0 } else { $TailleLogos.Depart }); Update-Barres }
    $bascule.IsEnabled = $barre.Actif
    [void]$UI.ListeBarres.Children.Add((New-Ligne 'Même taille que les icônes de la barre' 'Les logos suivent la taille des icônes à côté de l''horloge. Coupe cette ligne pour choisir toi-même.' $bascule).Bloc)
    if ($taille) {
        $curseur = New-Curseur 'Taille des logos' $TailleLogos.Mini $TailleLogos.Maxi $taille 'px' { param($taille) Set-TailleLogos $taille }
        $curseur.IsEnabled = $barre.Actif
        [void]$UI.ListeBarres.Children.Add((New-Ligne 'Taille des logos' 'De 14 à 32 pixels, sans jamais dépasser de la barre des tâches.' $curseur).Bloc)
    }

    $bascule = New-Bascule 'Prévenir quand une batterie est faible' $barre.Prevenir $null { param($rien, $actif) Set-Prevenir $actif }
    $bascule.IsEnabled = $barre.Actif
    [void]$UI.ListeBarres.Children.Add((New-Ligne 'Prévenir quand une batterie est faible' 'Une notification Windows sous 15 %, une seule fois par décharge.' $bascule).Bloc)
}

# Le casque RIG : personne n'a encore pu essayer sa lecture en vrai. On essaie une fois, la personne compare, et c'est elle qui dit de le garder.
$MotsRig = @{
    ''      = 'Son récepteur USB devrait pouvoir donner le niveau de la batterie, mais cette lecture n''a pas encore été essayée sur un vrai casque RIG. Allume ton casque, puis clique sur « Essayer » : son niveau est demandé, aucun réglage n''est changé.'
    attente = 'Question posée au casque...'
    absent  = 'Son récepteur USB n''est pas branché. Branche-le, allume le casque, puis réessaie.'
    occupe  = 'Un autre logiciel se sert du récepteur. Ferme-le, puis réessaie.'
    eteint  = 'Le récepteur répond, mais le casque est éteint. Allume-le, puis réessaie.'
    muet    = 'Le récepteur n''a pas répondu comme prévu, alors rien d''autre n''a été demandé. Le détail peut aider à comprendre pourquoi.'
    sans    = 'Le casque répond, mais il ne donne pas son niveau. Le détail peut aider à comprendre pourquoi.'
    faux    = 'Rien n''est affiché, puisque ce niveau n''était pas le bon. Le détail peut aider à comprendre pourquoi.'
}

function Update-Rig {
    $UI.ListeRig.Children.Clear()
    $UI.PartieRig.Visibility = if (Test-RigConnu) { 'Visible' } else { 'Collapsed' }
    if ($UI.PartieRig.Visibility -ne 'Visible') { return }
    $etat = $script:EssaiRig.Etat
    $ligne = if ((Read-Barre).Rig) {
        New-Ligne 'Lire la batterie du casque RIG' 'Toutes les quatre minutes environ. Coupe cette ligne pour ne plus rien lui demander.' (New-Bascule 'Lire la batterie du casque RIG' $true $null { param($rien, $actif) Set-Rig $actif })
    }
    elseif ($etat -eq 'lu') {
        $niveau = "$(if ($script:EssaiRig.Environ) { 'environ ' })$($script:EssaiRig.Pourcent) %$(if ($script:EssaiRig.Charge) { ', en charge' })"
        New-Ligne "Ton casque répond : $niveau" 'Appuie sur le bouton du casque et écoute sa voix. Elle dit à peu près la même chose ?' @((New-Bouton 'Oui, l''afficher' $null { Set-Rig $true } -Principal), (New-Bouton 'Non' $null { Set-Rig $false 'faux' })) -Horizontal
    }
    else {
        $essayer = New-Bouton $(if ($etat -in '', 'attente') { 'Essayer' } else { 'Réessayer' }) $null { Start-EssaiRig }
        $essayer.IsEnabled = $etat -ne 'attente'
        New-Ligne 'Lire la batterie du casque RIG' $MotsRig[$etat] $(if ($etat -in 'muet', 'sans', 'faux') { $essayer, (New-Bouton 'Voir le détail' $null { Open-DetailRig }) } else { $essayer }) -Horizontal
    }
    [void]$UI.ListeRig.Children.Add($ligne.Bloc)
}

function Start-EssaiRig {
    if ($script:EssaiRig.Etat -eq 'attente') { return }
    $script:EssaiRig = @{ Etat = 'attente' }
    Update-Rig
    Read-Apart Read-EssaiRig {
        param($lecture)
        $v = "$($lecture.Lu | Select-Object -Last 1)" -split "`t"
        $script:EssaiRig = if ($v.Count -eq 4 -and ($v[0] -eq 'lu' -or $MotsRig[$v[0]])) { @{ Etat = $v[0]; Pourcent = [int]$v[1]; Charge = $v[2] -eq '1'; Environ = $v[3] -eq '1' } } else { @{ Etat = 'muet' } }
        Update-Rig
    }
}

# Le programme des logos relit ce choix à chaque lecture.
function Set-Rig([bool]$Actif, [string]$Ensuite = '') {
    $b = Read-Barre
    $b.Rig = $Actif
    try { Save-Barre $b } catch { return Write-Erreur $_ }
    $script:EssaiRig = @{ Etat = $Ensuite }
    Set-Statut $(if ($Actif) { 'La batterie du casque RIG est affichée.' } else { 'Plus rien n''est demandé au casque RIG.' })
    Update-Rig
    if ($Actif) { Read-Batteries }
}

# Les autres logiciels de batterie installés. Rien n'est désinstallé.
function Update-AutresLogiciels { Stop-Lectures Read-AutresLogiciels; Show-AutresLogiciels @(Read-AutresLogiciels) }
function Show-AutresLogiciels($Autres) {
    $UI.ListeAutres.Children.Clear()
    foreach ($a in $Autres) {
        $detail = if ($a.Ouvert) { 'Ouvert. S''il affiche ses propres logos, tu les vois en double.' } else { 'Fermé.' }
        $bouton = New-Bouton $(if ($a.Ouvert) { 'Fermer' } else { 'Ouvrir' }) $a { param($autre) Invoke-AutreLogiciel $autre (-not $autre.Ouvert) }
        $ligne = New-Ligne $a.Nom $detail $bouton
        [void]$UI.ListeAutres.Children.Add($ligne.Bloc)
        $bascule = New-Bascule "Ouvrir $($a.Nom) au démarrage de Windows" $a.Demarre $a { param($autre, $actif) Invoke-AutreDemarrage $autre $actif }
        [void]$UI.ListeAutres.Children.Add((New-Ligne "Ouvrir $($a.Nom) au démarrage de Windows" '' $bascule).Bloc)
    }
    $UI.AutresBatteries.Visibility = if ($Autres) { 'Visible' } else { 'Collapsed' }
}

function Invoke-AutreLogiciel($Autre, [bool]$Ouvrir) {
    try {
        Set-AutreOuvert $Autre $Ouvrir
        Set-Statut $(if ($Ouvrir) { "$($Autre.Nom) est ouvert." } elseif ($Autre.Demarre) { "$($Autre.Nom) est fermé. Il se rouvrira au prochain démarrage de Windows, sauf si tu coupes la ligne du dessous." } else { "$($Autre.Nom) est fermé." })
    }
    catch { Set-Statut "$($Autre.Nom) n'a pas pu être changé : $($_.Exception.GetBaseException().Message)" }
    Update-AutresLogiciels
}

function Invoke-AutreDemarrage($Autre, [bool]$Actif) {
    try { Set-AutreDemarrage $Autre $Actif; Set-Statut $(if ($Actif) { "$($Autre.Nom) s'ouvrira avec Windows." } else { "$($Autre.Nom) ne s'ouvrira plus avec Windows." }) }
    catch { Set-Statut "$($Autre.Nom) n'a pas pu être changé : $($_.Exception.GetBaseException().Message)" }
    Update-AutresLogiciels
}

function Show-Batteries {
    if (-not $Cartes.Count) { Show-Ecrans }
    Update-ListeBatteries   # la dernière lecture tout de suite, la nouvelle dès qu'elle arrive
    Update-Rig
    Update-Barres
    $script:EcransBarres = "$($script:OrdreEcrans)"
    Open-Ecrans { if ($UI.OngletBatteries.IsChecked -and "$($script:OrdreEcrans)" -ne $script:EcransBarres) { Update-Barres } }   # un écran branché ou débranché entre-temps
    Read-Apart Read-AutresLogiciels { param($lecture) if ($lecture.Erreur) { throw $lecture.Erreur }; Show-AutresLogiciels $lecture.Lu }
    Read-Batteries
}

function Update-PiedBatteries { $UI.BoutonRelireBatteries.IsEnabled = -not $script:Occupe }

function Connect-Batteries {
    $UI.BoutonRelireBatteries.Add_Click({ Show-Batteries })
    foreach ($vue in 'Cartes', 'Liste') { $UI["Vue$vue"].Tag = $vue; $UI["Vue$vue"].Add_Checked({ param($source) if (-not $script:Affichage) { Set-VueBatteries $source.Tag } }) }
}
