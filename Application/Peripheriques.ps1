# Onglet Périphériques : désactiver ou réactiver un appareil, comme dans le Gestionnaire de périphériques.
#   - les « contrôleurs audio, vidéo et jeu » branchés, pour éviter les doublons dans la liste des sons ;
#   - six périphériques système dont beaucoup de PC n'ont pas besoin. Les autres ne sont jamais proposés.
# Chargé par Application.ps1, et relancé en administrateur pour faire les changements :
#   -PeripheriquesCoupes "id|id" -PeripheriquesRemis "id|id"
param(
    [string]$PeripheriquesCoupes,
    [string]$PeripheriquesRemis
)

# Service Windows de l'appareil -> à qui il sert. L'ordre est celui de l'affichage.
$UtiliteSysteme = [ordered]@{
    rdpbus         = 'Sert quand tu te connectes à ce PC depuis un autre, avec le Bureau à distance : disques et imprimantes partagés.'
    CompositeBus   = 'Relie certains appareils virtuels. Rarement utile : si l''un d''eux ne marche plus, réactive-le.'
    umbus          = 'Certains appareils passent par lui, par exemple des imprimantes ou des téléphones.'
    NdisVirtualBus = 'Cartes réseau virtuelles : machines virtuelles, parfois un VPN ou le partage de connexion.'
    vdrvroot       = 'Sans lui, Windows ne peut plus ouvrir les fichiers ISO ni les disques virtuels (VHD).'
    Vid            = 'Nécessaire aux machines virtuelles : Hyper-V, WSL2, Docker, Bac à sable Windows.'
}

# --- Points de contact avec Windows : les tests les remplacent ---
function Read-LignesPeripheriques { Invoke-Programme Lecture 'peripheriques' 'La liste des périphériques de Windows' 10000 }
# Pas pnputil en premier : pour lui, un périphérique système désactivé est « déconnecté », et il refuse d'y toucher.
function Set-Peripherique([string]$Id, [bool]$Actif) {
    try { if ($Actif) { Enable-PnpDevice -InstanceId $Id -Confirm:$false -ErrorAction Stop } else { Disable-PnpDevice -InstanceId $Id -Confirm:$false -ErrorAction Stop } }
    catch { & pnputil.exe $(if ($Actif) { '/enable-device' } else { '/disable-device' }) $Id | Out-Null }
}

function Get-Origine($Appareil) {
    if ($Appareil.Carte) { return "Son envoyé à l'écran par le câble HDMI ou DisplayPort, depuis $($Appareil.Carte)." }
    if ($Appareil.Id -match '^USB\\VID_054C&PID_(0CE6|0DF2)') { return 'Son de la manette, en USB. Certains jeux passent par lui pour les vibrations fines.' }   # DualSense et DualSense Edge
    switch -Wildcard ($Appareil.Id) {
        'USB\*' { 'Appareil USB.' }
        'BTH*' { 'Appareil Bluetooth.' }
        'HDAUDIO\*' { 'Prises casque, micro et enceintes de la carte mère.' }
        'ROOT\*' { "Appareil virtuel, ajouté par un logiciel ($($Appareil.Fabricant))." }
        default { "Audio du PC ($($Appareil.Fabricant))." }
    }
}

# Fait les changements, en administrateur. Un appareil que l'onglet ne propose pas est ignoré, même s'il est demandé.
function Invoke-Peripheriques([string]$Coupes, [string]$Remis) {
    $proposes = @(Read-Peripheriques | ForEach-Object { $_.Id })
    foreach ($id in $Coupes -split '\|' -ne '') { if ($id -in $proposes) { Set-Peripherique $id $false } }
    foreach ($id in $Remis -split '\|' -ne '') { if ($id -in $proposes) { Set-Peripherique $id $true } }
}

