# Onglet Réglages : ce qu'un programme ne peut pas toujours couper lui-même. Chargé par Application.ps1.
# Defender est un vrai interrupteur (Reglages.psd1, Defender = $true) : il coupe la protection en temps réel, mais seulement si la protection
# contre les falsifications est coupée dans Windows ; sinon l'interrupteur reste gris et les boutons dessous emmènent au bon endroit.
# L'IOMMU et le Boost se règlent dans le BIOS : la ligne dit où on en est, et le guide explique le risque. SmartScreen et l'UAC sont dans Reglages.psd1.

$LignesSecurite = [ordered]@{}
$TextesSecurite = @{
    Defender = @{
        Nom     = 'Antivirus Microsoft Defender'
        Texte   = 'Analyse tes fichiers et tes téléchargements en temps réel. Le couper ne donne aucun FPS en plus : mieux vaut exclure ton dossier de jeux (bouton ci-dessous).'
        Conseil = 'Conseillé : activé'
    }
    Iommu    = @{
        Nom     = 'IOMMU'
        Texte   = 'Empêche un appareil branché de lire toute la mémoire du PC. Aucun gain visible en jeu à le couper, et VALORANT peut l''exiger.'
        Conseil = 'Conseillé : activé'
    }
    Boost    = @{
        Nom     = 'Boost +200 MHz du processeur'
        Texte   = 'Quelques % au mieux, contre plus de chaleur et un risque de plantages.'
        Conseil = 'Déconseillé'
    }
}

$AntivirusMicrosoft = '^(Windows|Microsoft) Defender'   # Bitdefender en contient aussi le nom

# --- Points de contact avec Windows : les tests les remplacent ---
# Les antivirus inscrits dans Windows : @{ Nom; Actif }. État : 0 coupé, 1 actif, 2 en pause, 3 expiré.
function Read-Antivirus { foreach ($a in Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct -OperationTimeoutSec 5) { @{ Nom = "$($a.displayName)"; Actif = Test-AntivirusActif $a.productState } } }
function Test-AntivirusActif([int]$Etat) { ($Etat -band 0xF000) -eq 0x1000 }
# Sans cette protection, un virus peut éteindre Defender.
function Test-AntiFalsification { [bool](Get-CimInstance -Namespace root/Microsoft/Windows/Defender -ClassName MSFT_MpComputerStatus -OperationTimeoutSec 5).IsTamperProtected }
# 3 : la protection de la mémoire contre les appareils est disponible, donc l'IOMMU est allumé dans le BIOS.
function Read-Iommu { 3 -in (Get-CimInstance -Namespace root/Microsoft/Windows/DeviceGuard -ClassName Win32_DeviceGuard -OperationTimeoutSec 5).AvailableSecurityProperties }

# Appelé par Add-Rangees pour chaque nom de la liste « Lignes » d'un groupe.
function New-LigneSecurite([string]$Id) {
    $t = $TextesSecurite[$Id]
    $c = New-Rangee $t.Nom $t.Texte $Id
    Set-Texte $c.Conseil $t.Conseil
    $bouton = New-Bouton 'Guide' $Id { param($id) Show-Guide $id }
    $bouton.VerticalAlignment = 'Center'
    [Windows.Automation.AutomationProperties]::SetName($bouton, "Guide : $($t.Nom)")
    [Windows.Controls.Grid]::SetColumn($bouton, 2)
    $c.Bascule.Visibility = 'Collapsed'
    [void]$c.Bloc.Child.Children.Add($bouton)
    $LignesSecurite[$Id] = $c
    $c
}

function Set-EtatLigne($c, $Actif) {
    Set-Texte $c.Etat $(if ($null -eq $Actif) { 'État inconnu' } elseif ($Actif) { 'Activé' } else { 'Désactivé' })
    $c.Etat.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $(if ($Actif) { 'Texte' } else { 'Alerte' }))
}
function Set-EtatSecurite([string]$Id, $Actif) { Set-EtatLigne $LignesSecurite[$Id] $Actif }

