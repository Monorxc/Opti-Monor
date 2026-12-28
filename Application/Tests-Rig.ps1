# Vérifie Lanceur\Rig.cs : la batterie du casque RIG, avec un faux casque. Aucun appareil branché n'est ouvert ni interrogé.
# Les messages « vrais » ont été enregistrés sur un RIG 800 (allumé, éteint, volume) et sur des casques Razer qui parlent de la même façon.
#   powershell -File Tests-Rig.ps1
$ErrorActionPreference = 'Stop'
$lanceur = Join-Path $PSScriptRoot 'Lanceur'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorRig-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

$faux = @'
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Pipes;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;
// Un casque et son récepteur. Tout ce qui est envoyé est noté.
class FauxCasque : ILigne
{
    public List<string> Envois = new List<string>();
    public bool Muet, Eteint, SansControle, Perdu, Refus, Occupe, Bavard, SansE6;
    public int Pourcent = -1, Cable = -1, Tension, Autre;   // -1 et 0 : pas de réponse. Autre : une longueur menteuse
    public bool Relaye; public int Etranges;
    readonly Queue<byte[]> arrives = new Queue<byte[]>();
    byte trame; int recus;
    static readonly byte[] Restes = Essai.Octets("50 49 01 C0 AD 5D A5 00 03 00 11 B0 17 50 49 08 E6 F7 0E 2D 00 04 00 21 01 01 07 50 49 08 E6 F7");   // un vieux message, avec un faux niveau de 7 %
    void Repondre(params byte[][] trames)
    {
        var m = new byte[64]; Restes.CopyTo(m, 30); int n = 2;
        foreach (var t in trames) { m[n] = 0x50; m[n + 1] = 0x49; m[n + 2] = t[0]; m[n + 3] = trame++; m[n + 8] = (byte)(t.Length - 1); Array.Copy(t, 1, m, n + 10, t.Length - 1); n += 9 + t.Length; }
        m[0] = 2; m[1] = (byte)(n - 2); if (n < 30) Array.Copy(Restes, 0, m, n, 30 - n);
        arrives.Enqueue(m);
    }
    public bool Envoyer(byte[] m)
    {
        Envois.Add(Essai.Hexa(m.Skip(5).Take(m[2])));
        if (m.Length != 64 || m[0] != 2 || m[1] != 0x80 || m[5] != 0x50 || m[6] != 0x41 || m.Skip(5 + m[2]).Any(x => x != 0)) { Etranges++; return true; }
        var seul = (byte[])m.Clone(); seul[3] = seul[4] = 0; int c = Rig.Controle(seul), lu = m[3] + 256 * m[4];
        if (lu != (SansControle ? 0 : c)) return true;   // mauvais contrôle : ignoré
        recus++;
        if (Muet || Perdu && recus % 2 == 1) return true;
        byte g = m[7], n = (byte)(0x80 | m[8]), q = m[10];
        if (Bavard) { Repondre(new byte[] { 0x11, 0x20, 0xE9, 0 }); Repondre(new byte[] { 0x11, 0x20, 0, 0 }, new byte[] { 0x08, 0x20, 2, 1, 1 }); }
        if (g == 0x0E && m[9] == 1 && q == 0xE6 && !SansE6) Repondre(new byte[] { 1, g, n, 0 }, new byte[] { g, q, (byte)(Eteint ? 0x13 : 0x1B) });
        else if (g == 0x0E && m[9] == 1 && q == 0xE3) Repondre(new byte[] { 1, g, n, 0 }, new byte[] { g, q, (byte)(Eteint ? 0 : 1) });
        else if (g == 0x0E && q == 0xE1) { if (!Refus) Relaye = m[11] == 1; Repondre(new byte[] { 1, g, n, (byte)(Refus ? 1 : 0) }); }
        else if (g == 8 && Relaye && q == 0x21 && Pourcent >= 0) { Repondre(new byte[] { 1, g, n, 0 }); Repondre(new byte[] { g, q, 1, 1, (byte)Pourcent }); }
        else if (g == 8 && Relaye && q == 0x2A && Cable >= 0) Repondre(new byte[] { g, q, 1, 1, (byte)Cable });
        else if (g == 6 && Relaye && Tension > 0) Repondre(new byte[] { 1, g, n, 0, (byte)Tension, (byte)(Tension >> 8), 0, 0 });
        return true;
    }
    public byte[] Recevoir(int attente) { if (arrives.Count > 0) return arrives.Dequeue(); Thread.Sleep(Math.Min(attente, 700)); return null; }
    public void Dispose() { }
}
static class Essai
{
    public static byte[] Octets(string h) { return h.Split(' ').Select(x => Convert.ToByte(x, 16)).ToArray(); }
    public static string Hexa(IEnumerable<byte> o) { return BitConverter.ToString(o.ToArray()).Replace("-", " "); }
    public static string Message(string demande, bool controle) { var m = Rig.Message(Octets(demande), controle); return m.Length + " " + Hexa(m.Take(5 + m[2])) + (m.Skip(5 + m[2]).All(x => x == 0) ? "" : " ?"); }
    public static string Trames(string message) { return string.Join(" | ", Rig.Trames(Octets(message)).Select(t => t[2].ToString("X2") + ":" + Hexa(t.Skip(10)))); }
    static string Dire(LectureRig r) { return r.Etat + (r.Etat == "lu" ? " " + (r.Environ ? "environ " : "") + r.Pourcent + (r.Charge ? "+" : "") : ""); }
    public static string Lire(FauxCasque f, List<string> journal) { return Dire(new Rig(f, journal).Lire()); }
    public static string Juger(int niveau, int cable, int tension) { return Dire(Rig.Juger(new LectureRig { Tension = tension }, niveau, cable)); }
    public static string Estimer() { return string.Join(" ", new[] { 3000, 3300, 3680, 3800, 3950, 4150, 4300 }.Select(Rig.Estimer)); }

