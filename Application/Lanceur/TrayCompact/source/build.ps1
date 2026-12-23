# Compile TrayCompact (Visual Studio avec C++ et SDK Windows 11 requis).
#   .\build.ps1          -> dist\TrayCompact.exe + dist\TrayCompact-<version>.dll
#   .\build.ps1 -Bench   -> en plus : banc d'essai et verifications automatiques dans build\bench
param([switch]$Bench)
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot; $out = "$root\build"; $dist = "$root\dist"
New-Item -ItemType Directory -Force $out, $dist, "$out\bench" | Out-Null
if (-not (Test-Path "$out\env.txt")) {   # environnement du compilateur, memorise pour les fois suivantes
  $vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if (-not $vs) { throw 'Visual Studio avec les outils C++ est introuvable.' }
  cmd /c "`"$vs\VC\Auxiliary\Build\vcvars64.bat`" >nul 2>&1 && set" | Out-File "$out\env.txt" -Encoding utf8
}
Get-Content "$out\env.txt" -Encoding UTF8 | Where-Object { $_ -match '^(PATH|INCLUDE|LIB|LIBPATH|WindowsSdk\w*|VCTools\w*|VSINSTALLDIR)=' } | ForEach-Object { $k,$v = $_ -split '=',2; Set-Item "env:$k" $v }

$dll = [regex]::Match((Get-Content "$root\src\shared.h" -Raw), 'TrayCompact-[\d.]+\.dll').Value
$cf = '/nologo','/std:c++20','/EHsc','/O2','/MT','/W4','/wd4100','/permissive-','/utf-8','/guard:cf','/Gy','/DUNICODE','/D_UNICODE','/DNOMINMAX',"/I$root\src"
$lf = '/NOLOGO','/OPT:REF','/OPT:ICF','/GUARD:CF','/NOIMPLIB','/NOEXP'
$appLf = '/SUBSYSTEM:WINDOWS','/MANIFEST:NO','user32.lib','gdi32.lib','gdiplus.lib','comctl32.lib','dwmapi.lib','advapi32.lib','shell32.lib','ole32.lib','uuid.lib','/DELAYLOAD:gdiplus.dll','delayimp.lib'
$rt = 'windowsapp.lib','ole32.lib','oleaut32.lib','user32.lib'
function Q($a) { ($a | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join ' ' }
function Start-Cl($name, $clArgs) { Start-Process cl.exe -ArgumentList (Q $clArgs) -NoNewWindow -PassThru -RedirectStandardOutput "$out\$name.log" | Add-Member -NotePropertyName Label -NotePropertyValue $name -PassThru }
function Stale($target, $sources) { -not (Test-Path $target) -or [bool](Get-Item $sources | Where-Object { $_.LastWriteTime -gt (Get-Item $target).LastWriteTime }) }
function Wait-All($jobs) { $jobs | ForEach-Object { $_.WaitForExit(); $h=$_.Handle }; $jobs | ForEach-Object { $t=(Get-Content "$out\$($_.Label).log" -Encoding UTF8 | Where-Object { $_ -match 'error|warning' }); if ($t) { $t }; if ($_.ExitCode) { throw "Echec : $($_.Label)" } } }

if (-not (Test-Path "$root\src\app.ico")) { & "$root\src\make_icon.ps1" }
& rc.exe /nologo /fo "$out\app.res" "$root\src\app.rc"; if ($LASTEXITCODE) { throw 'rc' }

$src = "$root\src"; $jobs = @()
if (Stale "$dist\TrayCompact.exe" "$src\app.cpp","$src\desktop.h","$src\shared.h","$src\resource.h","$src\app.rc","$src\app.manifest","$src\app.ico") { $jobs += Start-Cl 'app' ($cf + @("$root\src\app.cpp","$out\app.res","/Fo$out\app.obj","/Fe$dist\TrayCompact.exe",'/link') + $lf + $appLf) }
if ($Bench -and (Stale "$out\bench\test.exe" "$root\bench\test.cpp","$src\shared.h")) { $jobs += Start-Cl 'test' ($cf + @('/DTC_BENCH',"$root\bench\test.cpp","/Fo$out\test.obj","/Fe$out\bench\test.exe",'/link') + $lf + @('user32.lib')) }
if ($Bench -and (Stale "$out\bench\resident.exe" "$root\bench\resident.cpp","$src\shared.h")) { $jobs += Start-Cl 'resident' ($cf + @('/DTC_BENCH',"$root\bench\resident.cpp","/Fo$out\resident.obj","/Fe$out\bench\resident.exe",'/link') + $lf + @('user32.lib')) }
if ($Bench -and (Stale "$out\bench\ordres.exe" "$root\bench\ordres.cpp","$src\shared.h")) { $jobs += Start-Cl 'ordres' ($cf + @('/DTC_BENCH',"$root\bench\ordres.cpp","/Fo$out\ordres.obj","/Fe$out\bench\ordres.exe",'/link') + $lf + @('user32.lib')) }
if ($Bench -and (Stale "$out\bench\bureau.exe" "$root\bench\bureau.cpp","$src\desktop.h")) { $jobs += Start-Cl 'bureau' ($cf + @("$root\bench\bureau.cpp","/Fo$out\bureau.obj","/Fe$out\bench\bureau.exe",'/link') + $lf + @('user32.lib','ole32.lib','uuid.lib')) }
if ($Bench -and (Stale "$out\bench\cycles.exe" "$root\bench\cycles.cpp","$src\shared.h")) { $jobs += Start-Cl 'cycles' ($cf + @('/DTC_BENCH',"$root\bench\cycles.cpp","/Fo$out\cycles.obj","/Fe$out\bench\cycles.exe",'/link') + $lf + @('user32.lib')) }
if ($Bench -and (Stale "$out\bench\TrayCompact.exe" "$src\app.cpp","$src\desktop.h","$src\shared.h")) { $jobs += Start-Cl 'app_bench' ($cf + @('/DTC_BENCH',"$root\src\app.cpp","$out\app.res","/Fo$out\app_bench.obj","/Fe$out\bench\TrayCompact.exe",'/link') + $lf + $appLf) }
$pch = "$out\pch.pch"
if (-not (Test-Path $pch) -or (Get-Item $pch).LastWriteTime -lt (Get-Item "$root\src\pch.h").LastWriteTime) {
  Wait-All @(Start-Cl 'pch' ($cf + @('/c','/Ycpch.h',"/Fp$pch","$root\src\pch.cpp","/Fo$out\pch.obj"))) }
$use = $cf + @('/Yupch.h',"/Fp$pch")
if (Stale "$dist\$dll" "$src\tap.cpp","$src\pch.h","$src\shared.h") { $jobs += Start-Cl 'tap' ($use + @('/LD',"$root\src\tap.cpp","$out\pch.obj","/Fo$out\tap.obj","/Fe$dist\$dll",'/link') + $lf + $rt) }
if ($Bench) {
  if (Stale "$out\bench\$dll" "$src\tap.cpp","$src\pch.h","$src\shared.h") { $jobs += Start-Cl 'tap_bench' ($use + @('/DTC_BENCH','/LD',"$root\src\tap.cpp","$out\pch.obj","/Fo$out\tap_bench.obj","/Fe$out\bench\$dll",'/link') + $lf + $rt) }
  '<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0"><compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application><maxversiontested Id="10.0.26100.0"/><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility></assembly>' | Out-File "$out\bench.manifest" -Encoding ascii
  if (Stale "$out\bench\bench.exe" "$root\bench\bench.cpp","$src\pch.h") { $jobs += Start-Cl 'bench' ($use + @("$root\bench\bench.cpp","$out\pch.obj","/Fo$out\bench.obj","/Fe$out\bench\bench.exe",'/link') + $lf + @('/SUBSYSTEM:WINDOWS','/MANIFEST:EMBED',"/MANIFESTINPUT:$out\bench.manifest") + $rt) }
}
if ($jobs) { Wait-All $jobs }
Get-ChildItem $dist, "$out\bench" -Include *.exe, *.dll -Recurse | ForEach-Object { '{0,-46} {1,7:N0} octets' -f $_.FullName.Substring($root.Length + 1), $_.Length }
