# Installe cette version d'Opti Monor à la place de celle qui l'a téléchargée. Lancé par MajApp.ps1 de l'ancienne version, depuis
# Donnees\maj : ces paramètres ne doivent donc plus changer.
# Rien n'est effacé : les fichiers remplacés vont dans Donnees\version-precedente, et reviennent à leur place au moindre problème.
#   -Application  le dossier à mettre à jour       -Processus  la fenêtre à attendre
#   -Avant        la version remplacée             -Liste      empreinte de Config.psd1 d'origine, pour savoir s'il a été modifié
#   -Relancer     rouvre l'application ensuite
param([string]$Application, [int]$Processus, [string]$Avant, [string]$Liste, [switch]$Relancer)
$ErrorActionPreference = 'Stop'

$source = Split-Path $PSScriptRoot
$donnees = Join-Path $Application 'Application\Donnees'
$garde = Join-Path $donnees 'version-precedente'
$exe = Join-Path $Application 'Opti Monor.exe'
$logos = Join-Path $Application 'Application\Lanceur\Batteries.exe'
$bilan = [ordered]@{ Avant = $Avant; Ok = $false; Liste = $false; Message = '' }
$faits = [Collections.Generic.List[object]]::new()
$ouverts = @(); $verrous = @()

# Un fichier encore tenu quelques secondes par l'antivirus ou par un programme qui se ferme : on réessaie.
function Invoke-Patient([scriptblock]$Action, [int]$Essais = 20) {
    for ($essai = 1; ; $essai++) { try { return & $Action } catch { if ($essai -ge $Essais) { throw }; Start-Sleep -Milliseconds 250 } }
}
function Get-Empreinte([string]$Fichier) { (Get-FileHash -LiteralPath $Fichier -Algorithm SHA256).Hash }
function New-Dossier([string]$Fichier) { [void][IO.Directory]::CreateDirectory((Split-Path $Fichier)) }
function Write-Bilan { try { New-Dossier (Join-Path $donnees 'x'); ConvertTo-Json -InputObject $bilan | Set-Content -LiteralPath (Join-Path $donnees 'maj.json') -Encoding UTF8 } catch { } }

# Tout revient comme avant.
function Undo-Remplacement([string]$Raison) {
    $bilan.Ok = $false
    $bilan.Message = $Raison.TrimEnd('.') + '.'
    for ($i = $faits.Count - 1; $i -ge 0; $i--) {
        $t = $faits[$i]
        try {
            if (Test-Path -LiteralPath $t.Cible) { Invoke-Patient { Remove-Item -LiteralPath $t.Cible -Force } }
            if ($t.Ancien) { Invoke-Patient { Move-Item -LiteralPath $t.Ancien -Destination $t.Cible -Force } }
        }
        catch { $bilan.Message += " Un fichier n'est pas revenu à sa place : $(Split-Path $t.Cible -Leaf) (il est dans Application\Donnees\$(Split-Path $garde -Leaf))." }
    }
    $faits.Clear()
}