    // La vraie lecture d'un appareil, sur un tuyau de Windows à la place du casque.
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFile(string n, uint acces, uint partage, IntPtr s, uint creation, uint options, IntPtr t);
    public static string ParWindows(FauxCasque f, bool debranche)
    {
        var nom = "OptiMonorRig" + Guid.NewGuid().ToString("N");
        using (var casque = new NamedPipeServerStream(nom, PipeDirection.InOut, 1, PipeTransmissionMode.Message, PipeOptions.Asynchronous))
        {
            var h = CreateFile(@"\\.\pipe\" + nom, 0xC0000000, 0, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
            casque.WaitForConnection();
            new Thread(() =>
            {
                try
                {
                    var m = new byte[64];
                    for (int i = 0; casque.Read(m, 0, 64) == 64; i++)
                    {
                        if (debranche && i == 2) { casque.Disconnect(); return; }
                        f.Envoyer((byte[])m.Clone());
                        for (byte[] r; (r = f.Recevoir(0)) != null;) { Thread.Sleep(40); casque.Write(r, 0, 64); }
                    }
                }
                catch (Exception) { }
            }) { IsBackground = true }.Start();
            using (var l = new LigneHid(new FileStream(h, FileAccess.ReadWrite, 1, true), 64, 64)) return Dire(new Rig(l, new List<string>()).Lire());
        }
    }
}
'@

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    [IO.File]::WriteAllText("$Temp\Faux.cs", $faux, [Text.UTF8Encoding]::new($true))
    $types = Add-Type -PassThru -IgnoreWarnings -WarningAction SilentlyContinue -Path (@('Batteries', 'Langue', 'Verrou', 'Appareils', 'Rig', 'Pilotes', 'Jeux', 'Icones', 'Raccourcis', 'Manettes', 'Cachees' | ForEach-Object { "$lanceur\$_.cs" }) + "$Temp\Faux.cs") -ReferencedAssemblies System.Core, System.Drawing, System.Windows.Forms, System.Web.Extensions, UIAutomationClient, UIAutomationTypes, WindowsBase
    $partout = [Reflection.BindingFlags]'Static, Public, NonPublic'
    $typeCasque = $types | Where-Object { $_.Name -eq 'FauxCasque' }; $typeEssai = $types | Where-Object { $_.Name -eq 'Essai' }; $typeRig = $types | Where-Object { $_.Name -eq 'Rig' }
    function Invoke-Essai([string]$Nom) { $a = [object[]]::new($args.Count); for ($i = 0; $i -lt $a.Count; $i++) { $a[$i] = $args[$i].psobject.BaseObject }; try { $typeEssai.GetMethod($Nom, $partout).Invoke($null, $a) } catch { throw $_.Exception.GetBaseException() } }
    # Une lecture complète. $script:Casque garde ce qui lui a été envoyé, $script:Journal ce qui serait écrit pour comprendre un échec.
    function Read-Faux([hashtable]$Etat) {
        $script:Casque = [Activator]::CreateInstance($typeCasque); foreach ($c in $Etat.Keys) { $script:Casque.$c = $Etat[$c] }
        $script:Journal = [Collections.Generic.List[string]]::new()
        $montre = [Diagnostics.Stopwatch]::StartNew(); $lu = Invoke-Essai Lire $script:Casque $script:Journal; $script:Duree = $montre.ElapsedMilliseconds
        foreach ($e in $script:Casque.Envois) { if ($e -notmatch '^50 41 (0E .. (01 E[63]|02 E1 0[01])|08 .. 03 2[1A] 00 00|06 .. 01 00 31)$') { $script:Casque.Etranges++ } }
        "$lu$(if ($script:Casque.Etranges) { ' message interdit !' })$(if ($script:Casque.Relaye) { ' pas remis !' })"
    }

