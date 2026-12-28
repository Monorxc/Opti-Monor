# Vérifie Lanceur\Pilotes.cs et Pilotes.js : les pilotes de Battery Hub, dans le moteur JavaScript de Windows.
# Tous les appareils sont faux : aucun appareil branché n'est ouvert ni interrogé.
#   powershell -File Tests-Pilotes.ps1
$ErrorActionPreference = 'Stop'
$lanceur = Join-Path $PSScriptRoot 'Lanceur'
[string]$code = "$lanceur\Pilotes.js"
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorPilotes-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

$faux = @'
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
// Une question connue donne une réponse. Tout ce qui est envoyé est noté.
class Faux : ITransport
{
    public List<Dictionary<string, object>> Branches = new List<Dictionary<string, object>>();
    public List<string> Envois = new List<string>(), Ouverts = new List<string>();
    public bool Bloque;
    readonly List<string[]> reponses = new List<string[]>();   // chemin, genre (S sortie, F fonction, E entrée), début de la question, réponse
    readonly Dictionary<int, string> canaux = new Dictionary<int, string>();
    readonly Dictionary<string, Queue<string>> arrives = new Dictionary<string, Queue<string>>();
    string fonction; int numero;
    static string Hexa(string o) { return string.Concat(o.Select(c => ((int)c).ToString("X2"))); }
    static string Octets(string h) { h = h.Replace(" ", ""); var s = new StringBuilder(); for (int i = 0; i + 1 < h.Length; i += 2) s.Append((char)Convert.ToInt32(h.Substring(i, 2), 16)); return s.ToString(); }
    public void Brancher(string chemin, int v, int p, string nom, int page, int usage, int partie)
    {
        Branches.Add(new Dictionary<string, object> { { "path", chemin }, { "vendorId", v }, { "productId", p }, { "usagePage", page }, { "usage", usage }, { "interface", partie }, { "product", nom }, { "manufacturer", "" }, { "serialNumber", "" }, { "contenant", "0000000" + chemin.Length + "-1111-2222-3333-444444444444" } });
        arrives[chemin] = new Queue<string>();
    }
    public void Repondre(string chemin, string genre, string question, string reponse) { reponses.Add(new[] { chemin, genre, question.Replace(" ", ""), reponse }); }
    public void Pousser(string chemin, string octets) { arrives[chemin].Enqueue(Octets(octets)); }
    string Chercher(string chemin, string genre, string hexa) { var r = reponses.FirstOrDefault(x => x[0] == chemin && x[1] == genre && hexa.StartsWith(x[2])); return r == null ? null : Octets(r[3]); }
    public List<Dictionary<string, object>> Lister() { return Branches; }
    public int Ouvrir(string c) { Ouverts.Add(c); if (!arrives.ContainsKey(c)) return -1; canaux[++numero] = c; return numero; }
    public string Lire(int n) { var q = arrives[canaux[n]]; return q.Count > 0 ? q.Dequeue() : ""; }
    public bool Ecrire(int n, string o) { var c = canaux[n]; Envois.Add(Hexa(o)); var r = Chercher(c, "S", Hexa(o)); if (r != null) arrives[c].Enqueue(r); return true; }
    public string LireFonction(int n, int id, int t) { return fonction == null ? null : fonction.PadRight(t, '\0').Substring(0, t); }
    public bool EcrireFonction(int n, string o) { Envois.Add(Hexa(o)); fonction = Chercher(canaux[n], "F", Hexa(o)); return true; }
    public string LireEntree(string c, int id, int t) { var r = Chercher(c, "E", id.ToString("X2")); return r == null ? null : r.PadRight(t, '\0').Substring(0, t); }
    public bool EcrireSortie(string c, string o) { Envois.Add(Hexa(o)); return true; }
    public void Fermer(int n) { canaux.Remove(n); }
}
class Essai
{
    // Une lecture complète, écrite sur une ligne : « Nom [genre] 78+ », puis ce qui n'a pas répondu.
    public static string Lecture(Faux f, string code, int limite)
    {
        var lus = new List<Batterie>(); bool reconnu;
        using (var m = Pilotes.Charger(code, f)) reconnu = Pilotes.Tour(m, f.Branches, limite, l => lus.AddRange(l));
        return (reconnu ? "" : "rien ") + string.Join(", ", lus.OrderBy(b => b.Nom).Select(b => b.Nom + " [" + b.Type + "] " + b.Pourcent + (b.Charge ? "+" : "") + (b.Logitech ? " L" : ""))) + (Pilotes.Notes.Length > 0 ? " / " + Pilotes.Notes : "");
    }
    // Des canaux sans vrai appareil derrière : seule leur fermeture compte.
    public static int ApresFermeture()
    {
        var partout = System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance;
        var t = new TransportHid(); var canaux = (System.Collections.IDictionary)typeof(TransportHid).GetField("canaux", partout).GetValue(t);
        var type = typeof(TransportHid).GetNestedType("Canal", System.Reflection.BindingFlags.NonPublic);
        for (int i = 0; i < 3; i++) { var c = Activator.CreateInstance(type, true); type.GetField("Fichier").SetValue(c, new Microsoft.Win32.SafeHandles.SafeFileHandle(IntPtr.Zero, false)); canaux.Add(i, c); }
        t.ToutFermer();
        return canaux.Count;
    }
    public static bool Confie(string chemin) { int v, p; return Pilotes.Confie(chemin, out v, out p); }
    public static string Fusion(string[] a, string[] b)
    {
        Func<string, Batterie> faire = t => { var c = t.Split('|'); return new Batterie { Nom = c[0], Type = c[1], Pourcent = int.Parse(c[2]), Source = c[3], Modele = c[4], Logitech = c.Length > 5 }; };
        var tout = a.Select(faire).ToList(); Sources.Fusionner(tout, b.Select(faire).ToList());
        return string.Join(", ", tout.Select(x => x.Nom + " " + x.Pourcent));
    }
    public static bool Remplacee(bool gHub, string source, string autre) { return Sources.Remplacee(new Batterie { Logitech = true, Source = source }, new List<Batterie> { new Batterie { Logitech = true, Source = autre } }, gHub); }
}
'@
$lire = { param($f, $limite = 15000) $E.GetMethod('Lecture').Invoke($null, [object[]]@($f.psobject.BaseObject, $code.psobject.BaseObject, [int]$limite)) }
function New-Faux([scriptblock]$Regler) { $f = [Activator]::CreateInstance($typeFaux); & $Regler $f; $f }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    [IO.File]::WriteAllText("$Temp\Faux.cs", $faux, [Text.UTF8Encoding]::new($true))
    $types = Add-Type -PassThru -IgnoreWarnings -WarningAction SilentlyContinue -Path (@('Batteries', 'Langue', 'Verrou', 'Appareils', 'Rig', 'Pilotes', 'Jeux', 'Icones', 'Raccourcis', 'Manettes', 'Cachees' | ForEach-Object { "$lanceur\$_.cs" }) + "$Temp\Faux.cs") -ReferencedAssemblies System.Core, System.Drawing, System.Windows.Forms, System.Web.Extensions, UIAutomationClient, UIAutomationTypes, WindowsBase
    $typeFaux = $types | Where-Object Name -eq 'Faux'; $E = $types | Where-Object Name -eq 'Essai'

    Test-Egal 'le moteur s''arrête : aucun appareil ne reste ouvert' ($E.GetMethod('ApresFermeture').Invoke($null, @())) 0
    Write-Host "`nCe qui n'est jamais ouvert"
    $confie = { param($chemin) $E.GetMethod('Confie').Invoke($null, @([string]$chemin)) }
    Test-Egal 'casque RIG, et tout ce qui porte sa marque' "$(& $confie '\\?\hid#vid_3285&pid_0a75&mi_03#1') $(& $confie '\\?\hid#VID_3285&PID_0001#1')" 'False False'
    Test-Egal 'ce qu''Opti Monor lit déjà : HyperX, manettes PlayStation' "$(& $confie '\\?\hid#vid_0951&pid_1718&mi_03&col02#8') $(& $confie '\\?\hid#vid_054c&pid_0df2#9')" 'False False'
    Test-Egal 'en Bluetooth, Windows donne le niveau, sauf pour Nintendo' "$(& $confie '\\?\hid#{00001124}_vid&0002046d_pid&b023#1') $(& $confie '\\?\hid#{00001124}_vid&0002057e_pid&2009#1')" 'False True'
    Test-Egal 'une souris Razer, elle, est confiée' (& $confie '\\?\hid#vid_1532&pid_007b&mi_00#1') 'True'
    $f = New-Faux { param($f) $f.Brancher('rig', 0x3285, 0x0a75, 'RIG 800', 0xff1c, 0x92, 3); $f.Brancher('rig2', 0x3285, 0x0a75, 'RIG 800', 0xff00, 1, 3) }
    Test-Egal 'même s''il arrivait jusqu''aux pilotes : ni ouvert, ni interrogé' "$(& $lire $f)|$($f.Ouverts.Count) $($f.Envois.Count)" 'rien |0 0'

    Write-Host "`nLecture"
    $f = New-Faux { param($f) $f.Brancher('x', 0x1234, 1, 'Clavier inconnu', 1, 6, 0) }
    Test-Egal 'appareil inconnu : rien ne lui est envoyé' "$(& $lire $f)|$($f.Ouverts.Count)" 'rien |0'
    $f = New-Faux { param($f) $f.Brancher('c', 0x3554, 0xf58a, 'VXE R1 SE', 0xff02, 2, 1)
        $f.Repondre('c', 'S', '0803', '08 03 00 00 00 01 01 00 00 00 00 00 00 00 00 00 48'); $f.Repondre('c', 'S', '0804', '08 04 00 00 00 02 4E 01 0F A0 00 00 00 00 00 00 00') }
    Test-Egal 'souris Compx (VXE, Pulsar, Redragon...)' (& $lire $f) 'VXE R1 SE [souris] 78+'
    $f = New-Faux { param($f) $f.Brancher('r', 0x1532, 0x007b, 'Razer Viper Ultimate', 1, 2, 0)
        $f.Repondre('r', 'F', '00 00 FF 00 00 00 02 07 80', '00 02 FF 00 00 00 02 07 80 00 C8'); $f.Repondre('r', 'F', '00 00 FF 00 00 00 02 07 84', '00 02 FF 00 00 00 02 07 84 00 01') }
    Test-Egal 'souris Razer' (& $lire $f) 'Razer Viper Ultimate [souris] 78+'
    $f = New-Faux { param($f) $f.Brancher('s', 0x1038, 0x2202, 'SteelSeries Arctis Nova 7', 0xffc0, 1, 3); $f.Repondre('s', 'S', '00 B0', 'B0 00 03 03') }
    Test-Egal 'casque SteelSeries' (& $lire $f) 'SteelSeries Arctis Nova 7 [casque] 75'
    $f = New-Faux { param($f) $f.Brancher('m', 0x3329, 0x4b19, 'Audeze Maxwell', 0xff13, 1, 3); $f.Repondre('m', 'E', '07', '07 09 00 05 5D 05 00 D6 0C 00 00 40') }
    Test-Egal 'casque Audeze, sans lancer de script PowerShell' (& $lire $f) 'Audeze Maxwell [casque] 64'
    $f = New-Faux { param($f) $f.Brancher('g', 0x046d, 0xc54d, 'USB Receiver', 0xff00, 2, 2)
        $f.Repondre('g', 'S', '11 01 00 0B 10 04', '11 01 00 0B 06 00 00'); $f.Repondre('g', 'S', '11 01 06 1B', '11 01 06 1B 52 08 00 00')
        $f.Repondre('g', 'S', '11 01 00 0D 00 05', '11 01 00 0D 03 00 00'); $f.Repondre('g', 'S', '11 01 03 0D', '11 01 03 0D 12 00 00')
        $f.Repondre('g', 'S', '11 01 03 1D 00', '11 01 03 1D 50 52 4F 20 58 20 53 55 50 45 52 4C 49 47 48 54'); $f.Repondre('g', 'S', '11 01 03 1D 10', '11 01 03 1D 20 32 00 00'); $f.Repondre('g', 'S', '11 01 03 2D', '11 01 03 2D 03 00') }
    Test-Egal 'souris Logitech sans G HUB : son vrai nom, pas « USB Receiver »' (& $lire $f) 'PRO X SUPERLIGHT 2 [souris] 82 L'
    $f = New-Faux { param($f) $f.Brancher('c', 0x3554, 0xf58a, 'VXE R1 SE', 0xff02, 2, 1); $f.Brancher('ss', 0x1038, 0x2202, 'SteelSeries Arctis Nova 7', 0xffc0, 1, 3); $f.Repondre('ss', 'S', '00 B0', 'B0 00 04 01') }
    Test-Egal 'un appareil éteint ne cache pas les autres' ((& $lire $f) -replace '(\)) : .*', '$1') 'SteelSeries Arctis Nova 7 [casque] 100+ / VXE R1 SE (kysona)'

    Write-Host "`nLire, jamais régler"
    $f = New-Faux { param($f) $f.Brancher('k', 0x3554, 0xfa09, 'AULA F99 Pro', 0xff02, 2, 1); $f.Repondre('k', 'S', '13 4A 01', '13 4A 01 00 02 5F 00 00 00 00 00 00 00 00 00 00 00 00 00 BF') }
    Test-Egal 'clavier Compx : la question seule, sans ouvrir de session' "$(& $lire $f)|$(@($f.Envois | Where-Object { $_ -like '1305*' }).Count)" 'AULA F99 Pro [clavier] 95|0'
    $f = New-Faux { param($f) $f.Brancher('h', 0x35bb, 0xa00b, 'HECATE G5 Max', 0xff02, 2, 3); $f.Brancher('h2', 0x35bb, 0xa00b, 'HECATE G5 Max', 0xff13, 1, 3) }
    [void](& $lire $f); Test-Egal 'casque HECATE muet : pas de message à ses lumières' "$($f.Envois.Count -gt 0) $(@($f.Envois | Where-Object { $_ -like 'ED*' }).Count)" 'True 0'
    $f = New-Faux { param($f) $f.Brancher('p', 0x24ae, 0x1413, 'RAPOO VT3', 0xff00, 2, 1); $f.Brancher('p2', 0x24ae, 0x1413, 'RAPOO VT3', 0xff00, 0x0e, 1) }
    [void](& $lire $f); Test-Egal 'souris Rapoo : seulement écoutée' "$($f.Ouverts -contains 'p') $($f.Envois.Count)" 'True 0'
    $ecartes = @(@(0x3537, 0x1001, 0xff00, 1), @(0x1532, 0x0550, 0xff00, 1), @(0x3299, 0x2736, 0xff00, 1), @(0x10f5, 0x5004, 0xff00, 1), @(0x1915, 0x232a, 0xff00, 1), @(0x1b1c, 0x1b50, 0xff42, 1), @(0x047f, 0x02ee, 0xffa0, 3), @(0x248a, 0xff30, 0xff00, 1))
    $f = New-Faux { param($f) $n = 0; foreach ($a in $ecartes) { $n++; $f.Brancher("e$n", $a[0], $a[1], 'Appareil écarté', $a[2], $a[3], 1) } }
    Test-Egal 'ceux qu''il faudrait régler pour les lire : laissés tranquilles' "$(& $lire $f)|$($f.Ouverts.Count)" 'rien |0'
    $texte = [IO.File]::ReadAllText($code)
    Test-Egal 'Pilotes.js : licence de Battery Hub, aucun chemin de ce PC' "$($texte.Contains('MIT License') -and $texte.Contains('Battery Hub contributors')) $($texte -match '(?i)[a-z]:[\\/]+users|scratchpad')" 'True False'

    Write-Host "`nUne seule ligne par appareil"
    $fusion = { param([string[]]$a, [string[]]$b) $E.GetMethod('Fusion').Invoke($null, [object[]]@($a, $b)) }
    Test-Egal 'renommé dans Battery Hub' (& $fusion @('VXE R1 SE|souris|78|Opti Monor|1:2:~a') @('Ma souris|souris|77|Battery Hub|1:2:~a')) 'VXE R1 SE 78'
    Test-Egal 'deux souris identiques restent deux' (& $fusion @() @('VXE R1 SE|souris|78|Opti Monor|1:2:~a', 'VXE R1 SE|souris|40|Opti Monor|1:2:~b')) 'VXE R1 SE 78, VXE R1 SE 40'
    $remplacee = { param($gHub, $source, $autre) $E.GetMethod('Remplacee').Invoke($null, [object[]]@([bool]$gHub, [string]$source, [string]$autre)) }
    Test-Egal 'souris Logitech lue avec, puis sans G HUB' "$(& $remplacee $true 'Opti Monor' 'G HUB') $(& $remplacee $false 'G HUB' 'Opti Monor') $(& $remplacee $true 'G HUB' 'G HUB')" 'True True False'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.GetBaseException().Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
