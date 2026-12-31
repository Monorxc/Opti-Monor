# Nettoyage du PC : reprend "Clean Up Tout-en-un.bat", étape par étape, avec un compte rendu.
#   Temp          vide Windows\Temp et le dossier temporaire de l'utilisateur, sauf ce qui a moins de 12 heures, puis Prefetch
#   Peripheriques retire les périphériques débranchés (sauf Bluetooth, pour garder les appairages)
#   Disque        nettoyage de disque de Windows, avec les cases enregistrées (réglage no 50)
# Chargé par Application.ps1 pour l'onglet, et relancé en administrateur pour nettoyer. Ce travail-là vit de son côté : pendant ce temps, on peut
# continuer à se servir d'Opti Monor, ou même le fermer. Le compte rendu, écrit au fur et à mesure, est leur seul lien.
param(
    [string]$Etapes,
    [string]$DossierTemp,   # celui de l'utilisateur : en administrateur, %TEMP% peut en désigner un autre
    [string]$Compte         # fichier du compte rendu
)

$CasesDisque = 50
$HeuresGardees = 12   # dans les dossiers temporaires : un programme ouvert peut encore se servir de ce qu'il vient d'y mettre

function Test-Reel([string]$Chemin) { -not ([IO.File]::GetAttributes($Chemin) -band [IO.FileAttributes]::ReparsePoint) }

# Un fichier sorti d'un ZIP garde sa vieille date de modification, un fichier repris sa vieille date de création : la plus récente compte.
function Test-Recent([string]$Chemin, [datetime]$Limite) { [IO.File]::GetLastWriteTimeUtc($Chemin) -gt $Limite -or [IO.File]::GetCreationTimeUtc($Chemin) -gt $Limite }

# Vide un dossier sans supprimer le dossier lui-même (il garde ses droits). Les fichiers utilisés, et ce qui est plus récent
# que $Limite, restent en place. Un lien vers un autre dossier est retiré, jamais suivi.
function Clear-Dossier([string]$Dossier, [datetime]$Limite = [datetime]::MaxValue) {
    $bilan = @{ Octets = [long]0; Gardes = 0; Recents = 0 }
    try { $contenu = [IO.Directory]::GetFileSystemEntries($Dossier) } catch { $bilan.Gardes++; return $bilan }
    foreach ($chemin in $contenu) {
        try {
            $recent = Test-Recent $chemin $Limite   # lu avant de vider : enlever un fichier change la date de son dossier
            if ([IO.Directory]::Exists($chemin)) {
                if (Test-Reel $chemin) {
                    $dedans = Clear-Dossier $chemin $Limite
                    $bilan.Octets += $dedans.Octets; $bilan.Gardes += $dedans.Gardes; $bilan.Recents += $dedans.Recents
                    if ($dedans.Gardes -or $dedans.Recents) { continue }
                }
                if ($recent) { $bilan.Recents++; continue }
                [IO.File]::SetAttributes($chemin, 'Directory')
                [IO.Directory]::Delete($chemin, $false)
            }
            elseif ($recent) { $bilan.Recents++ }
            else {
                $taille = ([IO.FileInfo]$chemin).Length
                [IO.File]::SetAttributes($chemin, 'Normal')
                [IO.File]::Delete($chemin)
                $bilan.Octets += $taille
            }
        }
        catch { $bilan.Gardes++ }
    }
    $bilan
}