    Write-Host "`nMessages"
    Test-Egal 'contrôle : la valeur de référence' ('{0:X4}' -f $typeRig.GetMethod('Controle').Invoke($null, @(, [Text.Encoding]::ASCII.GetBytes('123456789')))) '31C3'
    Test-Egal 'question au récepteur, comme sur un vrai casque' (Invoke-Essai Message '50 41 0E 01 01 E6' $true) '64 02 80 06 1A 40 50 41 0E 01 01 E6'
    Test-Egal 'début du relais, comme sur un vrai casque' (Invoke-Essai Message '50 41 0E 03 02 E1 01' $true) '64 02 80 07 BD BD 50 41 0E 03 02 E1 01'
    Test-Egal 'fin du relais, comme sur un vrai casque' (Invoke-Essai Message '50 41 0E 08 02 E1 00' $true) '64 02 80 07 72 DE 50 41 0E 08 02 E1 00'
    Test-Egal 'tension, comme sur un vrai casque' (Invoke-Essai Message '50 41 06 06 01 00 31' $true) '64 02 80 07 F6 5D 50 41 06 06 01 00 31'
    Test-Egal 'sans contrôle' (Invoke-Essai Message '50 41 0E 01 01 E6' $false) '64 02 80 06 00 00 50 41 0E 01 01 E6'
    Test-Egal 'vrai RIG : casque éteint, puis allumé' "$(Invoke-Essai Trames '02 0E 50 49 08 FD FD F5 A5 00 04 00 20 02 01 00'), $(Invoke-Essai Trames '02 0E 50 49 08 FF 9D 17 A6 00 04 00 20 02 01 01')" '08:20 02 01 00, 08:20 02 01 01'
    Test-Egal 'vrai RIG : trois messages en un' (Invoke-Essai Trames '02 27 50 49 01 C0 AC 5D A5 00 03 00 11 AF 18 50 49 01 C0 AD 5D A5 00 03 00 11 B0 17 50 49 11 C9 AD 5D A5 00 03 00 20 00 00 00 00') '01:11 AF 18 | 01:11 B0 17 | 11:20 00 00'
    Test-Egal 'vrai RIG : les restes d''un ancien message sont ignorés' (Invoke-Essai Trames '02 0D 50 49 11 CA BD 5D A5 00 03 00 20 E9 00 50 49 01 C0 AD 5D A5 00 03 00 11 B0 17') '11:20 E9 00'
    Test-Egal 'messages abîmés' "$(Invoke-Essai Trames '02 0E 50 49 08'), $(Invoke-Essai Trames '02 0E 50 49 08 FF 9D 17 A6 00 FF 00 20 02 01 01'), $(Invoke-Essai Trames '01 0E 50 49 08 FF 9D 17 A6 00 04 00 20 02 01 01'), $(Invoke-Essai Trames '02')" ', , , '