try {
    if (-not (Test-Path -LiteralPath $exe)) { throw 'Le dossier d''Opti Monor n''a pas été trouvé.' }
    $fenetre = if ($Processus) { Get-Process -Id $Processus -ErrorAction SilentlyContinue }
    if ($fenetre -and -not $fenetre.WaitForExit(30000)) { throw 'La fenêtre ne s''est pas fermée.' }
    # Un double-clic sur l'icône pendant ce temps ouvrirait un mélange des deux versions : « Opti Monor.exe » croit donc être déjà ouvert.
    $verrous = @('OptiMonor.Application', 'OptiMonor.Automatique' | ForEach-Object { [Threading.Mutex]::new($false, $_) })
    # Les logos de la barre des tâches tournent depuis ce dossier.
    $ouverts = @(Get-Process -Name Batteries -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $logos })
    foreach ($p in $ouverts) { $p.Kill(); [void]$p.WaitForExit(3000) }

    # La sauvegarde de la fois d'avant. Un programme en tient un fichier : elle attendra, la nouvelle va à côté.
    foreach ($d in Get-ChildItem -LiteralPath $donnees -Directory -Filter 'version-precedente*' -ErrorAction SilentlyContinue) { try { Invoke-Patient { Remove-Item -LiteralPath $d.FullName -Recurse -Force } 8 } catch { } }
    if (Test-Path -LiteralPath $garde) { $garde += "-$(Get-Date -Format 'yyyyMMdd-HHmmss')" }

    # D'abord tout comparer, ce qui prend quelques secondes. L'échange est ensuite très court, le programme en dernier : si le PC s'éteint
    # au milieu, c'est encore l'ancienne version qui s'annonce, et elle propose à nouveau la mise à jour.
    $aFaire = @(foreach ($f in [IO.Directory]::GetFiles($source, '*', 'AllDirectories') | Sort-Object { $_ -like '*\Opti Monor.exe' }, { $_ }) {
            $nom = $f.Substring($source.Length + 1)
            if ($nom -like 'Application\Donnees\*') { continue }
            $cible = Join-Path $Application $nom; $ancien = $null
            if (Test-Path -LiteralPath $cible) {
                $empreinte = Invoke-Patient { Get-Empreinte $cible }
                if ($empreinte -eq (Get-Empreinte $f)) { continue }
                if ($nom -eq 'Config.psd1' -and $Liste -and $empreinte -ne $Liste) {
                    Copy-Item -LiteralPath $f -Destination (Join-Path $Application 'Config (nouvelle liste).psd1') -Force
                    $bilan.Liste = $true
                    continue
                }
                $ancien = Join-Path $garde $nom
            }
            @{ Source = $f; Cible = $cible; Ancien = $ancien }
        })
    foreach ($e in $aFaire) {
        if ($e.Ancien) { New-Dossier $e.Ancien; Invoke-Patient { Move-Item -LiteralPath $e.Cible -Destination $e.Ancien -Force } }
        $faits.Add($e)
        New-Dossier $e.Cible
        Invoke-Patient { Copy-Item -LiteralPath $e.Source -Destination $e.Cible -Force }
    }
    # Un antivirus retire un fichier dans la seconde qui suit sa copie.
    Start-Sleep -Milliseconds 1500
    foreach ($e in $faits) { if (-not [IO.File]::Exists($e.Cible)) { throw "Un fichier a été retiré, sans doute par ton antivirus : $(Split-Path $e.Cible -Leaf)." } }
    # Avant la 1.11, tout le monde l'avait en français : ça ne change pas sans le demander, même sur un Windows dans une autre langue.
    try {
        $langue = Join-Path $donnees 'langue.txt'; $windows = @([Globalization.CultureInfo]::InstalledUICulture, [Globalization.CultureInfo]::CurrentUICulture).TwoLetterISOLanguageName
        if ([version]$Avant -lt [version]'1.11' -and 'fr' -notin $windows -and -not [IO.File]::Exists($langue)) { [IO.File]::WriteAllText($langue, 'fr') }
    }
    catch { }
    $bilan.Ok = $true
}
catch { Undo-Remplacement $_.Exception.GetBaseException().Message }

Write-Bilan
foreach ($v in $verrous) { $v.Dispose() }
if ($Relancer) {
    foreach ($essai in 1, 2) {
        try { Start-Process -FilePath $exe; break }
        catch {
            $raison = $_.Exception.GetBaseException().Message
            if ($bilan.Ok) { Undo-Remplacement "La nouvelle version n'a pas pu s'ouvrir : $raison"; Write-Bilan; continue }   # l'ancienne reprend sa place et s'ouvre
            # Sans cette fenêtre, l'application aurait disparu sans un mot.
            Add-Type -AssemblyName PresentationFramework
            $dire = "Opti Monor n'a pas pu se rouvrir.`n`n$raison`n`nTes profils sont toujours dans son dossier. Télécharge-le de nouveau sur sa page GitHub, puis extrais-le au même endroit."
            try { Add-Type -LiteralPath (Join-Path $Application 'Application\Lanceur\Langue.cs') -ReferencedAssemblies System.Core; [Langue]::Choisir($Application); $dire = [Langue]::Lire($dire) } catch { }
            [void][Windows.MessageBox]::Show($dire, 'Opti Monor', 'OK', 'Warning')
            break
        }
    }
}
if ($ouverts) { try { Start-Process -FilePath $logos } catch { } }
if (-not $bilan.Ok) { exit 1 }
