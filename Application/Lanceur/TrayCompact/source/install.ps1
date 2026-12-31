# Installe TrayCompact pour l'utilisateur courant, sans droits administrateur.
# N'active PAS le lancement au demarrage : c'est une case a cocher dans la fenetre de TrayCompact.
$ErrorActionPreference = 'Stop'
$src = "$PSScriptRoot\dist"; $dest = "$env:LOCALAPPDATA\Programs\TrayCompact"; $exe = "$dest\TrayCompact.exe"
if (-not (Test-Path "$src\TrayCompact.exe")) { throw 'Lancer build.ps1 avant.' }

# L'ancien programme s'arrete sans toucher a l'explorateur. Une DLL deja chargee continue de servir ; la nouvelle ne
# prendra le relais qu'au prochain demarrage de l'explorateur (jamais deux branchements dans le meme).
$old = @(Get-Process TrayCompact -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
if ($old) { $p = Start-Process "$src\TrayCompact.exe" '--leave' -Wait -PassThru; if ($p.ExitCode) { throw "TrayCompact ne s'est pas arrete : ferme sa fenetre puis relance." } }
New-Item -ItemType Directory -Force $dest | Out-Null
# Une ancienne DLL encore ouverte par l'explorateur ne peut pas etre effacee : elle le sera a la prochaine installation
Get-ChildItem $dest -Filter 'TrayCompact-*.dll' | Remove-Item -ErrorAction SilentlyContinue
Copy-Item "$src\TrayCompact.exe" $dest -Force
Get-ChildItem $src -Filter 'TrayCompact-*.dll' | Where-Object { -not (Test-Path "$dest\$($_.Name)") } | Copy-Item -Destination $dest

# Sources, pour pouvoir recompiler si une mise a jour de Windows change la barre
$code = "$dest\source"; New-Item -ItemType Directory -Force $code | Out-Null
foreach ($p in 'src','bench','build.ps1','install.ps1','LISEZMOI.md') { if (Test-Path "$PSScriptRoot\$p") { Copy-Item "$PSScriptRoot\$p" $code -Recurse -Force } }

$link = (New-Object -ComObject WScript.Shell).CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\TrayCompact.lnk")
$link.TargetPath = $exe; $link.WorkingDirectory = $dest; $link.Description = 'Taille de la barre des taches et de ses icones'; $link.Save()

# Lance par l'explorateur : le programme ne depend pas de la fenetre qui a servi a l'installer
$desktop = (New-Object -ComObject Shell.Application).Windows().FindWindowSW(0, $null, 8, [ref]0, 1)
$desktop.Document.Application.ShellExecute($exe, '--background', $dest, 'open', 1)
Start-Sleep -Milliseconds 1500
Get-CimInstance Win32_Process -Filter "Name='TrayCompact.exe'" | ForEach-Object { "lance : PID $($_.ProcessId), parent $((Get-Process -Id $_.ParentProcessId).ProcessName)" }
"installe dans $dest"
Get-ChildItem $dest | Select-Object Name, Length | Format-Table -AutoSize