    Write-Host "`nUne lecture complète"
    Test-Egal 'le niveau' (Read-Faux @{ Pourcent = 78; Cable = 0; Tension = 4010 }) 'lu 78'
    Test-Egal 'ce qui est envoyé, dans l''ordre' (($script:Casque.Envois | ForEach-Object { $_.Substring(6, 2) + $_.Substring(11) }) -join ', ') '0E 01 E6, 0E 02 E1 01, 08 03 21 00 00, 08 03 2A 00 00, 06 01 00 31, 0E 02 E1 00'
    Test-Egal "rapide ($($script:Duree) ms)" ($script:Duree -lt 700) 'True'
    Test-Egal 'tout est noté' "$($script:Journal.Count) $($script:Journal[0].Substring(10)) $($script:Journal[1].Substring(10).StartsWith('< 02 19 50 49 01'))" '13 > 02 80 06 1A 40 50 41 0E 01 01 E6 True'
    Test-Egal 'en charge, chargé' "$(Read-Faux @{ Pourcent = 40; Cable = 1; Tension = 4100 }), $(Read-Faux @{ Pourcent = 100; Cable = 2; Tension = 4180 })" 'lu 40+, lu 100+'
    Test-Egal 'récepteur sans contrôle' (Read-Faux @{ SansControle = $true; Pourcent = 78; Cable = 0; Tension = 4010 }) 'lu 78'
    Test-Egal 'récepteur qui ne connaît que l''autre question' (Read-Faux @{ SansE6 = $true; Pourcent = 78; Cable = 0; Tension = 4010 }) 'lu 78'
    Test-Egal 'une question sur deux perdue' (Read-Faux @{ Perdu = $true; Pourcent = 78; Cable = 0; Tension = 4010 }) 'lu 78'
    Test-Egal 'pendant qu''on tourne le volume' (Read-Faux @{ Bavard = $true; Pourcent = 78; Cable = 0; Tension = 4010 }) 'lu 78'
    Test-Egal 'niveau seul' (Read-Faux @{ Pourcent = 78 }) 'lu 78'
    Test-Egal 'tension seule : environ, arrondi à 10' (Read-Faux @{ Tension = 3948 }) 'lu environ 70'

    Write-Host "`nQuand ça ne marche pas, rien n'est insisté"
    Test-Egal 'récepteur muet' (Read-Faux @{ Muet = $true }) 'muet'
    Test-Egal "seule la question au récepteur est partie ($($script:Duree) ms)" "$($script:Casque.Envois.Count) $(@($script:Casque.Envois | Where-Object { $_ -notmatch '^50 41 0E .. 01 E[63]$' }).Count) $($script:Duree -lt 4000)" '8 0 True'
    Test-Egal 'casque éteint : une seule question' "$(Read-Faux @{ Eteint = $true; Pourcent = 78 }) $($script:Casque.Envois.Count)" 'eteint 1'
    Test-Egal 'casque éteint, autre question' (Read-Faux @{ Eteint = $true; SansE6 = $true; Pourcent = 78 }) 'eteint'
    Test-Egal 'relais refusé : rien au casque, et retour demandé' "$(Read-Faux @{ Refus = $true; Pourcent = 78 }) $(@($script:Casque.Envois | Where-Object { $_ -match '^50 41 0[68]' }).Count) $($script:Casque.Envois[-1] -match 'E1 00$')" 'muet 0 True'
    Test-Egal 'casque sans niveau : remis comme avant' (Read-Faux @{ }) 'sans'
    Test-Egal "jamais trop long ($($script:Duree) ms)" ($script:Duree -lt 5500) 'True'

