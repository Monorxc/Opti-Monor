# Réunit les pilotes de Battery Hub et le code de ce dossier dans ..\Pilotes.js, le fichier que lit Batteries.exe.
# À relancer seulement pour reprendre une nouvelle version de Battery Hub. Demande son code (github.com/battery-hub/battery-hub) et esbuild.
#   .\Assembler.ps1 -BatteryHub C:\battery-hub -Esbuild C:\esbuild.exe
param([Parameter(Mandatory)][string]$BatteryHub, [Parameter(Mandatory)][string]$Esbuild)
$ErrorActionPreference = 'Stop'
$ici = $PSScriptRoot.Replace('\', '/')
$source = (Join-Path $BatteryHub 'src/main/hid').Replace('\', '/')
$licence = (Get-Content -LiteralPath (Join-Path $BatteryHub 'LICENSE') -Raw).Trim() -replace "`r", ''
$entete = "/*! Fichier assemblé par Pilotes\Assembler.ps1 : ne pas le modifier à la main.`nPilotes de batterie de Battery Hub, https://github.com/battery-hub/battery-hub`n`n$licence`n*/"
$sortie = Join-Path (Split-Path $PSScriptRoot) 'Pilotes.js'
$temporaire = "$sortie.tmp"
& $Esbuild "$ici/hote.js" --bundle --format=iife --global-name=pilotes --target=es2017 --charset=utf8 --log-level=warning "--outfile=$temporaire" "--alias:battery-hub=$source" "--alias:node-hid=$ici/node-hid.js" "--alias:child_process=$ici/child_process.js" "--alias:path=$ici/path.js"
if ($LASTEXITCODE) { throw 'Pilotes.js n''a pas pu être assemblé.' }
# Chakra a les fonctions de 2017 : les deux plus récentes que ces pilotes utilisent sont ajoutées.
$ajouts = 'if (![].flat) Object.defineProperty(Array.prototype, "flat", { value() { return [].concat(...this); } });' + "`n" + 'if (![].flatMap) Object.defineProperty(Array.prototype, "flatMap", { value(f) { return [].concat(...this.map(f)); } });'
# Les chemins de ce PC n'ont rien à faire dans le fichier.
$code = [IO.File]::ReadAllText($temporaire) -replace '(?<=["\s])[^"\s]*src/main/hid/', 'battery-hub/'
[IO.File]::WriteAllText($sortie, "$entete`n$ajouts`n$code", (New-Object Text.UTF8Encoding $false))
Remove-Item -LiteralPath $temporaire
"$sortie : $([math]::Round((Get-Item $sortie).Length / 1KB)) Ko"
