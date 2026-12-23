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
        if (Array.IndexOf(a, "-fin") >= 0) { foreach (var p in Process.GetProcessesByName(nom)) if (p.Id != Process.GetCurrentProcess().Id) p.Kill(); return; }
        Application.Run(new Faux());
    }
}
'@)
    & "$([Runtime.InteropServices.RuntimeEnvironment]::GetRuntimeDirectory())csc.exe" /nologo /target:winexe "/out:$Temp\OmtDocile.exe" "$Temp\faux.cs"
    foreach ($n in 'OmtBute', 'OmtSourd', 'OmtVeille') { Copy-Item "$Temp\OmtDocile.exe" "$Temp\$n.exe" }
    Copy-Item "$Temp\OmtDocile.exe" "$Temp\Lanceur\OmtLanceur.exe"
    function Get-Faux([string]$Nom) { @(Get-Process -Name $Nom -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$Temp\*" }) }
    function Start-Faux([string]$Nom) { $p = Start-Process (Get-ChildItem $Temp -Recurse -Filter "$Nom.exe").FullName -PassThru; [void]$p.WaitForInputIdle(5000) }

    Copy-Item (Join-Path (Split-Path $PSScriptRoot) 'ModeJeu.ps1') $Temp
    [IO.File]::WriteAllText("$Temp\Config.psd1", @'
@{
    Applis = @(
        @{ Nom = 'Docile'; Processus = @('OmtDocile'); Arguments = '--retour' }
        @{ Nom = 'Bavarde'; Processus = @('OmtSourd'); Garder = $true }
        @{ Nom = 'Butée'; Processus = @('OmtBute'); Garder = $true }
        @{ Nom = 'Fond'; Processus = @('OmtVeille'); Relancer = $false }
        @{ Nom = 'Fermée'; Processus = @('OmtAbsente') }
    )
    ServicesWindows = @(); ServicesMiseAJour = @(); ServicesTiersAGarder = @()
    Lanceurs = @(
        @{ Id = 'Lan'; Nom = 'Lanceur (jeu)'; Fenetre = 'Lanceur'; Services = @('Omt*'); Processus = @('OmtLanceur'); Chemin = @('*\Lanceur\*'); Arret = '-fin' }
        @{ Id = 'Vide'; Nom = 'Sans fenêtre'; Services = @('Omt*') }
    )
}
'@, [Text.UTF8Encoding]::new($true))
    $config = Import-PowerShellDataFile -LiteralPath "$Temp\Config.psd1"

    . "$Temp\ModeJeu.ps1"

    Write-Host "`nCe qui est proposé"
    foreach ($n in 'OmtDocile', 'OmtSourd', 'OmtBute', 'OmtVeille', 'OmtLanceur') { Start-Faux $n }
    $ouvertes = @(Get-ApplisOuvertes $config)
    Test-Egal 'applis ouvertes, puis lanceurs' (($ouvertes | ForEach-Object { "$($_.Nom)$(if ($_.Lanceur) { "[$($_.Lanceur)]" })$(if ($_.Config.Garder) { ' gardée' })" }) -join ', ') 'Docile, Bavarde gardée, Butée gardée, Fond, Lanceur[Lan] gardée'
    Test-Egal 'mémoire et chemin' "$(@($ouvertes | Where-Object { $_.Mo -gt 0 -and $_.Chemin }).Count)" '5'
    Test-Egal 'sans choix : les lignes « Garder » restent' ((Select-AFermer $ouvertes).Nom -join ', ') 'Docile, Fond'
    $Fermer = 'Docile|Lanceur|Inconnue'
    Test-Egal 'avec un choix : exactement celles-là' ((Select-AFermer $ouvertes).Nom -join ', ') 'Docile, Lanceur'
    $Fermer = 'aucune'
    Test-Egal 'aucune' @(Select-AFermer $ouvertes).Count '0'

    # ---- Faux services : A s'arrête, B est relancé par Windows, C refuse, D ne s'arrête pas ----
    $script:Faux = [ordered]@{}
    foreach ($n in 'A', 'B', 'C', 'D') {
        $s = [pscustomobject]@{ Name = "Omt$n"; DisplayName = "Service $n"; Status = 'Running'; StartType = $(if ($n -eq 'D') { 'Manual' } else { 'Automatic' }); DependentServices = @(); Lectures = 0 }
        $s | Add-Member ScriptMethod Stop { switch ($this.Name) { 'OmtA' { $this.Status = 'Stopped' } 'OmtB' { $this.Status = 'Stopped'; $this.Lectures = 0 } 'OmtC' { throw 'accès refusé' } } }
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
    function Get-ServicesConcernes { foreach ($s in $script:Faux.Values) { if ($s.Status -eq 'Running') { [pscustomobject]@{ Nom = $s.Name; Modele = $s.Name; Affichage = $s.DisplayName; Type = 'Windows'; Raison = $null } } } }
    function Test-Admin { $true }
    function Add-ProcessusRestants { }
    $script:Ram = 9; function Get-RamUtilisee { ($script:Ram--) }

    Write-Host "`nPasser en mode Jeu"
    $FichierEtat = "$Temp\etat.json"; $FichierJournal = "$Temp\journal.txt"; $Rapport = "$Temp\bilan.json"; $SansPause = $true
    $Fermer = 'Docile|Bavarde|Butée|Lanceur'
    Invoke-Jeu *> $null
    $b = Get-Content -LiteralPath $Rapport -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'bilan des applis' (($b.Applis | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') 'Docile=fermee, Bavarde=forcee, Butée=refus, Lanceur=fermee, Fond=gardee'
    Test-Egal 'elles sont vraiment fermées' "$(@(Get-Faux OmtDocile).Count) $(@(Get-Faux OmtSourd).Count) $(@(Get-Faux OmtBute).Count) $(@(Get-Faux OmtVeille).Count) $(@(Get-Faux OmtLanceur).Count)" '0 0 1 1 0'
    Test-Egal 'le lanceur se ferme de lui-même' ((Get-Content "$Temp\Lanceur\OmtLanceur.txt") -join ',') ',-fin'
    Test-Egal 'bilan des services' (($b.Services | ForEach-Object { "$($_.Affichage)=$($_.Resultat)" }) -join ', ') 'Service A=pause, Service B=revenu, Service C=refus, Service D=reste'
    Test-Egal 'mémoire, type des services' "$($b.Avant) $($b.Apres) $($b.Services[0].Detail)" '9 8 Windows'
    $etat = Get-Content -LiteralPath $FichierEtat -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'à rouvrir : ni le lanceur, ni le petit programme de fond' ($etat.Applis.Nom -join ', ') 'Docile, Bavarde, Butée'
    Get-Faux OmtBute | Stop-Process -Force

    Write-Host "`nRevenir en Bureautique (vrai lancement du script, sans service)"
    $etat.Services = @(); $etat | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $FichierEtat -Encoding UTF8
    foreach ($n in 'OmtLanceur', 'OmtSourd') { Start-Faux $n }
    Remove-Item -LiteralPath $Rapport
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$Temp\ModeJeu.ps1" -Action Restaurer -Rouvrir 'Docile|Bavarde' -Fermer 'Lanceur' -Rapport $Rapport -SansPause | Out-Null
    $b = Get-Content -LiteralPath $Rapport -Raw -Encoding UTF8 | ConvertFrom-Json
    Test-Egal 'bilan' (($b.Applis | ForEach-Object { "$($_.Nom)=$($_.Resultat)" }) -join ', ') 'Docile=rouverte, Bavarde=dejaouverte, Butée=laissee, Lanceur=fermee'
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
