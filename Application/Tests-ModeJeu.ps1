# Vérifie ModeJeu.ps1 : ce qu'il propose de fermer, ce qu'il ferme, ce qu'il rouvre et le bilan qu'il écrit.
# Les applis sont de faux programmes créés ici, les services sont faux : rien d'autre n'est touché.
#   powershell -File Tests-ModeJeu.ps1
$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorMode-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

New-Item -ItemType Directory -Path "$Temp\Lanceur" | Out-Null
try {
    # ---- Faux programmes : OmtDocile se ferme quand Windows le demande, OmtBute refuse, OmtSourd fait la sourde oreille,
    #      OmtLanceur ne se ferme que si on le relance avec -fin, comme Steam avec -shutdown. ----
    [IO.File]::WriteAllText("$Temp\faux.cs", @'
using System; using System.IO; using System.Diagnostics; using System.Windows.Forms;
class Faux : Form
{
    static string nom = Path.GetFileNameWithoutExtension(Application.ExecutablePath), dossier = AppDomain.CurrentDomain.BaseDirectory;
    Faux() { ShowInTaskbar = false; StartPosition = FormStartPosition.Manual; Left = -30000; Opacity = 0; }
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x11) { m.Result = new IntPtr(nom == "OmtBute" ? 0 : 1); return; }
        if (m.Msg == 0x16) { if (nom == "OmtDocile" && m.WParam != IntPtr.Zero) Environment.Exit(0); return; }
        base.WndProc(ref m);
    }
    [STAThread] static void Main(string[] a)
    {
        File.AppendAllText(dossier + nom + ".txt", string.Join(" ", a) + "\r\n");
        int ouvre = Array.IndexOf(a, "-ouvre"); if (ouvre >= 0) Process.Start(dossier + a[ouvre + 1], ouvre + 2 < a.Length ? a[ouvre + 2] : "");   // comme ChatGPT avec node.exe
        if (Array.IndexOf(a, "-fenetre") >= 0) { var f = new Faux(); f.Text = "Travail"; f.Opacity = 1; Application.Run(f); return; }
        if (Array.IndexOf(a, "-fin") >= 0) { foreach (var p in Process.GetProcessesByName(nom)) if (p.Id != Process.GetCurrentProcess().Id) p.Kill(); return; }
        Application.Run(new Faux());
    }
}
'@)
    & "$([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory())csc.exe" /nologo /target:winexe "/out:$Temp\OmtDocile.exe" "$Temp\faux.cs"
    foreach ($n in 'OmtBute', 'OmtSourd', 'OmtVeille', 'OmtEnfant', 'OmtSeul', 'OmtTravail', 'OmtPilote') { Copy-Item "$Temp\OmtDocile.exe" "$Temp\$n.exe" }
    Copy-Item "$Temp\OmtDocile.exe" "$Temp\Lanceur\OmtLanceur.exe"
    function Get-Faux([string]$Nom) { @(Get-Process -Name $Nom -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Temp\*" }) }
    function Start-Faux([string]$Nom, [string]$Avec) { $o = @{}; if ($Avec) { $o.ArgumentList = $Avec }; $p = Start-Process (Get-ChildItem $Temp -Recurse -Filter "$Nom.exe").FullName -PassThru @o; [void]$p.WaitForInputIdle(5000) }

    Copy-Item -LiteralPath (Join-Path (Split-Path $PSScriptRoot) 'ModeJeu.ps1') $Temp
    [void](New-Item -ItemType Directory "$Temp\Application\Lanceur"); Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Lanceur\Programmes.cs') "$Temp\Application\Lanceur"
    [IO.File]::WriteAllText("$Temp\Config.psd1", @'
@{
    Applis = @(
        @{ Nom = 'Docile'; Processus = @('OmtDocile'); Arguments = '--retour' }
        @{ Nom = 'Bavarde'; Processus = @('OmtSourd'); Garder = $true }
        @{ Nom = 'Butée'; Processus = @('OmtBute'); Garder = $true }
        @{ Nom = 'Fond'; Processus = @('OmtVeille'); Relancer = $false }
        @{ Nom = 'Fermée'; Processus = @('OmtAbsente') }
    )
    ServicesWindows = @(); ServicesMiseAJour = @(); ServicesTiersAGarder = @('OmtPilote*')
    Lanceurs = @(
        @{ Id = 'Lan'; Nom = 'Lanceur (jeu)'; Fenetre = 'Lanceur'; Services = @('Omt*'); Processus = @('OmtLanceur'); Chemin = @('*\Lanceur\*'); Arret = '-fin' }
        @{ Id = 'Vide'; Nom = 'Sans fenêtre'; Services = @('Omt*') }
    )
}
'@, [Text.UTF8Encoding]::new($true))
    $config = Import-PowerShellDataFile -LiteralPath "$Temp\Config.psd1"

    . "$Temp\ModeJeu.ps1"

    $DossierOptiMonor = "$Temp\ailleurs"
    # Les vrais programmes du PC ne comptent pas : seulement les faux.
    $vraies = ${function:Get-Taches}
    function Get-Taches($Config, $Ouvertes) { & $vraies $Config $Ouvertes | Where-Object { $_.Chemin -like "$Temp\*" } }

    Write-Host "`nCe qui est proposé"
    Start-Faux OmtDocile '-ouvre OmtEnfant.exe'
    foreach ($n in 'OmtSourd', 'OmtBute', 'OmtVeille', 'OmtLanceur', 'OmtPilote') { Start-Faux $n }
    Start-Faux OmtSeul '--discret "un deux"'
    Start-Faux OmtTravail '-fenetre'
    Start-Sleep -Milliseconds 600
    $ouvertes = @(Get-ApplisOuvertes $config)
    Test-Egal 'applis ouvertes, puis lanceurs' (($ouvertes | ForEach-Object { "$($_.Nom)$(if ($_.Lanceur) { "[$($_.Lanceur)]" })$(if ($_.Config.Garder) { ' gardée' })" }) -join ', ') 'Docile, Bavarde gardée, Butée gardée, Fond, Lanceur[Lan] gardée'
    Test-Egal 'mémoire et chemin' "$(@($ouvertes | Where-Object { $_.Mo -gt 0 -and $_.Chemin }).Count)" '5'
    Test-Egal 'sans choix : les lignes « Garder » restent' ((Select-AFermer $ouvertes).Nom -join ', ') 'Docile, Fond'
    $Fermer = 'Docile|Lanceur|Inconnue'
    Test-Egal 'avec un choix : exactement celles-là' ((Select-AFermer $ouvertes).Nom -join ', ') 'Docile, Lanceur'
    $Fermer = 'aucune'
    Test-Egal 'aucune' @(Select-AFermer $ouvertes).Count '0'
    $Fermer = ''; $appliVpn = [pscustomobject]@{ Nom = 'V'; Config = @{ Vpn = $true } }
    function Test-VpnActif { $true }; $connecte = @(Select-AFermer $appliVpn).Count
    function Test-VpnActif { $false }
    $Fermer = 'Docile'; $Taches = ''; $aFermer = @(Select-AFermer $ouvertes); $gardees = (Get-ApplisGardees $ouvertes $aFermer) -join ', '; $Taches = '|'
    Test-Egal 'services laissés avec les applis gardées, sauf si l''application a déjà choisi' "$gardees / $(@(Get-ApplisGardees $ouvertes $aFermer).Count)" 'Bavarde, Butée, Fond, Lanceur / 0'
    $Fermer = ''; $Taches = ''
    Test-Egal 'VPN connecté : son appli reste ouverte' "$connecte $(@(Select-AFermer $appliVpn).Count)" '0 1'

    Write-Host "`nLes tâches"
    $listeTaches = @(Get-Taches $config $ouvertes)
    Test-Egal 'une ligne par programme, sans les applis déjà listées' (($listeTaches | Sort-Object Cle | ForEach-Object { "$($_.Cle)$(if ($_.Fenetre) { ' fenêtre' })$(if ($_.Garde) { ' gardée' })" }) -join ', ') 'OmtEnfant.exe (Docile), OmtPilote.exe gardée, OmtSeul.exe, OmtTravail.exe fenêtre'
    Test-Egal 'ses arguments, pour la rouvrir pareil' ($listeTaches | Where-Object { $_.Exe -eq 'OmtSeul.exe' }).Arguments '--discret "un deux"'
    Test-Egal 'sans choix : seulement ce que les applis fermées ont ouvert' "$((Select-Taches $listeTaches @($ouvertes[0])).Cle) / $(@(Select-Taches $listeTaches @($ouvertes[1])).Count)" 'OmtEnfant.exe (Docile) / 0'
    $Taches = 'OmtSeul.exe|OmtPilote.exe|Inconnue.exe'
    Test-Egal 'avec un choix : celles-là, jamais un pilote' ((Select-Taches $listeTaches @($ouvertes[0])).Cle -join ', ') 'OmtSeul.exe'
    $Taches = '|'
    Test-Egal 'aucune tâche' @(Select-Taches $listeTaches @($ouvertes[0])).Count '0'

    # ---- Faux services : A s'arrête, B est relancé par Windows, C refuse, D ne s'arrête pas, E démarre pendant qu'on ferme les autres ----
    $script:Faux = [ordered]@{}
    foreach ($n in 'A', 'B', 'C', 'D', 'E') {
        $s = [pscustomobject]@{ Name = "Omt$n"; DisplayName = "Service $n"; Status = $(if ($n -eq 'E') { 'Stopped' } else { 'Running' }); StartType = $(if ($n -eq 'D') { 'Manual' } else { 'Automatic' }); DependentServices = @(); Lectures = 0 }
        $s | Add-Member ScriptMethod Stop { switch ($this.Name) { 'OmtA' { $this.Status = 'Stopped'; $script:Faux.OmtE.Status = 'Running' } 'OmtE' { $this.Status = 'Stopped' } 'OmtB' { $this.Status = 'Stopped'; $this.Lectures = 0 } 'OmtC' { throw 'accès refusé' } } }
        $script:Faux["Omt$n"] = $s
    }
    function Get-Service([string[]]$Name) {
        foreach ($n in $Name) {
            $s = $script:Faux[$n]
            if (-not $s) { continue }
            if ($n -eq 'OmtB' -and $s.Status -eq 'Stopped' -and ++$s.Lectures -gt 1) { $s.Status = 'Running' }   # Windows le relance
            $s
        }
    }
    function Wait-Services([string[]]$Noms, [string]$Statut) { }
    function Get-ServicesConcernes { foreach ($s in $script:Faux.Values) { if ($s.Status -eq 'Running') { [pscustomobject]@{ Nom = $s.Name; Modele = $s.Name; Affichage = $s.DisplayName; Type = 'Windows'; Raison = $null; Programme = 'omt.exe'; Mo = 3 } } } }
    function Test-Admin { $true }
    function Add-ProcessusRestants { }
    $script:Ram = 9; function Get-RamUtilisee { ($script:Ram--) }

    Write-Host "`nPasser en mode Jeu"
    $FichierEtat = "$Temp\etat.json"; $FichierJournal = "$Temp\journal.txt"; $Rapport = "$Temp\bilan.json"; $SansPause = $true
    $Fermer = 'Docile|Bavarde|Butée|Lanceur'
    $Taches = 'OmtEnfant.exe (Docile)|OmtSeul.exe|OmtTravail.exe'
    Invoke-Jeu *> $null
    $b = Get-Content -LiteralPath $Rapport -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'bilan des applis' (($b.Applis | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') 'Docile=fermee, Bavarde=forcee, Butée=refus, Lanceur=fermee'
    Test-Egal 'bilan des tâches' (($b.Taches | Sort-Object Nom | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') 'Fond=gardee, OmtEnfant.exe=forcee, OmtPilote.exe=gardee, OmtSeul.exe=forcee, OmtTravail.exe=refus'
    Test-Egal 'celle qui a une fenêtre n''est pas forcée' "$(@(Get-Faux OmtEnfant).Count) $(@(Get-Faux OmtSeul).Count) $(@(Get-Faux OmtTravail).Count) $(@(Get-Faux OmtPilote).Count)" '0 0 1 1'
    Test-Egal 'elles sont vraiment fermées' "$(@(Get-Faux OmtDocile).Count) $(@(Get-Faux OmtSourd).Count) $(@(Get-Faux OmtBute).Count) $(@(Get-Faux OmtVeille).Count) $(@(Get-Faux OmtLanceur).Count)" '0 0 1 1 0'
    Test-Egal 'le lanceur se ferme de lui-même' ((Get-Content "$Temp\Lanceur\OmtLanceur.txt") -join ',') ',-fin'
    Test-Egal 'bilan des services' (($b.Services | ForEach-Object { "$($_.Affichage)=$($_.Resultat)" }) -join ', ') 'Service A=pause, Service B=revenu, Service C=refus, Service D=reste, Service E=pause'
    Test-Egal 'mémoire, type et programme des services' "$($b.Avant) $($b.Apres) $($b.Services[0].Type) $($b.Services[0].Programme)" '9 8 Windows omt.exe'
    $etat = Get-Content -LiteralPath $FichierEtat -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'à rouvrir : ni le lanceur, ni le petit programme de fond, ni ce qu''une appli rouvrira elle-même' (($etat.Applis | ForEach-Object { "$($_.Nom)$(if ($_.Tache) { ' (tâche)' })" }) -join ', ') 'Docile, Bavarde, Butée, OmtSeul.exe (tâche), OmtTravail.exe (tâche)'
    Test-Egal 'services à relancer, avec leur type' "$($etat.Services[0].Type) $($etat.Services[0].Programme)" 'Windows omt.exe'
    Test-Egal 'celui qui a démarré entre-temps sera relancé aussi' ($etat.Services.Nom -join ' ') 'OmtA OmtB OmtC OmtD OmtE'
    foreach ($n in 'OmtBute', 'OmtTravail', 'OmtPilote') { Get-Faux $n | Stop-Process -Force }
    foreach ($n in 'OmtA', 'OmtD') { $script:Faux[$n].Status = 'Stopped'; $script:Faux[$n] | Add-Member ScriptMethod Start { $this.Status = 'Running' }; $script:Faux[$n] | Add-Member ScriptMethod Refresh { } }
    $script:Faux['OmtA'].StartType = 'Disabled'
    Restore-Services @([pscustomobject]@{ Nom = 'OmtA'; Modele = 'OmtA' }, [pscustomobject]@{ Nom = 'OmtD'; Modele = 'OmtD' }) *> $null
    Test-Egal 'au retour, un service désactivé entre-temps reste coupé, les autres repartent' "$($script:Faux['OmtA'].Status) $($script:Faux['OmtD'].Status)" 'Stopped Running'

    Write-Host "`nRevenir en Bureautique, avec un service qui ne repart pas"
    $gardes = @{}; foreach ($f in 'Start-Eleve', 'Start-Appli', 'Invoke-Fermer', 'Test-ToujoursAdmin') { $gardes[$f] = (Get-Item "function:$f").ScriptBlock; Set-Item "function:$f" { } }
    Invoke-Restaurer *> $null
    $uacActif = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System').EnableLUA -ne 0
    Test-Egal 'lancé en administrateur : refusé, rien n''est perdu' (Test-Path -LiteralPath $FichierEtat) $uacActif
    $etat | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $FichierEtat -Encoding UTF8
    function Test-ToujoursAdmin { $true }
    $script:Faux.OmtA.StartType = 'Automatic'; $script:Faux.OmtA.Status = 'Stopped'
    $ditRetour = "$(Invoke-Restaurer *>&1)"
    $b = Get-Content -LiteralPath $Rapport -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'compte Administrateur de Windows : possible, le service est signalé, et on est bien revenu' "$($ditRetour -like '*pas redémarrés : Service A*') $(($b.Services | Where-Object { $_.Affichage -eq 'Service A' }).Resultat) $(Test-Path -LiteralPath $FichierEtat)" 'True echec False'
    foreach ($f in $gardes.Keys) { Set-Item "function:$f" $gardes[$f] }

    $crochets = [IO.Directory]::CreateDirectory("$Temp\Jeux [SSD]").FullName; [IO.File]::Copy("$Temp\OmtDocile.exe", "$crochets\OmtCrochet.exe")
    Start-Appli ([pscustomobject]@{ Nom = 'Crochets'; Processus = 'OmtCrochet'; Chemin = "$crochets\OmtCrochet.exe"; Arguments = '-un' }) *> $null
    for ($i = 0; $i -lt 40 -and -not (Test-Path -LiteralPath "$crochets\OmtCrochet.txt"); $i++) { Start-Sleep -Milliseconds 100 }
    Test-Egal 'une appli rangée dans un dossier avec des crochets se rouvre' "$(@(Get-Faux OmtCrochet).Count) $([IO.File]::ReadAllText("$crochets\OmtCrochet.txt").Trim())" '1 -un'
    Get-Faux OmtCrochet | Stop-Process -Force

    Write-Host "`nRevenir en Bureautique (vrai lancement du script, sans service)"
    $etat.Services = @(); $etat | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $FichierEtat -Encoding UTF8
    foreach ($n in 'OmtLanceur', 'OmtSourd') { Start-Faux $n }
    Remove-Item -LiteralPath $Rapport
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$Temp\ModeJeu.ps1" -Action Restaurer -Rouvrir 'Docile|Bavarde|OmtSeul.exe' -Fermer 'Lanceur' -Rapport $Rapport -SansPause | Out-Null
    $b = Get-Content -LiteralPath $Rapport -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'bilan' (($b.Applis | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') 'Docile=rouverte, Bavarde=dejaouverte, Butée=laissee, Lanceur=fermee'
    Test-Egal 'bilan des tâches' (($b.Taches | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') 'OmtSeul.exe=rouverte, OmtTravail.exe=laissee'
    Test-Egal 'tâche rouverte avec ses arguments' "$(@(Get-Faux OmtSeul).Count) $((Get-Content "$Temp\OmtSeul.txt")[-1])" '1 --discret un deux'
    Test-Egal 'rouverte avec ses arguments, l''autre laissée fermée' "$(@(Get-Faux OmtDocile).Count) $((Get-Content "$Temp\OmtDocile.txt")[-1]) $(@(Get-Faux OmtBute).Count) $(@(Get-Faux OmtLanceur).Count)" '1 --retour 0 0'
    Test-Egal 'rien ne reste à restaurer' (Test-Path -LiteralPath $FichierEtat) 'False'
    [IO.File]::WriteAllBytes($FichierEtat, [byte[]]::new(400))
    Test-Egal 'état abîmé par un écran bleu : le mode Jeu reste possible' "$($null -eq (Read-Etat)) $(Test-Path -LiteralPath $FichierEtat) $(Test-Path -LiteralPath "$FichierEtat.abime")" 'True False True'
    Save-Etat @() @([pscustomobject]@{ Nom = 'Docile'; Processus = 'OmtDocile'; Chemin = 'x'; Arguments = '' })
    Test-Egal 'état écrit sans fichier oublié' "$((Read-Etat).Applis.Nom) $(Test-Path -LiteralPath "$FichierEtat.tmp")" 'Docile False'
    Remove-Item -LiteralPath $FichierEtat, "$FichierEtat.abime"

    Write-Host "`nFermer sans changer de mode"
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$Temp\ModeJeu.ps1" -Action Fermer -Fermer 'Docile' -Rapport $Rapport -SansPause | Out-Null
    $b = Get-Content -LiteralPath $Rapport -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'seulement celle demandée' "$(($b.Applis | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') / $(@(Get-Faux OmtDocile).Count) $(@(Get-Faux OmtSourd).Count)" 'Docile=fermee / 0 1'

    Write-Host "`nLa fenêtre ouverte par un fichier .bat"
    foreach ($d in 'Langues', 'Donnees') { [void][IO.Directory]::CreateDirectory("$Temp\Application\$d") }
    Copy-Item "$PSScriptRoot\Lanceur\Langue.cs" "$Temp\Application\Lanceur"; Copy-Item "$PSScriptRoot\Langues\en.tsv" "$Temp\Application\Langues"
    $fenetre = { param($langue) [IO.File]::WriteAllText("$Temp\Application\Donnees\langue.txt", $langue); (('' | & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$Temp\ModeJeu.ps1" -Action Restaurer) -join ' ').Trim() -replace '[^\w\s:.,\[\]-]', '?' -replace '\s+', ' ' }
    Test-Egal 'en anglais' (& $fenetre 'en') '[--] Nothing to restore: gaming mode is not on.'
    $francais = & $fenetre 'fr'; [IO.File]::Delete("$Temp\Application\Langues\en.tsv")
    Test-Egal 'en français, et aussi si la table manque' "$($francais -like '*Rien * restaurer : le mode jeu*') $((& $fenetre 'en') -ceq $francais)" 'True True'
    Test-Egal 'un nom et sa taille' $(. { function Convert-Essai { $script:LangueLue = $true; try { "$(Convert-Affichage 'Mise à jour de Brave (2 Mo)') / $(Convert-Affichage 'Claude (service en arrière-plan) (CoworkVMService)') / $(Convert-Affichage 'Brave (90 Mo), fermée de force (2 processus sur 3)')" } finally { $script:LangueLue = $false } }; Add-Type -TypeDefinition ([IO.File]::ReadAllText("$PSScriptRoot\Lanceur\Langue.cs")) -ReferencedAssemblies System.Core; [Langue]::Charger((Split-Path $PSScriptRoot), 'en'); Convert-Essai }) 'Brave update (2 MB) / Claude (background service) (CoworkVMService) / Brave (90 MB), forced to close (2 processes out of 3)'

    Write-Host "`nLes vrais services (lecture seule)"
    [IO.File]::WriteAllText("$Temp\lire.ps1", @'
param($Config)
. "$PSScriptRoot\ModeJeu.ps1"
$c = Import-PowerShellDataFile -LiteralPath $Config
$s = @(Get-ServicesConcernes $c | Where-Object { -not $_.Raison })
$Laisser = $s[0].Modele
"$($s.Count -gt 0) $((Get-ServicesConcernes $c | Where-Object { $_.Modele -eq $Laisser }).Raison)"
'@, [Text.UTF8Encoding]::new($true))
    $lus = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$Temp\lire.ps1" -Config (Join-Path (Split-Path $PSScriptRoot) 'Config.psd1')
    Test-Egal 'un service laissé en marche sur demande' $lus 'True ton choix'
    [IO.File]::WriteAllText("$Temp\relier.ps1", @'
param($Config)
. "$PSScriptRoot\ModeJeu.ps1"
$c = Import-PowerShellDataFile -LiteralPath $Config
function Get-Editeur { 'Omt' }
function Test-VpnActif { $false }
function Get-Service { }
function Get-CimInstance { foreach ($s in @('CoworkVMService', 'Claude', '"C:\Program Files\WindowsApps\Claude_1.2_x64__abc\app\resources\cowork-svc.exe"'), @('CodexSandbox', 'ChatGPT', '"C:\Program Files\WindowsApps\OpenAI.Codex_2_x64__abc\app\sandbox.exe"'), @('NordUpdaterService', 'NordSec Update Service', '"C:\Program Files\NordUpdater\NordUpdateService.exe"'), @('Autre', 'Autre', 'C:\Autre\autre.exe')) { [pscustomobject]@{ Name = $s[0]; DisplayName = $s[1]; PathName = $s[2]; ProcessId = 0 } } }
$lire = { param($gardees) (Get-ServicesConcernes $c $gardees | ForEach-Object { "$($_.Affichage) [$($_.Appli)]$(if ($_.Raison) { " $($_.Raison)" })" }) -join ', ' }
"$(& $lire) / $(& $lire @('Claude', 'Autre'))".Normalize([Text.NormalizationForm]::FormD) -replace '\p{M}'
'@, [Text.UTF8Encoding]::new($true))
    $lus = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$Temp\relier.ps1" -Config (Join-Path (Split-Path $PSScriptRoot) 'Config.psd1')
    $debut = 'Autre [], ChatGPT (service en arriere-plan) [ChatGPT / Codex], Claude (service en arriere-plan) [Claude]'
    Test-Egal 'chaque service connaît son appli, et reste avec elle' $lus "$debut, NordSec Update Service [NordVPN] / $debut Claude reste ouvert, NordSec Update Service [NordVPN]"

    Write-Host "`nLa vraie configuration"
    $vraie = Import-PowerShellDataFile -LiteralPath (Join-Path (Split-Path $PSScriptRoot) 'Config.psd1')
    $noms = @($vraie.Applis.Nom) + @($vraie.Lanceurs | ForEach-Object { if ($_.Fenetre) { $_.Fenetre } else { $_.Nom } })
    Test-Egal 'un nom par ligne, sans barre verticale' "$(@($noms | Group-Object | Where-Object { $_.Count -gt 1 }).Count) $(@($noms | Where-Object { $_ -like '*|*' }).Count)" '0 0'
    Test-Egal 'chaque lanceur a sa fenêtre' @($vraie.Lanceurs | Where-Object { -not $_.Processus }).Count '0'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    Get-Process -Name 'Omt*' -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Temp\*" } | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 300
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
