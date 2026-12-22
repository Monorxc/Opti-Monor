# Vérifie le moteur sans toucher aux vrais réglages du PC.
#   powershell -File Tests.ps1          fausses clés de registre, faux services, faux bcdedit
#   powershell -File Tests.ps1 -Admin   en plus, dans un PowerShell administrateur : un vrai service
#                                       créé pour l'occasion puis supprimé
param([switch]$Admin)

$ErrorActionPreference = 'Stop'
$Base = 'HKCU:\Software\OptiMonorTest'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorTest-$PID"
$VraiCatalogue = Join-Path $PSScriptRoot 'Reglages.psd1'
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -eq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}
function Get-Etat([string]$Id) { Get-EtatReglage (Get-Reglages | Where-Object { $_.Id -eq $Id }) (Read-Suivi) }
function Invoke-Un([string]$Id, [string]$Voulu) { Invoke-Changements @(@{ Id = $Id; Voulu = $Voulu }) }
function New-FauxService([string]$Nom, [int]$Start, [int]$Differe) {
    New-Item "$Base\Services\$Nom" -Force | Out-Null
    New-ItemProperty "$Base\Services\$Nom" -Name Start -Value $Start -PropertyType DWord | Out-Null
    if ($Differe) { New-ItemProperty "$Base\Services\$Nom" -Name DelayedAutostart -Value 1 -PropertyType DWord | Out-Null }
}

New-Item -ItemType Directory -Path $Temp | Out-Null
Remove-Item $Base -Recurse -Force -ErrorAction SilentlyContinue
New-Item $Base -Force | Out-Null

@'
@{ Groupes = @( @{ Nom = 'Test'; Reglages = @(
    @{ Id = 'Reg'; Nom = 'Registre'; Registre = @(
        @{ Chemin = 'HKCU:\Software\OptiMonorTest\A'; Nom = 'Un'; Active = 1; Desactive = 0 }
        @{ Chemin = 'HKCU:\Software\OptiMonorTest\B'; Nom = 'Deux'; Active = 1; Desactive = 0 } ) }
    @{ Id = 'Maj'; Nom = 'Mises a jour'
       Garde = @{ Chemin = 'HKCU:\Software\OptiMonorTest\WU'; Nom = 'Serveur'; Accepte = 'localdomain' }
       Registre = @(
        @{ Chemin = 'HKCU:\Software\OptiMonorTest\WU'; Nom = 'NoAuto'; Active = $null; Desactive = 1 }
        @{ Chemin = 'HKCU:\Software\OptiMonorTest\WU'; Nom = 'UseServeur'; Active = $null; NettoyageSeul = $true; Gene = 1 }
        @{ Chemin = 'HKCU:\Software\OptiMonorTest\WU'; Nom = 'Serveur'; Active = $null; NettoyageSeul = $true } )
       Services = @( @{ Nom = 'OmtGarde'; Active = 'Manuel'; GarderActif = $true } ) }
    @{ Id = 'Svc'; Nom = 'Services'; Services = @(
        @{ Nom = 'OmtAuto'; Active = 'AutoDiffere' }
        @{ Nom = 'OmtManuel'; Active = 'Manuel' }
        @{ Nom = 'OmtAbsent'; Active = 'Auto' } ) }
    @{ Id = 'Coupe'; Nom = 'Coupe ailleurs'
       CoupeSi = @{ Chemin = 'HKCU:\Software\OptiMonorTest\Ailleurs'; Nom = 'Marche'; Valeur = 0; Raison = 'il depend d''un autre' }
       Registre = @( @{ Chemin = 'HKCU:\Software\OptiMonorTest\C'; Nom = 'Trois'; Active = 1; Desactive = 0 } ) }
    @{ Id = 'Vide'; Nom = 'Absent'; Services = @( @{ Nom = 'OmtAbsent'; Active = 'Auto' } ) }
    @{ Id = 'Bcd'; Nom = 'Demarrage'; Redemarrage = $true; Demarrage = @( @{ Nom = 'essai'; Active = $null; Desactive = 'Yes' } ) }
    @{ Id = 'Virt'; Nom = 'Virtualisation'; Redemarrage = $true; Detection = 'Hyperviseur'
       Demarrage = @( @{ Nom = 'hyper'; Active = 'Auto'; Desactive = 'Off' } ); Fonctions = @('FonctionA', 'FonctionAbsente') }
) } ) }
'@ | Set-Content -LiteralPath "$Temp\catalogue.psd1" -Encoding UTF8