# Seulement les appareils que l'onglet propose.
function Read-Peripheriques {
    $lignes = @(foreach ($l in Read-LignesPeripheriques) { , ($l -split "`t") })
    $actuels = @{}
    foreach ($v in $lignes) { if ($v[0] -eq 'D' -and $v[2]) { $actuels[$v[2]] = if ($v[1] -eq 'sortie') { 'Sortie son actuelle' } else { 'Micro actuel' } } }
    $appareils = @(foreach ($v in $lignes) {
            if ($v[0] -notin 'A', 'S') { continue }
            $a = @{ Cle = $v[1]; Id = $v[1]; Nom = $v[2]; Audio = $v[0] -eq 'A'; Probleme = [int]$v[3]; Fabricant = $v[4]; Service = $v[5]; Coupe = [bool]([int]$v[6] -band 1); Carte = "$($v[8])"; Usage = @(); Sons = @() }
            if ($a.Audio) { if ($a.Id -like 'SW\*') { continue } }   # morceaux de Windows, pas des appareils
            elseif (-not $UtiliteSysteme.Contains($a.Service)) { continue }
            foreach ($e in $lignes) {
                if ($e[0] -ne 'E' -or $e[4] -ne $a.Id) { continue }
                $a.Sons += ($e[2] -replace '\s*\([^()]*(\([^()]*\)[^()]*)*\)$')   # « Haut-parleurs (HyperX...) » -> « Haut-parleurs »
                if ($actuels[$e[1]]) { $a.Usage += $actuels[$e[1]] }
            }
            # Coupé pour Windows mais encore en marche : ce sera fait au prochain redémarrage.
            $a.Attente = $a.Probleme -eq 14 -or ($a.Coupe -and $a.Probleme -ne 22)
            $a.Etat = if ($a.Coupe -or $a.Probleme -eq 22) { 'Desactive' } else { 'Active' }
            $a.Detail = if ($a.Audio) { "$(Get-Origine $a)$(if ($a.Sons) { " Dans la liste des sons : $(@($a.Sons | Sort-Object -Unique) -join ', ')." })" } else { $UtiliteSysteme[$a.Service] }
            $a
        })
    $appareils | Where-Object { $_.Audio } | Sort-Object { $_.Nom }, { $_.Id }
    foreach ($service in $UtiliteSysteme.Keys) { $appareils | Where-Object { -not $_.Audio -and $_.Service -eq $service } }
}

# ----------------------------------------------------------------- Onglet ------

$LignesPeripheriques = [ordered]@{}        # Id -> rangée
$RangeesAudio = [ordered]@{}; $RangeesSysteme = [ordered]@{}
$FichierPeripheriques = if ($Donnees) { Join-Path $Donnees 'peripheriques.json' }   # état d'avant le premier changement

