# Point de restauration : en bas de l'onglet Réglages. Chargé par Application.ps1.
# Relancé en administrateur pour créer le point (et allumer la protection du système si elle est coupée) :
#   Restauration.ps1 -CreerPoint [-Proteger]
param([switch]$CreerPoint, [switch]$Proteger)

$CleRestauration = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore'

# Le journal de Windows garde la date des points créés, même par Windows ou un installeur. Pas besoin d'être administrateur.
function Get-DernierPoint { try { (Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = 'System Restore'; Id = 8194 } -MaxEvents 1 -ErrorAction Stop).TimeCreated } catch { } }
function Read-Point { @{ Dernier = Get-DernierPoint; Protege = Test-Protection } }
function Test-Protection { [bool](Get-ItemProperty -LiteralPath $CleRestauration -Name RPSessionInterval -ErrorAction SilentlyContinue).RPSessionInterval }

function New-PointRestauration([bool]$Allumer) {
    if ($Allumer) { Enable-ComputerRestore -Drive "$env:SystemDrive\" }
    # Windows refuse deux points en 24 heures : la limite est levée le temps de créer celui-ci, puis remise comme avant.
    $nom = 'SystemRestorePointCreationFrequency'
    $avant = (Get-ItemProperty -LiteralPath $CleRestauration -Name $nom -ErrorAction SilentlyContinue).$nom
    New-ItemProperty -LiteralPath $CleRestauration -Name $nom -Value 0 -PropertyType DWord -Force | Out-Null
    try { Checkpoint-Computer -Description 'Opti Monor' -RestorePointType MODIFY_SETTINGS }
    finally { if ($null -ne $avant) { Set-ItemProperty -LiteralPath $CleRestauration -Name $nom -Value $avant } else { Remove-ItemProperty -LiteralPath $CleRestauration -Name $nom } }
}

if ($MyInvocation.InvocationName -ne '.') {
    $ErrorActionPreference = 'Stop'
    if ($CreerPoint) { try { New-PointRestauration ([bool]$Proteger) } catch { exit 1 } }
    exit 0
}

# ---------------------------------------------------------------- Ligne ------

function Update-Restauration {
    if (-not $script:LignePoint) {
        $script:LignePoint = New-Ligne 'Point de restauration' '' @(
            New-Bouton 'Revenir en arrière...' $null { try { Start-Process -FilePath rstrui.exe } catch { Set-Statut 'La restauration de Windows n''a pas été ouverte.' } }
            New-Bouton 'Créer un point' $null { Start-Restauration }
        ) -Horizontal
        [void]$UI.ListeRestauration.Children.Add($script:LignePoint.Bloc)
    }
    Read-Apart Read-Point { param($lecture) if ($lecture.Erreur) { throw $lecture.Erreur }; Show-Point $lecture.Lu[0].Dernier $lecture.Lu[0].Protege }
}

function Show-Point($Dernier, [bool]$Protege) {
    $script:Protege = $Protege
    Set-Detail $script:LignePoint "Une photo des réglages et des pilotes de Windows, pour revenir en arrière si le PC ne va plus. Tes fichiers ne sont pas concernés. $(if (-not $script:Protege) { 'La protection de Windows est coupée sur ce PC.' } elseif ($dernier) { 'Dernier point : le {0:dd/MM/yyyy à HH:mm}.' -f $dernier } else { 'Pas de point récent.' })"
}

function Start-Restauration {
    if ($script:Occupe) { return }
    if (-not $script:Protege -and -not (Confirm-Choix 'La protection du système est coupée sur ce PC. Opti Monor va l''allumer sur le disque de Windows, qui y gardera quelques Go pour les points de restauration. Continuer ?')) { return }
    $script:AvantPoint = Get-DernierPoint
    [void](Start-Tache -Admin 'Création du point de restauration. Ça peut prendre une minute...' "-File `"$(Join-Path $PSScriptRoot 'Restauration.ps1')`" -CreerPoint$(if (-not $script:Protege) { ' -Proteger' })" {
            Update-Restauration
            $point = Get-DernierPoint
            Set-Statut $(if ($point -and $point -ne $script:AvantPoint) { 'Point de restauration créé le {0:dd/MM/yyyy à HH:mm}.' -f $point } else { 'Windows n''a pas créé le point de restauration.' })
        })
}