try {
    . (Join-Path $PSScriptRoot 'Moteur.ps1') -Catalogue "$Temp\catalogue.psd1" -Donnees "$Temp\Donnees" -RacineServices "$Base\Services"

    # Faux Windows : bcdedit et fonctions facultatives
    $script:FauxBcd = @{ nx = 'OptIn' }; $script:FauxFonctions = @{ FonctionA = $false }; $script:FauxHyperviseur = $false
    function Read-Bcd { $script:FauxBcd.Clone() }
    function Set-Bcd($Nom, $Valeur) { if ($null -eq $Valeur) { $script:FauxBcd.Remove($Nom) } else { $script:FauxBcd[$Nom] = $Valeur } }
    function Get-Fonction($Nom) { $script:FauxFonctions[$Nom] }
    function Set-Fonction($Nom, $Active) { $script:FauxFonctions[$Nom] = $Active }
    function Test-Hyperviseur { $script:FauxHyperviseur }

    Write-Host "`nRegistre"
    New-Item "$Base\A" -Force | Out-Null; New-ItemProperty "$Base\A" -Name Un -Value 1 -PropertyType DWord | Out-Null
    Test-Egal 'une valeur absente compte comme activée' (Get-Etat Reg) 'Active'
    Test-Egal 'désactiver réussit' (Invoke-Un Reg Desactive).Ok $true
    Test-Egal 'état lu : désactivé' (Get-Etat Reg) 'Desactive'
    Set-ItemProperty "$Base\A" -Name Un -Value 1
    Test-Egal 'état mélangé : en partie' (Get-Etat Reg) 'Partiel'
    [void](Invoke-Un Reg Active)
    Test-Egal 'réactiver' (Get-Etat Reg) 'Active'
    [void](Invoke-Un Reg Origine)
    Test-Egal 'origine : la valeur créée est supprimée' (Get-Valeur "$Base\B" 'Deux').Existe $false
    Test-Egal 'origine : la valeur présente est remise' (Get-Valeur "$Base\A" 'Un').Valeur 1
    Test-Egal 'revenir deux fois est refusé proprement' (Invoke-Un Reg Origine).Ok $false

    New-Item "$Base\C" -Force | Out-Null; New-ItemProperty "$Base\C" -Name Trois -Value 1 -PropertyType DWord | Out-Null
    Test-Egal 'l''autre réglage n''est pas là : état normal' (Get-Etat Coupe) 'Active'
    New-Item "$Base\Ailleurs" -Force | Out-Null; New-ItemProperty "$Base\Ailleurs" -Name Marche -Value 0 -PropertyType DWord | Out-Null
    Test-Egal 'coupé par un autre réglage : désactivé' (Get-Etat Coupe) 'Desactive'
    Test-Egal 'l''activer explique pourquoi non' (Invoke-Un Coupe Active | ForEach-Object { "$($_.Ok) $($_.Message)" }) 'False il depend d''un autre'

    Write-Host "`nAutorisation donnée par un autre compte"
    # Le faux « autre compte » est un coin du registre de test : HKCU doit y mener.
    $compte = "$([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)\Software\OptiMonorTest\Compte"
    New-Item "$Base\Compte" -Force | Out-Null
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'Moteur.ps1') -Sid $compte -Desactiver Reg -Catalogue "$Temp\catalogue.psd1" -Donnees "$Temp\DonneesCompte"
    Test-Egal 'écrit chez la personne qui demande' "$((Get-Valeur "$Base\Compte\Software\OptiMonorTest\A" 'Un').Valeur) $((Get-Valeur "$Base\A" 'Un').Valeur)" '0 1'

    Write-Host "`nMises à jour bloquées par un faux serveur"
    New-Item "$Base\WU" -Force | Out-Null
    New-ItemProperty "$Base\WU" -Name NoAuto -Value 1 -PropertyType DWord | Out-Null
    New-ItemProperty "$Base\WU" -Name UseServeur -Value 1 -PropertyType DWord | Out-Null
    New-ItemProperty "$Base\WU" -Name Serveur -Value 'localserver.localdomain.wsus' | Out-Null
    New-FauxService OmtGarde 4 0
    Test-Egal 'le blocage est vu' (Get-Etat Maj) 'Desactive'
    [void](Invoke-Un Maj Active)
    Test-Egal 'réactivées' (Get-Etat Maj) 'Active'
    Test-Egal 'faux serveur retiré' (Get-Valeur "$Base\WU" 'Serveur').Existe $false
    Test-Egal 'service réparé' (Get-DemarrageService OmtGarde).Start 3
    [void](Invoke-Un Maj Desactive)
    Test-Egal 'désactivées' (Get-Etat Maj) 'Desactive'
    Test-Egal 'le service reste disponible pour le Store' (Get-DemarrageService OmtGarde).Start 3
    [void](Invoke-Un Maj Origine)
    Test-Egal 'origine : texte du serveur' (Get-Valeur "$Base\WU" 'Serveur').Valeur 'localserver.localdomain.wsus'
    Test-Egal 'origine : service' (Get-DemarrageService OmtGarde).Start 4
    Set-ItemProperty "$Base\WU" -Name Serveur -Value 'https://wsus.entreprise.fr'
    Test-Egal 'serveur d''entreprise : verrouillé' (Get-Etat Maj) 'Verrouille'
    Test-Egal 'serveur d''entreprise : changement refusé' (Invoke-Un Maj Active).Ok $false
    Test-Egal 'serveur d''entreprise : intact' (Get-Valeur "$Base\WU" 'NoAuto').Valeur 1

    Write-Host "`nServices"
    New-FauxService OmtAuto 2 1; New-FauxService OmtManuel 3 0
    Test-Egal 'activés' (Get-Etat Svc) 'Active'
    Test-Egal 'service absent ignoré' (Invoke-Un Svc Desactive).Ok $true
    Test-Egal 'désactivés' "$((Get-DemarrageService OmtAuto).Start)$((Get-DemarrageService OmtManuel).Start)" '44'
    [void](Invoke-Un Svc Active)
    Test-Egal 'types de démarrage rendus' "$((Get-DemarrageService OmtAuto).Start)$((Get-DemarrageService OmtManuel).Start)" '23'
    [void](Invoke-Un Svc Desactive); [void](Invoke-Un Svc Origine)
    Test-Egal 'origine après plusieurs changements' "$((Get-DemarrageService OmtAuto).Start)$((Get-DemarrageService OmtManuel).Start)" '23'
    Test-Egal 'aucun service présent' (Get-Etat Vide) 'Absent'

    Write-Host "`nDémarrage et virtualisation"
    Test-Egal 'inconnu avant la première lecture' (Get-Etat Bcd) 'Inconnu'
    [void](Invoke-Un Bcd Desactive)
    Test-Egal 'désactivé' (Get-Etat Bcd) 'Desactive'
    Test-Egal 'redémarrage noté pour cette session' (Test-MemeDemarrage (Read-Suivi).Redemarrage['Bcd'].Demarrage) $true
    [void](Invoke-Un Bcd Origine)
    Test-Egal 'origine : la valeur ajoutée disparaît' $script:FauxBcd.ContainsKey('essai') $false
    Test-Egal 'virtualisation activée' (Invoke-Un Virt Active).Ok $true
    Test-Egal 'fonction installée, hyperviseur en auto' "$($script:FauxFonctions.FonctionA) $($script:FauxBcd.hyper)" 'True Auto'
    [void](Invoke-Un Virt Desactive)
    Test-Egal 'désactivée sans désinstaller' "$($script:FauxFonctions.FonctionA) $($script:FauxBcd.hyper)" 'True Off'
    [void](Invoke-Un Virt Origine)
    Test-Egal 'origine : tout est retiré' "$($script:FauxFonctions.FonctionA) $($script:FauxBcd.ContainsKey('hyper'))" 'False False'
    Test-Egal 'plus aucune sauvegarde en attente' (Read-Suivi).Origine.Count 0

    Write-Host "`nVrai catalogue"
    $Catalogue = $VraiCatalogue
    $tous = @(Get-Reglages)
    Test-Egal 'identifiants uniques' @($tous.Id | Select-Object -Unique).Count $tous.Count
    $services = @($tous | ForEach-Object { $_.Services } | Where-Object { $_ })
    Test-Egal 'types de démarrage valides' @($services | Where-Object { $_.Active -notin 'Auto', 'AutoDiffere', 'Manuel' }).Count 0
    $vitaux = 'SamSs', 'RpcSs', 'WinDefend', 'WdNisSvc', 'wscsvc', 'mpssvc', 'BFE', 'AppXSvc', 'ClipSVC', 'KeyIso', 'wuauserv', 'BITS', 'CryptSvc', 'Audiosrv', 'Dhcp', 'Dnscache'
    Test-Egal 'recherche web : réservée aux administrateurs, le reste de HKCU non' "$(($tous | Where-Object { $_.Id -eq 'RechercheWeb' }).Admin) $(($tous | Where-Object { $_.Id -eq 'AccelerationSouris' }).Admin)" 'True False'
    Test-Egal 'aucun service vital désactivable' @($services | Where-Object { -not $_.GarderActif -and $_.Nom -in $vitaux }).Count 0
    Test-Egal 'chaque valeur de registre sait se désactiver' @($tous | ForEach-Object { $_.Registre } | Where-Object { $_ -and -not $_.NettoyageSeul -and $null -eq $_.Desactive }).Count 0

    if ($Admin) {
        Write-Host "`nVrai service temporaire (administrateur)"
        . (Join-Path $PSScriptRoot 'Moteur.ps1') -Donnees "$Temp\DonneesAdmin"
        $exe = "$env:windir\System32\svchost.exe -k netsvcs"
        & sc.exe create OptiMonorTest binPath= $exe start= delayed-auto | Out-Null
        if ($LASTEXITCODE) { throw 'création du service de test refusée : lance ce test en administrateur' }
        Set-DemarrageService OptiMonorTest 4 0
        Test-Egal 'désactivé, vu par Windows' (Get-Service OptiMonorTest).StartType 'Disabled'
        Set-DemarrageService OptiMonorTest 2 1
        Test-Egal 'automatique différé rendu' "$((Get-DemarrageService OptiMonorTest).Start)$((Get-DemarrageService OptiMonorTest).Differe)" '21'
        Test-Egal 'bcdedit lisible' (Read-Bcd).ContainsKey('nx') $true
    }
}
finally {
    if ($Admin -and (Get-Service OptiMonorTest -ErrorAction SilentlyContinue)) { & sc.exe delete OptiMonorTest | Out-Null }
    Remove-Item $Base -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