# L'interrupteur Defender est une vraie rangée (Add-Rangees) : on lui ajoute, une seule fois, des boutons directs sous sa description.
function Connect-Securite {
    $c = $Rangees['Defender']
    if (-not $c -or $script:BoutonsDefender) { return }
    $barre = [Windows.Controls.StackPanel]@{ Orientation = 'Horizontal'; Margin = '0,7,0,0' }
    foreach ($b in @(
            @{ Texte = 'Sécurité Windows'; Page = 'windowsdefender://threatsettings' }
            @{ Texte = 'Exclure un dossier'; Page = 'windowsdefender://exclusions' }
            @{ Texte = 'Le guide complet'; Page = '' })) {
        $bouton = [Windows.Controls.Button]@{ Content = $b.Texte; Tag = $b.Page; Style = $Fenetre.FindResource('Lien'); Margin = '0,0,16,0' }
        $bouton.Add_Click({ param($source) if ($source.Tag) { Open-PageWindows $source.Tag } else { Show-Guide Defender } })
        [void]$barre.Children.Add($bouton)
    }
    [void]$c.Description.Parent.Children.Add($barre)
    $script:BoutonsDefender = $barre
}

function Read-Securite {
    $lu = @{ Antivirus = @(try { Read-Antivirus } catch { }); Protege = $true; Iommu = $(try { [bool](Read-Iommu) } catch { }) }
    if (@($lu.Antivirus | Where-Object { $_.Actif -and $_.Nom -match $AntivirusMicrosoft }).Count) { $lu.Protege = try { Test-AntiFalsification } catch { $true } }
    $lu
}
function Update-Securite { Show-LuSecurite (Read-Securite) }

function Show-LuSecurite($Lu) {
    # Un autre antivirus met Defender en retrait.
    $antivirus = $Lu.Antivirus
    $microsoft = $AntivirusMicrosoft
    $defender = $antivirus | Where-Object { $_.Nom -match $microsoft } | Select-Object -First 1
    $autre = $antivirus | Where-Object { $_.Actif -and $_.Nom -notmatch $microsoft } | Select-Object -First 1
    $c = $Rangees['Defender']
    if ($c) {
        $texte = $TextesSecurite.Defender.Texte
        if ($autre) {
            $c.Nom.Text = "Antivirus $($autre.Nom)"
            $texte = 'Il remplace Microsoft Defender, qui s''est mis en retrait. Il se coupe dans son propre menu, pas ici.'
            $actif = $true
        }
        else {
            $c.Nom.Text = $TextesSecurite.Defender.Nom
            $actif = $(if ($defender) { $defender.Actif })
            $eteint = $antivirus | Where-Object { $_.Nom -notmatch $microsoft } | Select-Object -First 1
            if ($eteint -and -not $defender.Actif) { $texte = "$($eteint.Nom) est installé mais ne te protège pas en ce moment : il est coupé, ou son abonnement est fini. Relance-le, ou désinstalle-le pour que Defender reprenne sa place." }
            elseif ($defender.Actif -and -not $Lu.Protege) { $texte += ' La « protection contre les falsifications » est coupée : l''interrupteur ci-dessous peut donc le couper.' }
            elseif ($defender.Actif) { $texte += ' La « protection contre les falsifications » est active : Windows le garde allumé. Pour pouvoir le couper ici, coupe-la d''abord dans Sécurité Windows.' }
        }
        Set-Texte $c.Description $texte
        # Sur la vue du PC, l'état vient de l'antivirus lu ici. Sur un autre profil, Update-Rangee ajoute « , pour tout le PC ».
        if (Test-VueActive) { Set-EtatLigne $c $actif } else { Update-Rangee $c }
        if ($script:BoutonsDefender) { $script:BoutonsDefender.Visibility = if ($autre) { 'Collapsed' } else { 'Visible' } }
    }

    Set-EtatSecurite Iommu $Lu.Iommu

    # Le Boost n'existe que sur les Ryzen de bureau.
    if (-not $script:EtatPc) { $script:EtatPc = Read-EtatPc }
    $ryzen = Get-Ryzen $script:EtatPc.Processeur
    $LignesSecurite.Boost.Bloc.Visibility = if ($ryzen.Serie -and -not (Get-Alimentation).Portable) { 'Visible' } else { 'Collapsed' }
    Set-Texte $LignesSecurite.Boost.Description $(if ($ryzen.Bride) { 'Ton processeur est bridé d''usine à sa fréquence maximale : tu n''y gagnes rien, à part de la chaleur et de l''usure.' } else { $TextesSecurite.Boost.Texte })
    Set-Texte $LignesSecurite.Boost.Etat ''
}

# À l'ouverture de l'onglet. Ces lectures prennent un quart de seconde.
function Show-Securite {
    if ($script:LectureSecurite -and ([datetime]::Now - $script:LectureSecurite).TotalSeconds -lt 10) { return }
    $script:LectureSecurite = [datetime]::Now
    Read-Apart Read-Securite { param($lecture) if ($lecture.Erreur) { throw $lecture.Erreur }; Show-LuSecurite $lecture.Lu[0] }
}