function Read-OriginePeripheriques {
    if (-not (Test-Path -LiteralPath $FichierPeripheriques)) { return @{} }
    try { ConvertTo-Table (Get-Content -LiteralPath $FichierPeripheriques -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { @{} }
}

function Save-OriginePeripheriques($Demandes) {
    $origine = Read-OriginePeripheriques
    foreach ($d in $Demandes) { if (-not $origine[$d.Id]) { $origine[$d.Id] = $d.Avant } }
    $dossier = Split-Path $FichierPeripheriques
    if (-not (Test-Path -LiteralPath $dossier)) { New-Item -ItemType Directory -Path $dossier | Out-Null }
    $origine | ConvertTo-Json | Set-Content -LiteralPath "$FichierPeripheriques.tmp" -Encoding UTF8
    Move-Item -LiteralPath "$FichierPeripheriques.tmp" -Destination $FichierPeripheriques -Force
}

function Show-Peripheriques {
    try { $appareils = @(Read-Peripheriques) } catch { return Set-Statut $_.Exception.GetBaseException().Message }
    $creer = { param($a) New-Rangee $a.Nom $a.Detail $a.Id { param($id, $actif) Set-Voulu $LignesPeripheriques[$id] $(if ($actif) { 'Active' } else { 'Desactive' }); Update-Pied } }
    $remplir = { param($c, $a)
        $c.Appareil = $a; $c.Lu = $a.Etat; $c.Attente = $a.Attente
        Set-Texte $c.Description $a.Detail
        $usage = @($a.Usage | Select-Object -Unique)
        Set-Texte $c.Conseil $(if ($usage) { $usage -join ', ' } elseif ($a.Etat -eq 'Active' -and $a.Probleme -and -not $a.Attente) { "En erreur (code $($a.Probleme))" })
        $c.Conseil.TextWrapping = 'Wrap'
        Set-Voulu $c $c.Voulu   # un choix pas encore appliqué est gardé
    }
    Sync-Lignes $UI.ListeAudio $RangeesAudio @($appareils | Where-Object { $_.Audio }) $creer $remplir
    Sync-Lignes $UI.ListeSysteme $RangeesSysteme @($appareils | Where-Object { -not $_.Audio }) $creer $remplir
    $LignesPeripheriques.Clear()
    foreach ($liste in $RangeesAudio, $RangeesSysteme) { foreach ($id in $liste.Keys) { $LignesPeripheriques[$id] = $liste[$id] } }
    $UI.AucunAudio.Visibility = if ($RangeesAudio.Count) { 'Collapsed' } else { 'Visible' }
}

function Invoke-AppliquerPeripheriques {
    $lignes = @($LignesPeripheriques.Values | Where-Object { $_.Voulu })
    if (-not $lignes) { return }
    $alertes = @(foreach ($c in $lignes) { if ($c.Voulu -eq 'Desactive' -and $c.Appareil.Usage) { "$($c.Appareil.Nom) : $((@($c.Appareil.Usage | Select-Object -Unique) -join ' et ').ToLower())" } })
    if ($alertes -and -not (Confirm-Choix "Tu te sers de ça en ce moment :`n`n$($alertes -join "`n")`n`nUne fois désactivé, Windows prendra un autre appareil s'il y en a un. Continuer ?")) { return }

    $script:DemandesPeripheriques = @($lignes | ForEach-Object { @{ Id = $_.Appareil.Id; Nom = $_.Appareil.Nom; Avant = $_.Lu; Voulu = $_.Voulu } })
    Save-OriginePeripheriques $script:DemandesPeripheriques
    $arguments = "-File `"$(Join-Path $PSScriptRoot 'Peripheriques.ps1')`""
    foreach ($paire in @{ Desactive = 'PeripheriquesCoupes'; Active = 'PeripheriquesRemis' }.GetEnumerator()) {
        $ids = @($script:DemandesPeripheriques | Where-Object { $_.Voulu -eq $paire.Key } | ForEach-Object { $_.Id })
        if ($ids) { $arguments += " -$($paire.Value) `"$($ids -join '|')`"" }
    }
    [void](Start-Tache -Admin 'Changement des périphériques...' $arguments { param($p) Complete-Peripheriques })
}

# Le résultat, c'est ce que Windows dit après coup.
function Complete-Peripheriques {
    foreach ($c in $LignesPeripheriques.Values) { $c.Voulu = $null }
    Show-Peripheriques
    $faits = 0; $attente = $false
    $lignes = @(foreach ($d in $script:DemandesPeripheriques) {
            $c = $LignesPeripheriques[$d.Id]
            if (-not $c) { @{ Nom = $d.Nom; Souci = 'Cet appareil n''est plus branché.' } }
            elseif ($c.Lu -ne $d.Voulu) { @{ Nom = $d.Nom; Souci = 'Windows n''a pas fait ce changement. Essaie dans le Gestionnaire de périphériques.' } }
            else {
                $faits++
                if ($c.Attente) { $attente = $true }
                @{ Nom = $d.Nom; Avant = Format-EtatReglage $d.Avant; Apres = Format-EtatReglage $c.Lu; Souci = $(if ($c.Attente) { 'Au prochain redémarrage.' }) }
            }
        })
    $texte = if ($faits -gt 1) { "$faits périphériques changés." } elseif ($faits) { '1 périphérique changé.' } else { 'Aucun périphérique changé.' }
    if ($attente) { $texte += ' Redémarre le PC pour finir.' }
    Set-Statut $texte
    Show-Fiche @{ Titre = 'Périphériques'; Texte = $texte; Lignes = $lignes }
}

function Get-RetoursPeripheriques {
    $origine = Read-OriginePeripheriques
    foreach ($id in $LignesPeripheriques.Keys) { if ($origine[$id] -and $origine[$id] -ne $LignesPeripheriques[$id].Lu) { @{ Id = $id; Etat = $origine[$id] } } }
}

function Update-PiedPeripheriques {
    $libre = -not $script:Occupe -and -not $script:Essai
    foreach ($n in 'ListeAudio', 'ListeSysteme') { $UI[$n].IsEnabled = $libre }
    if ($UI.OngletPeripheriques.IsChecked) { $UI.BoutonOriginePeripheriques.IsEnabled = $libre -and @(Get-RetoursPeripheriques).Count }
}

function Connect-Peripheriques {
    $UI.BoutonOriginePeripheriques.Add_Click({
            foreach ($r in @(Get-RetoursPeripheriques)) { Set-Voulu $LignesPeripheriques[$r.Id] $r.Etat }
            Update-Pied
            Set-Statut 'Vérifie les lignes marquées, puis applique.'
        })
    $UI.BoutonGestionnaire.Add_Click({ try { Start-Process -FilePath 'devmgmt.msc' } catch { Set-Statut 'Le Gestionnaire de périphériques n''a pas pu être ouvert.' } })
    # De retour sur la fenêtre : un appareil a pu être branché, ou changé dans Windows.
    $Fenetre.Add_Activated({ if ($UI.OngletPeripheriques.IsChecked -and -not $script:Occupe) { Show-Peripheriques; Update-Pied } })
}

# --------------------------------------------- Passage en administrateur ------

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé par l'application ou les tests

$ErrorActionPreference = 'Stop'
Invoke-Peripheriques $PeripheriquesCoupes $PeripheriquesRemis
