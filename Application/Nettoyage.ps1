# Nettoyage du PC : reprend "Clean Up Tout-en-un.bat", étape par étape, avec un compte rendu.
#   Temp          vide Windows\Temp, Prefetch et le dossier temporaire de l'utilisateur
#   Peripheriques retire les périphériques débranchés (sauf Bluetooth, pour garder les appairages)
#   Disque        nettoyage de disque de Windows, avec les cases enregistrées (réglage no 50)
# Chargé par Application.ps1 pour l'onglet, et relancé en administrateur pour nettoyer.
param(
    [string]$Etapes,
    [string]$DossierTemp,   # celui de l'utilisateur : en administrateur, %TEMP% peut en désigner un autre
    [string]$Compte         # fichier du compte rendu
)

$CasesDisque = 50

function Test-Reel([string]$Chemin) { -not ([IO.File]::GetAttributes($Chemin) -band [IO.FileAttributes]::ReparsePoint) }

# Vide un dossier sans supprimer le dossier lui-même (il garde ses droits). Les fichiers utilisés
# restent en place. Un lien vers un autre dossier est retiré, jamais suivi.
function Clear-Dossier([string]$Dossier) {
    $bilan = @{ Octets = [long]0; Gardes = 0 }
    try { $contenu = [IO.Directory]::GetFileSystemEntries($Dossier) } catch { $bilan.Gardes++; return $bilan }
    foreach ($chemin in $contenu) {
        try {
            if ([IO.Directory]::Exists($chemin)) {
                if (Test-Reel $chemin) {
                    $dedans = Clear-Dossier $chemin
                    $bilan.Octets += $dedans.Octets; $bilan.Gardes += $dedans.Gardes
                    if ($dedans.Gardes) { continue }
                }
                [IO.File]::SetAttributes($chemin, 'Directory')
                [IO.Directory]::Delete($chemin, $false)
            }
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
            $b = Clear-Dossier $dossier
            "[OK] $dossier : $(Format-Taille $b.Octets) libérés$(if ($b.Gardes) { ", $($b.Gardes) éléments en cours d'utilisation gardés" })"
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
$CasesNettoyage = [ordered]@{ NettoyerTemp = 'Temp'; NettoyerPeripheriques = 'Peripheriques'; NettoyerDisque = 'Disque' }

function Start-Nettoyage {
    $choix = @($CasesNettoyage.Keys | Where-Object { $UI[$_].IsChecked } | ForEach-Object { $CasesNettoyage[$_] })
    if (-not $choix) { return }
    New-DossierDonnees
    if (Test-Path -LiteralPath $FichierNettoyage) { Remove-Item -LiteralPath $FichierNettoyage -Force }
    $temp = (Get-Item -LiteralPath $env:TEMP -Force).FullName   # chemin complet, pas "C:\Users\PRENOM~1"
    $arguments = "-File `"$(Join-Path $PSScriptRoot 'Nettoyage.ps1')`" -Etapes `"$($choix -join ',')`" -DossierTemp `"$temp`" -Compte `"$FichierNettoyage`""
    [void](Start-Tache -Admin 'Nettoyage en cours. Le nettoyage de disque peut prendre plusieurs minutes.' $arguments { param($p) Show-Nettoyage })
}

function Show-Nettoyage {
    if (-not (Test-Path -LiteralPath $FichierNettoyage)) { return Set-Statut 'Le nettoyage n''a pas répondu. Réessaie.' }
    $lignes = @(Get-Content -LiteralPath $FichierNettoyage -Encoding UTF8)
    $espace = [regex]::Match(($lignes -join "`n"), '(?m)^ESPACE (\S+) (\S+)')
    $texte = if ($espace.Success) { "Espace libre sur $env:SystemDrive : $($espace.Groups[1].Value) Go → $($espace.Groups[2].Value) Go." } else { 'Le nettoyage s''est arrêté avant la fin.' }
    Set-Statut $(if ($espace.Success) { "Nettoyage terminé. $texte" } else { $texte })
    Show-Fiche @{
        Titre = 'Nettoyage'; Texte = $texte
        Lignes = @(switch -Regex ($lignes) { '^== (.+)$' { @{ Groupe = $matches[1] } } '^\[!\] (.+)$' { @{ Nom = 'À vérifier'; Souci = $matches[1] } } '^\[(OK|--)\] (.+)$' { @{ Nom = $matches[2] } } })
    }
}

function Update-PiedNettoyage {
    $UI.BoutonNettoyer.IsEnabled = -not $script:Occupe -and -not $script:Essai -and @($CasesNettoyage.Keys | Where-Object { $UI[$_].IsChecked }).Count
}

function Connect-Nettoyage {
    $UI.BoutonNettoyer.Add_Click({ Start-Nettoyage })
    foreach ($nom in $CasesNettoyage.Keys) { $UI[$nom].Add_Checked({ Update-Pied }); $UI[$nom].Add_Unchecked({ Update-Pied }) }
}

# --------------------------------------------- Passage en administrateur ------

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

$ErrorActionPreference = 'Stop'
# Écrit ligne par ligne : si une étape échoue, le compte rendu garde les précédentes.
try { Invoke-Nettoyage ($Etapes -split ',' -ne '') $DossierTemp | ForEach-Object { Add-Content -LiteralPath $Compte -Value $_ -Encoding UTF8 } }
catch { Add-Content -LiteralPath $Compte -Value "[!] $($_.Exception.Message)" -Encoding UTF8; exit 1 }
