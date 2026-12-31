# Verifie la fenetre de reglage sur le banc, hors de l'ecran : curseurs, boutons, interrupteur, et ce que la barre recoit.
#   .\fenetre.ps1 [-Images dossier]    apres .\build.ps1 -Bench
param([string]$Images)
$ErrorActionPreference = 'Stop'; $b = "$PSScriptRoot\..\build\bench"; $script:fail = 0
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Text;
public static class F {
  public delegate bool Cb(IntPtr h, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, EntryPoint="SendMessageW")] public static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, StringBuilder s);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  public struct R { public int l, t, r, b; }
  public static IntPtr Find(IntPtr parent, string cls, int pid) { IntPtr h = IntPtr.Zero; uint p; while ((h = FindWindowEx(parent, h, cls, null)) != IntPtr.Zero) { GetWindowThreadProcessId(h, out p); if (p == pid) return h; } return h; }
  public static string Title(IntPtr h) { var s = new StringBuilder(128); GetWindowText(h, s, 128); return s.ToString(); }
  public static string Text(IntPtr w, int id) { var s = new StringBuilder(256); SendText(GetDlgItem(w, id), 13, (IntPtr)256, s); return s.ToString(); }
  public static void Slide(IntPtr w, int id, int v) { IntPtr c = GetDlgItem(w, id); SendMessage(c, 0x405, (IntPtr)1, (IntPtr)v); SendMessage(w, 0x114, (IntPtr)5, c); }
  public static void Press(IntPtr w, int id) { SendMessage(w, 0x111, (IntPtr)id, GetDlgItem(w, id)); }
  public static void Write(IntPtr w, int id, string t) { SendText(GetDlgItem(w, id), 12, IntPtr.Zero, new StringBuilder(t)); }
  public static bool Shown(IntPtr w, int id) { return IsWindowVisible(GetDlgItem(w, id)); }
  public static void Check(IntPtr w, int id, bool on) { SendMessage(GetDlgItem(w, id), 0xF1, (IntPtr)(on ? 1 : 0), IntPtr.Zero); Press(w, id); }
  public static void Shot(IntPtr h, string f) { R r; GetWindowRect(h, out r); using (var b = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(b)) { IntPtr dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } b.Save(f); } }
}
'@
function Test-Egal($nom, $lu, $voulu) { if ("$lu" -ceq "$voulu") { "  [OK] $nom" } else { $script:fail++; "  [ECHEC] $nom : obtenu '$lu', attendu '$voulu'" } }
function Wait-Titre($voulu) { for ($i = 0; $i -lt 60; $i++) { $script:hote = [F]::Find([IntPtr](-3), 'TrayCompact.Host.Bench', $banc.Id); $t = if ($hote -ne 0) { [F]::Title($hote) }; if ($t -ceq $voulu) { break }; Start-Sleep -Milliseconds 50 }; $t }
function Get-Valeurs { (0..2 | ForEach-Object { [F]::Text($w, 210 + $_) }) -join ' / ' }
function Get-Section($nom) { $dans = $false; $h = [ordered]@{}; foreach ($l in Get-Content "$b\TrayCompact.ini") { if ($l -match '^\[(.+)\]$') { $dans = $Matches[1] -ceq $nom } elseif ($dans -and $l -match '^(\w+)=(.*)$') { $h[$Matches[1]] = $Matches[2] } }; $h }
function Get-Reglage($nom) { $h = Get-Section $nom; ('Barre','Ecart','Icones','IconesEgales','MemeTaille' | ForEach-Object { $h[$_] }) -join ' ' }
# Les profils comme on les voit, puis celui qui est utilise d'apres le fichier (0 : aucun)
function Get-Profils { Start-Sleep -Milliseconds 550; "$((0..5 | Where-Object { [F]::Shown($w, 130 + $_) } | ForEach-Object { [F]::Text($w, 130 + $_) }) -join ', ') | $((Get-Section 'TrayCompact').Profil)" }
function Open-Fenetre { (Start-Process "$b\TrayCompact.exe" -PassThru).WaitForExit(5000) | Out-Null; for ($i = 0; $i -lt 100; $i++) { $h = [F]::Find([IntPtr]::Zero, 'TrayCompact.Settings', $app.Id); if ($h -ne 0) { break }; Start-Sleep -Milliseconds 50 }; $h }
$devant = [F]::GetForegroundWindow()
Remove-Item "$b\TrayCompact.ini" -ErrorAction SilentlyContinue
$banc = Start-Process "$b\bench.exe" 'TrayBenchShell' -PassThru; Start-Sleep -Milliseconds 900
# Comme apres une installation : lance cache et sans fenetre, puis ouvert par l'utilisateur
Set-Content "$b\TrayCompact.ini" "[TrayCompact]","Ecart=24"
$app = Start-Process "$b\TrayCompact.exe" '--background' -WindowStyle Hidden -PassThru
$null = Wait-Titre 'TC2 24 48 16 0'
(Start-Process "$b\TrayCompact.exe" -PassThru).WaitForExit(5000) | Out-Null
try {
  for ($i = 0; $i -lt 100; $i++) { $w = [F]::Find([IntPtr]::Zero, 'TrayCompact.Settings', $app.Id); if ($w -ne 0) { break }; Start-Sleep -Milliseconds 50 }
  if ($w -eq 0) { throw 'fenetre introuvable' }
  Start-Sleep -Milliseconds 300; Test-Egal 'programme lance cache : la fenetre se voit quand meme' ([F]::IsWindowVisible($w)) 'True'
  $null = [F]::ShowWindow($w, 0); (Start-Process "$b\TrayCompact.exe" -PassThru).WaitForExit(5000) | Out-Null; Start-Sleep -Milliseconds 300
  Test-Egal 'rouvrir une fenetre cachee la montre' ([F]::IsWindowVisible($w)) 'True'
  Test-Egal 'ouverture : comme en 2022' "$(Wait-Titre 'TC2 24 48 16 0') | $(Get-Valeurs)" 'TC2 24 48 16 0 | 48 px / 16 px / 24 px'
  Start-Sleep -Milliseconds 300; if ($Images) { [F]::Shot($w, "$Images\f1-2022.png") }
  [F]::Slide($w, 220, 36); Test-Egal 'barre petite' "$(Wait-Titre 'TC2 24 36 16 0') | $(Get-Valeurs)" 'TC2 24 36 16 0 | 36 px / 16 px / 24 px'
  [F]::Slide($w, 221, 30); Test-Egal 'icones trop grandes pour la barre : ramenees a 24' "$(Wait-Titre 'TC2 24 36 24 0') | $(Get-Valeurs)" 'TC2 24 36 24 0 | 36 px / 24 px / 24 px'
  [F]::Slide($w, 220, 64); Test-Egal 'barre grande : les icones reprennent leur taille' "$(Wait-Titre 'TC2 24 64 30 0') | $(Get-Valeurs)" 'TC2 24 64 30 0 | 64 px / 30 px / 24 px'
  [F]::Check($w, 105, $true); Test-Egal 'tout a la meme taille' "$(Wait-Titre 'TC2 24 64 20 1') | $(Get-Valeurs)" 'TC2 24 64 20 1 | 64 px / 20 px / 24 px'
  [F]::Slide($w, 222, 18); [F]::Slide($w, 220, 40); Test-Egal 'ecart serre, barre basse' "$(Wait-Titre 'TC2 18 40 20 1') | $(Get-Valeurs)" 'TC2 18 40 20 1 | 40 px / 20 px / 18 px'
  Start-Sleep -Milliseconds 500; if ($Images) { [F]::Shot($w, "$Images\f2-reglee.png") }
  Test-Egal 'reglages gardes, dans le profil utilise aussi' "$(Get-Reglage 'TrayCompact') | $(Get-Reglage 'Profil 1')" '40 18 30 20 1 | 40 18 30 20 1'
  [F]::Check($w, 105, $false); Test-Egal 'option coupee : les petites icones reprennent leur taille' (Wait-Titre 'TC2 18 40 28 0') 'TC2 18 40 28 0'
  [F]::Press($w, 106); Test-Egal "Windows d'origine" "$(Wait-Titre 'TC2 32 48 16 0') | $(Get-Valeurs) | $([F]::Text($w, 109))" "TC2 32 48 16 0 | 48 px / 16 px / 32 px | $([F]::Text($w, 109))"
  if ($Images) { Start-Sleep -Milliseconds 300; [F]::Shot($w, "$Images\f3-windows.png") }
  [F]::Press($w, 131); Test-Egal 'profil 2022' "$(Wait-Titre 'TC2 24 48 16 0') | $(Get-Valeurs)" 'TC2 24 48 16 0 | 48 px / 16 px / 24 px'

  # --- profils
  Test-Egal 'premiere fois : le reglage en place et trois exemples' (Get-Profils) 'Normal, 2022, Petite barre, Grande barre | 2'
  [F]::Press($w, 106); Test-Egal "Windows d'origine n'utilise et ne change aucun profil" "$(Get-Profils) | $(Get-Reglage 'Profil 1') | $(Get-Reglage 'Profil 2')" 'Normal, 2022, Petite barre, Grande barre | 0 | 40 18 30 20 0 | 48 24 16 20 0'
  [F]::Press($w, 132); Test-Egal 'profil Petite barre' "$(Wait-Titre 'TC2 24 40 16 0') | $(Get-Valeurs) | $(Get-Profils)" 'TC2 24 40 16 0 | 40 px / 16 px / 24 px | Normal, 2022, Petite barre, Grande barre | 3'
  [F]::Press($w, 133); Test-Egal 'profil Grande barre' "$(Wait-Titre 'TC2 28 56 20 0') | $(Get-Profils)" 'TC2 28 56 20 0 | Normal, 2022, Petite barre, Grande barre | 4'
  [F]::Slide($w, 221, 24); Test-Egal 'regler change le profil utilise, pas les autres' "$(Wait-Titre 'TC2 28 56 24 0') | $(Get-Profils) | $(Get-Reglage 'Profil 4') | $(Get-Reglage 'Profil 3')" 'TC2 28 56 24 0 | Normal, 2022, Petite barre, Grande barre | 4 | 56 28 24 20 0 | 40 24 16 20 0'
  [F]::Press($w, 132); $null = Wait-Titre 'TC2 24 40 16 0'; [F]::Press($w, 133); Test-Egal 'et on le retrouve' (Wait-Titre 'TC2 28 56 24 0') 'TC2 28 56 24 0'
  if ($Images) { [F]::Shot($w, "$Images\f4-profils.png") }
  [F]::Press($w, 121); Test-Egal 'nouveau : le nom s''ecrit tout de suite' "$([F]::Shown($w, 124)) $([F]::Text($w, 124)) | $([F]::Title($hote))" 'True Profil 1 | TC2 28 56 24 0'
  if ($Images) { Start-Sleep -Milliseconds 300; [F]::Shot($w, "$Images\f5-nouveau.png") }
  [F]::Write($w, 124, '  Été & "jeu" ł  '); [F]::Press($w, 1); Test-Egal 'nom avec accents, & et guillemets' "$(Get-Profils) | $([F]::Shown($w, 124)) | $(Get-Reglage 'Profil 5')" 'Normal, 2022, Petite barre, Grande barre, Été & jeu ł | 5 | False | 56 28 24 20 0'
  [F]::Press($w, 122); [F]::Write($w, 124, 'Rien'); [F]::Press($w, 2); Test-Egal 'Echap : le nom ne change pas, la fenetre reste' (Get-Profils) 'Normal, 2022, Petite barre, Grande barre, Été & jeu ł | 5'
  [F]::Press($w, 122); [F]::Write($w, 124, '   '); [F]::Press($w, 1); Test-Egal 'nom vide refuse' (Get-Profils) 'Normal, 2022, Petite barre, Grande barre, Été & jeu ł | 5'
  1..4 | ForEach-Object { [F]::Press($w, 121); [F]::Press($w, 1) }; Test-Egal 'six profils au plus' "$(Get-Profils) | $([F]::Shown($w, 121))" 'Normal, 2022, Petite barre, Grande barre, Été & jeu ł, Profil 1 | 6 | False'
  [F]::Press($w, 123); Test-Egal 'supprimer demande un second clic' "$([F]::Text($w, 123)) | $(Get-Profils)" 'Confirmer ? | Normal, 2022, Petite barre, Grande barre, Été & jeu ł, Profil 1 | 6'
  if ($Images) { [F]::Shot($w, "$Images\f6-confirmer.png") }
  [F]::Press($w, 131); Test-Egal 'choisir un autre profil annule la suppression' "$([F]::Text($w, 123)) | $(Get-Profils)" 'Supprimer | Normal, 2022, Petite barre, Grande barre, Été & jeu ł, Profil 1 | 2'
  $null = Wait-Titre 'TC2 24 48 16 0'
  [F]::Press($w, 123); [F]::Press($w, 123); Test-Egal '2022 se supprime comme les autres ; la barre ne change pas' "$(Get-Profils) | $([F]::Title($hote)) | $([F]::Shown($w, 121))" 'Normal, Petite barre, Grande barre, Été & jeu ł, Profil 1 | 0 | TC2 24 48 16 0 | True'
  [F]::Press($w, 123); [F]::Press($w, 122); Test-Egal 'sans profil utilise, rien a supprimer ni a renommer' "$(Get-Profils) | $([F]::Shown($w, 124))" 'Normal, Petite barre, Grande barre, Été & jeu ł, Profil 1 | 0 | False'
  [F]::Press($w, 134); [F]::Press($w, 123); [F]::Press($w, 123); [F]::Press($w, 133); $null = Get-Profils
  Test-Egal 'le fichier n''a plus que quatre profils' "$((Get-Section 'TrayCompact').Profils) $(@(Get-Content "$b\TrayCompact.ini" | Where-Object { $_ -match '^\[Profil ' }).Count)" '4 4'

  # --- menu de l'icone (memes commandes), fenetre fermee, relance
  $principal = [F]::Find([IntPtr]::Zero, 'TrayCompact.Main.Bench', $app.Id)
  $null = [F]::SendMessage($w, 16, 0, 0); Start-Sleep -Milliseconds 300
  $null = [F]::SendMessage($principal, 0x111, [IntPtr]131, 0); Test-Egal 'menu : profil, fenetre fermee' (Wait-Titre 'TC2 24 40 16 0') 'TC2 24 40 16 0'
  $null = [F]::SendMessage($principal, 0x111, [IntPtr]106, 0); Test-Egal "menu : Windows d'origine, le programme reste" "$(Wait-Titre 'TC2 32 48 16 0') | $($app.HasExited)" 'TC2 32 48 16 0 | False'
  $null = [F]::SendMessage($principal, 0x111, [IntPtr]133, 0); $null = Wait-Titre 'TC2 28 56 24 0'
  $sortie = Start-Process "$b\TrayCompact.exe" '--leave' -Wait -PassThru; Test-Egal 'remplacement : il s''arrete en laissant la barre reglee' "$($sortie.ExitCode) $($app.WaitForExit(3000)) | $([F]::Title($hote))" '0 True | TC2 28 56 24 0'
  $app = Start-Process "$b\TrayCompact.exe" '--background' -PassThru; Start-Sleep -Milliseconds 600; $w = Open-Fenetre
  Test-Egal 'relance : profils retrouves' "$(Wait-Titre 'TC2 28 56 24 0') | $(Get-Profils) | $(Get-Valeurs)" 'TC2 28 56 24 0 | Normal, Petite barre, Grande barre, Été & jeu ł | 4 | 56 px / 24 px / 28 px'
  $principal = [F]::Find([IntPtr]::Zero, 'TrayCompact.Main.Bench', $app.Id)
  $null = [F]::SendMessage($principal, 0x111, [IntPtr]111, 0); Test-Egal "menu : Quitter remet Windows d'origine et garde les reglages" "$($app.WaitForExit(5000)) | $(Wait-Titre 'TC2 32 48 16 0') | $((Get-Section 'TrayCompact').Profil) $(Get-Reglage 'TrayCompact')" 'True | TC2 32 48 16 0 | 4 56 28 24 20 0'
  $avant = { param($profil, $ecart, $barre, $icones) $l = '[TrayCompact]', "Ecart=$ecart", "Barre=$barre", "Icones=$icones", 'IconesEgales=20', 'MemeTaille=0', 'Profils=2', "Profil=$profil", 'IconeSortie=1', '[Profil 1]', 'Nom="Normal"', 'Ecart=24', 'Barre=48', 'Icones=16', '[Profil 2]', 'Nom="Été"', 'Ecart=28', 'Barre=56', 'Icones=20'; Set-Content "$b\TrayCompact.ini" $l -Encoding Unicode }
  foreach ($cas in @('avant : bouton 2022', @(0, 24, 48, 16), 'TC2 24 48 16 0', 'Normal, 2022, Été | 2'), @('avant : autre profil', @(2, 28, 56, 20), 'TC2 28 56 20 0', 'Normal, 2022, Été | 3'), @("avant : Windows d'origine", @(0, 32, 48, 16), 'TC2 32 48 16 0', 'Normal, 2022, Été | 0')) {
    $depart = $cas[1]; & $avant @depart; $app = Start-Process "$b\TrayCompact.exe" '--background' -PassThru; Start-Sleep -Milliseconds 600; $w = Open-Fenetre
    Test-Egal "$($cas[0]) ; 2022 devient un profil, la barre ne change pas" "$(Wait-Titre $cas[2]) | $(Get-Profils)" "$($cas[2]) | $($cas[3])"
    $principal = [F]::Find([IntPtr]::Zero, 'TrayCompact.Main.Bench', $app.Id); $null = [F]::SendMessage($principal, 0x111, [IntPtr]111, 0); $null = $app.WaitForExit(5000)
  }
  $app = Start-Process "$b\TrayCompact.exe" '--background' -PassThru; Start-Sleep -Milliseconds 600; $w = Open-Fenetre; $null = Wait-Titre 'TC2 32 48 16 0'
  Test-Egal 'il n''est ajoute qu''une fois' (Get-Profils) 'Normal, 2022, Été | 0'
  "  etat affiche : $([F]::Text($w, 109))"
  Test-Egal 'la fenetre active n''a pas change' ([F]::GetForegroundWindow() -eq $devant) 'True'
}
finally { foreach ($p in $app, $banc) { if (-not $p.HasExited) { $p.Kill() } } }
if ($script:fail) { "RESULTAT fenetre : $($script:fail) echec(s)"; exit 1 }; 'RESULTAT fenetre : tout est bon'
