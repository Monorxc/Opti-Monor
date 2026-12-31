# Onglet Opti Monor : ouvrir l'application depuis le bureau ou le menu Démarrer. Chargé par Application.ps1.
# Un raccourci se reconnaît à ce qu'il ouvre, pas à son nom : celui fait à la main compte aussi, et ceux des autres programmes ne sont jamais touchés.

$PlacesLien = [ordered]@{
    Bureau   = @{ Nom = 'Raccourci sur le bureau'; Court = 'bureau'; Dossier = [Environment]::GetFolderPath('Desktop') }
    Demarrer = @{ Nom = 'Dans le menu Démarrer'; Court = 'menu Démarrer'; Dossier = [Environment]::GetFolderPath('Programs') }
}
$DossierLien = (Split-Path $PSScriptRoot).TrimEnd('\')
$ExeLien = Join-Path $DossierLien 'Opti Monor.exe'
$LignesLien = @{}

# Les raccourcis d'un dossier qui ouvrent Opti Monor : @{ Fichier; Ici }. Ici = $false : il mène à un dossier déplacé ou supprimé depuis.
function Read-LiensDe([string]$Dossier) {
    if (-not $Dossier -or -not [IO.Directory]::Exists($Dossier)) { return }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($f in [IO.Directory]::GetFiles($Dossier, '*.lnk')) {
        $cible = try { "$($shell.CreateShortcut($f).TargetPath)" } catch { '' }
        if ($cible -eq $ExeLien) { @{ Fichier = $f; Ici = $true } }
        elseif ($cible -like '*\Opti Monor.exe' -and -not [IO.File]::Exists($cible)) { @{ Fichier = $f; Ici = $false } }
    }
}
function Read-Liens { $lus = @{}; foreach ($place in $PlacesLien.Keys) { $lus[$place] = @(Read-LiensDe $PlacesLien[$place].Dossier) }; $lus }

function Add-Lien([string]$Dossier) {
    $lus = @(Read-LiensDe $Dossier)
    if ($lus | Where-Object { $_.Ici }) { return }
    # Celui qui ne mène plus nulle part est réparé, sans en ajouter un deuxième.
    $perdu = $lus[0]
    $fichier = if ($perdu) { $perdu.Fichier } else { Join-Path $Dossier 'Opti Monor.lnk' }
    if (-not $perdu) { for ($i = 2; [IO.File]::Exists($fichier); $i++) { $fichier = Join-Path $Dossier "Opti Monor ($i).lnk" } }   # ce nom est déjà pris par autre chose
    $lien = (New-Object -ComObject WScript.Shell).CreateShortcut($fichier)
    $lien.TargetPath = $ExeLien; $lien.WorkingDirectory = $DossierLien; $lien.IconLocation = "$ExeLien,0"; $lien.Description = 'Opti Monor'; $lien.Save()
}
function Remove-Liens([string]$Dossier) { foreach ($l in @(Read-LiensDe $Dossier | Where-Object { $_.Ici })) { [IO.File]::Delete($l.Fichier) } }

function Set-Lien([string]$Place, [bool]$Actif) {
    Stop-Lectures Read-Liens   # une lecture partie avant ce clic dirait l'état d'avant
    $dossier = $PlacesLien[$Place].Dossier
    try {
        if ($Actif) { Add-Lien $dossier } else { Remove-Liens $dossier }
        Set-Statut $(if (-not $Actif) { 'Raccourci enlevé.' } elseif ($Place -eq 'Bureau') { 'Le raccourci est sur ton bureau.' } else { 'C''est fait : ouvre le menu Démarrer et tape « Opti Monor ».' })
    }
    catch { Set-Statut "Windows n'a pas laissé changer ce raccourci : $($_.Exception.GetBaseException().Message)" }
    Update-Liens (Read-Liens)
}

function Update-Liens($Lus) {
    foreach ($place in $LignesLien.Keys) {
        $ici = [bool]@($Lus[$place] | Where-Object { $_.Ici }); $perdu = -not $ici -and @($Lus[$place] | Where-Object { $_ })
        Set-Bascule $LignesLien[$place].Bascule $ici; $LignesLien[$place].Bascule.IsEnabled = $true
        Set-Detail $LignesLien[$place].Ligne $(if ($perdu) { 'Celui que tu as mène à un ancien dossier. Active-le pour le réparer.' } elseif ($place -eq 'Bureau') { 'Pour ouvrir Opti Monor sans passer par son dossier.' } else { 'Pour l''ouvrir en tapant son nom. De là, un clic droit permet aussi de l''épingler.' }) -Alerte:([bool]$perdu)
    }
}

# À part : sur un bureau bien rempli, lire chaque raccourci prend un moment.
function Open-Liens { Read-Apart Read-Liens { param($lecture) $lus = $lecture.Lu | Select-Object -Last 1; if ($lus) { Update-Liens $lus } else { foreach ($l in $LignesLien.Values) { if (-not $l.Bascule.IsEnabled) { Set-Detail $l.Ligne 'Windows n''a pas répondu. Rouvre cet onglet pour réessayer.' } } } } }

function Connect-Liens {
    foreach ($place in $PlacesLien.Keys) {
        $bascule = New-Bascule $PlacesLien[$place].Nom $false $place { param($place, $actif) Set-Lien $place $actif }
        $bascule.IsEnabled = $false   # jusqu'à la première lecture
        $LignesLien[$place] = @{ Bascule = $bascule; Ligne = New-Ligne $PlacesLien[$place].Nom 'Je regarde…' $bascule }
        [void]$UI.ListeVersion.Children.Add($LignesLien[$place].Ligne.Bloc)
    }
}