    Write-Host "`nUn niveau impossible n'est pas cru"
    Test-Egal 'tension estimée' (Invoke-Essai Estimer) '0 0 10 36 70 100 100'
    Test-Egal 'loin de la tension' "$(Invoke-Essai Juger 5 0 4100), $(Invoke-Essai Juger 100 0 3600)" 'lu environ 90, lu environ 10'
    Test-Egal 'plus de 100, ou 0 sans câble' "$(Invoke-Essai Juger 200 0 3950), $(Invoke-Essai Juger 200 0 0), $(Invoke-Essai Juger 0 0 0)" 'lu environ 70, sans, sans'
    Test-Egal 'en charge, la tension ne prouve rien' (Invoke-Essai Juger 40 1 4180) 'lu 40+'
    Test-Egal 'presque vide' "$(Invoke-Essai Juger 3 0 3400), $(Invoke-Essai Juger (-1) 0 3300)" 'lu 3, lu environ 5'

    Write-Host "`nPar Windows"
    $neufCasque = { param([hashtable]$Etat) $f = [Activator]::CreateInstance($typeCasque); foreach ($c in $Etat.Keys) { $f.$c = $Etat[$c] }; $f }
    Test-Egal 'les messages passent, même en retard' (Invoke-Essai ParWindows (& $neufCasque @{ Pourcent = 64; Cable = 0; Tension = 3900 }) $false) 'lu 64'
    Test-Egal 'pendant qu''on tourne le volume' (Invoke-Essai ParWindows (& $neufCasque @{ Bavard = $true; Pourcent = 64; Cable = 0; Tension = 3900 }) $false) 'lu 64'
    Test-Egal 'débranché au milieu : aucune erreur' (Invoke-Essai ParWindows (& $neufCasque @{ Pourcent = 64; Cable = 0; Tension = 3900 }) $true) 'sans'

    Write-Host "`nSeulement ce casque, et seulement avec l'accord de la personne"
    Test-Egal 'ce récepteur, aucun autre de la marque' "$($typeRig.GetMethod('EstLui').Invoke($null, @(0x3285, 0x0A75))) $($typeRig.GetMethod('EstLui').Invoke($null, @(0x3285, 0x0A74))) $($typeRig.GetMethod('EstLui').Invoke($null, @(0x1532, 0x0A75)))" 'True False False'
    $permis = { param($texte) if ($null -ne $texte) { [IO.File]::WriteAllText("$Temp\batteries.json", $texte) }; $typeRig.GetMethod('Permis').Invoke($null, @("$Temp\batteries.json")) }
    Test-Egal 'pas de fichier, fichier abîmé, rien de dit, non, oui' "$(& $permis $null) $(& $permis '{"Rig":tr') $(& $permis '{"Actif":true}') $(& $permis '{"Rig":false}') $(& $permis '{"Rig":true}')" 'False False False False True'
    $maintenant = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
    [IO.File]::WriteAllText("$Temp\batteries.tsv", (('RIG 800 PRO', 'Opti Monor'), ('Casque RIG', 'Opti Monor'), ('RIG 600', 'Windows'), ('HyperX Cloud II', 'Opti Monor'), ('Brightwave', 'Opti Monor') | ForEach-Object { "$($_[0])`tcasque`t50`t0`t$maintenant`t$($_[1])`t.`n" }) -join '')
    $gardees = { ($types | Where-Object { $_.Name -eq 'Sources' }).GetMethod('Lire', $partout).Invoke($null, @("$Temp\batteries.tsv", $true)) | ForEach-Object { $_.Nom } }
    [void](& $permis '{"Rig":true}'); Test-Egal 'les dernières mesures, avec accord' ((& $gardees) -join ', ') 'Brightwave, Casque RIG, HyperX Cloud II, RIG 600, RIG 800 PRO'
    [void](& $permis '{"Rig":false}'); Test-Egal 'accord retiré : les siennes disparaissent, pas les autres' ((& $gardees) -join ', ') 'Brightwave, HyperX Cloud II, RIG 600'
    Test-Egal 'sans accord, aucune lecture ne part' "$($typeRig.GetMethod('Batteries').Invoke($null, @("$Temp\batteries.json", 0)).Count) $($null -eq $typeRig.GetField('tache', $partout).GetValue($null))" '0 True'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