# Ce que vider ce dossier libérerait, sans rien effacer. Un dossier énorme n'est compté qu'en partie : Complet le dit.
function Measure-Temp([string]$Dossier, [int]$Secondes = 10) {
    $limite = [datetime]::UtcNow.AddHours(-$HeuresGardees); $fin = [datetime]::UtcNow.AddSeconds($Secondes)
    $bilan = @{ Libere = [long]0; Garde = [long]0; Complet = $true }
    $pile = [Collections.Generic.Stack[string]]::new(); $pile.Push($Dossier)
    while ($pile.Count) {
        if ([datetime]::UtcNow -ge $fin) { $bilan.Complet = $false; break }
        try {
            foreach ($e in [IO.DirectoryInfo]::new($pile.Pop()).EnumerateFileSystemInfos()) {
                if ($e -is [IO.DirectoryInfo]) { if (-not ($e.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $pile.Push($e.FullName) } }
                elseif ($e.LastWriteTimeUtc -gt $limite -or $e.CreationTimeUtc -gt $limite) { $bilan.Garde += $e.Length }
                else { $bilan.Libere += $e.Length }
            }
        }
        catch { }   # interdit, ou effacé entre-temps
    }
    $bilan
}

function Format-Taille([long]$Octets) {
    if ($Octets -ge 1GB) { '{0:N1} Go' -f ($Octets / 1GB) } else { '{0:N0} Mo' -f ($Octets / 1MB) }
}

function Get-DossiersTemp([string]$Utilisateur) {
    # Garde-fou : seulement de vrais dossiers nommés "Temp", comme dans le .bat.
    $temp = @("$env:SystemRoot\Temp", $Utilisateur) | Where-Object { $_ -and (Split-Path $_ -Leaf) -eq 'Temp' -and (Test-Path -LiteralPath $_ -PathType Container) }
    @($temp) + @("$env:SystemRoot\Prefetch" | Where-Object { Test-Path -LiteralPath $_ }) | Select-Object -Unique
}

function Get-Debranches {
    Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object { -not $_.Present -and $_.InstanceId -notmatch '^(ROOT|HTREE|BTH[^\\]*)\\' }
}

function Test-CasesDisque {
    $cles = Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches' -ErrorAction SilentlyContinue
    [bool]($cles | Where-Object { $_.GetValue(('StateFlags{0:0000}' -f $CasesDisque)) -eq 2 })
}

# Les petits rapports d'écran bleu restent : l'onglet Événements y trouve le pilote en cause. Le gros MEMORY.DMP, lui, peut partir.
function Protect-Rapports([string]$Cases = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches') {
    $cle = "$Cases\System error minidump files"; $nom = 'StateFlags{0:0000}' -f $CasesDisque
    if ((Get-ItemProperty -LiteralPath $cle -ErrorAction SilentlyContinue).$nom -eq 2) { Set-ItemProperty -LiteralPath $cle -Name $nom -Value 0; '[OK] Rapports d''écran bleu gardés, pour l''onglet Événements' }
}

function Get-EspaceLibre { [math]::Round((Get-PSDrive $env:SystemDrive.Substring(0, 1)).Free / 1GB, 1) }

function Invoke-Nettoyage([string[]]$Liste, [string]$Utilisateur) {
    $avant = Get-EspaceLibre
    if ('Temp' -in $Liste) {
        '== Fichiers temporaires'
        foreach ($dossier in Get-DossiersTemp $Utilisateur) {
            # Prefetch n'appartient à aucun programme ouvert : Windows le refait tout seul.
            $b = if ((Split-Path $dossier -Leaf) -eq 'Temp') { Clear-Dossier $dossier ([datetime]::UtcNow.AddHours(-$HeuresGardees)) } else { Clear-Dossier $dossier }
            $gardes = @(if ($b.Recents) { "$($b.Recents) de moins de $HeuresGardees heures" }; if ($b.Gardes) { "$($b.Gardes) en cours d'utilisation" })
            "[OK] $dossier : $(Format-Taille $b.Octets) libérés$(if ($gardes) { ". Gardés : $($gardes -join ', ')" })"
        }
    }
    if ('Peripheriques' -in $Liste) {
        '== Périphériques débranchés'
        $trouves = @(Get-Debranches)
        foreach ($p in $trouves) { & pnputil.exe /remove-device $p.InstanceId | Out-Null }
        $restants = @(if ($trouves) { Get-Debranches })
        "[OK] $($trouves.Count - $restants.Count) retirés sur $($trouves.Count)"
        foreach ($p in $restants) { "[--] Non retiré : $($p.FriendlyName)" }
    }
    if ('Disque' -in $Liste) {
        '== Nettoyage de disque Windows'
        if (-not (Test-CasesDisque)) { Start-Process cleanmgr.exe -ArgumentList "/sageset:$CasesDisque" -Wait }   # premier usage : choix des cases
        Protect-Rapports
        if (Test-CasesDisque) {
            Start-Process cleanmgr.exe -ArgumentList "/sagerun:$CasesDisque" -Wait
            '[OK] Terminé'
        }
        else { '[!] Aucune case cochée : rien n''a été nettoyé' }
    }
    "ESPACE $avant $(Get-EspaceLibre)"
}

# ----------------------------------------------------------------- Onglet ------

$FichierNettoyage = if ($Donnees) { Join-Path $Donnees 'nettoyage.txt' }
$MinuteurNettoyage = if ($Donnees) { [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(1) } }
$script:NettoyageEnCours = $null   # @{ Processus; Debut }. Processus : absent s'il a été lancé avant l'ouverture de cette fenêtre
$CasesNettoyage = [ordered]@{ NettoyerTemp = 'Temp'; NettoyerPeripheriques = 'Peripheriques'; NettoyerDisque = 'Disque' }

function Start-Nettoyage {
    $choix = @($CasesNettoyage.Keys | Where-Object { $UI[$_].IsChecked } | ForEach-Object { $CasesNettoyage[$_] })
    if (-not $choix -or $script:NettoyageEnCours -or $script:Occupe) { return }
    if ($script:Installation) { return Set-Statut 'Une installation est en cours : attends sa fin, elle se sert du dossier temporaire.' }
    New-DossierDonnees
    if (Test-Path -LiteralPath $FichierNettoyage) { Remove-Item -LiteralPath $FichierNettoyage -Force }
    $temp = (Get-Item -LiteralPath $env:TEMP -Force).FullName   # chemin complet, pas "C:\Users\PRENOM~1"
    $arguments = "-File `"$(Join-Path $PSScriptRoot 'Nettoyage.ps1')`" -Etapes `"$($choix -join ',')`" -DossierTemp `"$temp`" -Compte `"$FichierNettoyage`""
    try { $processus = Start-Autorise @{ FilePath = 'powershell.exe'; PassThru = $true; WindowStyle = 'Hidden'; ArgumentList = "-NoProfile -ExecutionPolicy Bypass $arguments" } }
    catch { return Set-Statut 'Autorisation administrateur refusée : rien n''a été nettoyé.' }
    try { [void]$processus.Handle } catch { }   # garde l'accès au processus après sa fin
    Set-Statut 'Nettoyage lancé. Tu peux continuer à te servir d''Opti Monor.'
    Watch-Nettoyage $processus
}

# Dit d'avance ce que ça donnerait : juste après une grosse installation, presque tout est trop récent. Windows\Temp et Prefetch ne se lisent qu'en administrateur : pas comptés.
function Show-TailleTemp {
    if ($script:NettoyageEnCours) { return }
    $temp = (Get-Item -LiteralPath $env:TEMP -Force).FullName
    if ($temp -notin (Get-DossiersTemp $temp)) { return }   # un autre nom que « Temp » : il n'est pas vidé
    Read-Apart Measure-Temp { param($lecture)
        $m = $lecture.Lu | Select-Object -First 1
        $UI.TailleTemp.Visibility = if ($m) { 'Visible' } else { 'Collapsed' }
        if ($m) { $UI.TailleTemp.Text = "Ton dossier temporaire : $(if ($m.Complet -and $m.Libere -lt 1MB) { 'rien' } else { "$(if ($m.Complet) { 'environ' } else { 'au moins' }) $(Format-Taille $m.Libere)" }) à libérer$(if ($m.Garde -ge 1MB) { ", $(Format-Taille $m.Garde) de moins de $HeuresGardees heures à garder" })." }
    } @($temp)
}

function Watch-Nettoyage($Processus) {
    $script:NettoyageEnCours = @{ Processus = $Processus; Debut = [datetime]::Now }
    $MinuteurNettoyage.Start()
    Update-SuiviNettoyage
}

# Où en est le compte rendu : @{ Lignes; Etape; Fini; Pid; Date }, ou rien s'il n'existe pas encore.
function Read-Nettoyage {
    if (-not [IO.File]::Exists($FichierNettoyage)) { return }
    try {
        $lecteur = [IO.StreamReader]::new([IO.File]::Open($FichierNettoyage, 'Open', 'Read', 'ReadWrite, Delete'), [Text.Encoding]::UTF8)   # l'autre est peut-être en train d'écrire
        try { $lignes = @($lecteur.ReadToEnd() -split "\r?\n" -ne '') } finally { $lecteur.Dispose() }
    }
    catch { return }
    if ([Langue]::Traduite) { $lignes = @($lignes | ForEach-Object { [Langue]::Lire($_) }) }
    $etape = $lignes | Where-Object { $_ -like '== *' } | Select-Object -Last 1
    @{
        Lignes = $lignes; Etape = "$etape" -replace '^== '; Fini = 'FIN' -in $lignes
        Pid = [int]([regex]::Match("$($lignes[0])", '^PID (\d+)').Groups[1].Value); Date = [IO.File]::GetLastWriteTime($FichierNettoyage)
    }
}
function Test-ProcessusOuvert([int]$Numero) { $Numero -and [bool](Get-Process -Id $Numero -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -eq 'powershell' }) }

# À l'ouverture : un nettoyage lancé avant de fermer Opti Monor travaille peut-être encore.
function Resume-Nettoyage {
    $n = Read-Nettoyage
    if ($n -and -not $n.Fini -and (Test-ProcessusOuvert $n.Pid)) { Watch-Nettoyage $null; $script:NettoyageEnCours.Debut = [IO.File]::GetCreationTime($FichierNettoyage) } else { Update-SuiviNettoyage }
}

# Les installeurs se servent du dossier temporaire : ils attendent qu'il soit vidé. La suite du nettoyage ne les gêne pas.
function Test-NettoyageTemp {
    if (-not $script:NettoyageEnCours) { return $false }
    $n = Read-Nettoyage
    $attente = -not $n -or -not $n.Etape -or $n.Etape -eq 'Fichiers temporaires'
    if ($attente) { Set-Statut 'Le nettoyage vide le dossier temporaire : réessaie dans quelques secondes.' }
    $attente
}

# Chaque seconde pendant le nettoyage, puis une dernière fois à la fin.
function Update-SuiviNettoyage {
    $n = Read-Nettoyage
    $e = $script:NettoyageEnCours
    if ($e) {
        $ouvert = if ($e.Processus) { -not $e.Processus.HasExited } else { Test-ProcessusOuvert $n.Pid }
        if ($ouvert -and -not $n.Fini) {
            $minutes = [int][math]::Floor(([datetime]::Now - $e.Debut).TotalMinutes)
            Set-Texte $UI.TexteNettoyage "Nettoyage en cours$(if ($minutes) { " depuis $minutes min" })$(if ($n.Etape) { " : $($n.Etape.Substring(0, 1).ToLower())$($n.Etape.Substring(1))" }). Tu peux continuer à te servir d'Opti Monor, ou même le fermer."
            return Update-PiedNettoyage
        }
        $MinuteurNettoyage.Stop()
        $script:NettoyageEnCours = $null
        Show-Nettoyage
        if ($UI.OngletNettoyage.IsChecked) { Show-TailleTemp }
    }
    $n = Read-Nettoyage
    Set-Texte $UI.TexteNettoyage $(if ($n) { "Dernier nettoyage le $($n.Date.ToString('dd/MM/yyyy à HH:mm')). $(Format-Nettoyage $n)" })
    $UI.DetailNettoyage.Visibility = if ($n) { 'Visible' } else { 'Collapsed' }
    Update-PiedNettoyage
}
function Format-Nettoyage($Lu) {
    $espace = [regex]::Match(($Lu.Lignes -join "`n"), '(?m)^ESPACE (\S+) (\S+)')
    if ($espace.Success) { "Espace libre sur $env:SystemDrive : $($espace.Groups[1].Value) Go → $($espace.Groups[2].Value) Go." } else { 'Il s''est arrêté avant la fin.' }
}

# La fenêtre du compte rendu ne coupe pas ce que l'on fait dans un autre onglet : le bas de la fenêtre le dit, le détail reste dans l'onglet.
function Show-Nettoyage([switch]$Demande) {
    $n = Read-Nettoyage
    if (-not $n) { return Set-Statut 'Le nettoyage n''a pas répondu. Réessaie.' }
    $lignes = $n.Lignes; $texte = Format-Nettoyage $n
    if (-not $Demande) {
        Set-Statut "Nettoyage terminé. $texte"
        if (-not $UI.OngletNettoyage.IsChecked -or $script:Occupe -or $script:Essai -or $UI.Fiche.Visibility -eq 'Visible') { return }
    }
    Show-Fiche @{
        Titre = 'Nettoyage'; Texte = $texte
        Lignes = @(switch -Regex ($lignes) { '^== (.+)$' { @{ Groupe = $matches[1] } } '^\[!\] (.+)$' { @{ Nom = 'À vérifier'; Souci = $matches[1] } } '^\[(OK|--)\] (.+)$' { @{ Nom = $matches[2] } } })
    }
}

function Update-PiedNettoyage {
    $UI.BoutonNettoyer.Content = if ($script:NettoyageEnCours) { 'Nettoyage en cours...' } else { 'Nettoyer maintenant' }
    $UI.BoutonNettoyer.IsEnabled = -not $script:NettoyageEnCours -and -not $script:Occupe -and -not $script:Essai -and @($CasesNettoyage.Keys | Where-Object { $UI[$_].IsChecked }).Count
}

function Connect-Nettoyage {
    $UI.BoutonNettoyer.Add_Click({ Start-Nettoyage })
    $UI.DetailNettoyage.Add_Click({ Show-Nettoyage -Demande })
    $MinuteurNettoyage.Add_Tick({ Update-SuiviNettoyage })
    foreach ($nom in $CasesNettoyage.Keys) { $UI[$nom].Add_Checked({ Update-Pied }); $UI[$nom].Add_Unchecked({ Update-Pied }) }
}

# --------------------------------------------- Passage en administrateur ------

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

$ErrorActionPreference = 'Stop'
# Écrit ligne par ligne : si une étape échoue, le compte rendu garde les précédentes. PID et FIN : la fenêtre sait qu'il travaille encore, même rouverte entre-temps.
Add-Content -LiteralPath $Compte -Value "PID $PID" -Encoding UTF8
try { Invoke-Nettoyage ($Etapes -split ',' -ne '') $DossierTemp | ForEach-Object { Add-Content -LiteralPath $Compte -Value $_ -Encoding UTF8 } }
catch { Add-Content -LiteralPath $Compte -Value "[!] $($_.Exception.Message)" -Encoding UTF8 }
finally { Add-Content -LiteralPath $Compte -Value 'FIN' -Encoding UTF8 }
