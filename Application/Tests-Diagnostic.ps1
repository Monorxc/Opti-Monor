# Vérifie les onglets Événements et Conseils avec un faux journal de Windows et de faux PC. Une seule vraie lecture de chaque, sans rien changer.
#   powershell -STA -File Tests-Diagnostic.ps1
#   powershell -STA -File Tests-Diagnostic.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorDiagnostic-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}
function Wait-Fenetre([scriptblock]$Condition = { $false }, [double]$Secondes = 5) {
    $limite = [datetime]::Now.AddSeconds($Secondes)
    while ([datetime]::Now -lt $limite) {
        $Fenetre.Dispatcher.Invoke([Action] { }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 20
    }
}
function Wait-Libre { Wait-Fenetre { -not $script:Occupe } 30 }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Libre }
# La petite fenêtre, en texte : « Nom (détail) », séparés par « | ».
function Get-Fiche {
    if ($UI.Fiche.Visibility -ne 'Visible') { return 'fermée' }
    @($UI.LignesFiche.Children | ForEach-Object {
            if ($_.Tag -eq 'Groupe') { return "[$($_.Text)]" }
            $t = $_.FindName('Nom').Text
            if ($_.FindName('Detail').Text) { $t += " ($($_.FindName('Detail').Text))" }
            if ($_.FindName('Apres').Text) { $t += " : $($_.FindName('Avant').Text) → $($_.FindName('Apres').Text)" }
            if ($_.FindName('Souci').Text) { $t += " ! $($_.FindName('Souci').Text)" }
            $t
        }) -join ' | '
}
function Save-Image([string]$Nom) {
    if (-not $Captures) { return }
    Wait-Fenetre -Secondes 0.4
    $racine = $Fenetre.Content
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $fond = [Windows.Media.DrawingVisual]::new(); $dessin = $fond.RenderOpen()
    $dessin.DrawRectangle($Fenetre.Background, $null, [Windows.Rect]::new(0, 0, $racine.ActualWidth, $racine.ActualHeight)); $dessin.Close()
    $image.Render($fond); $image.Render($racine)
    $png = [Windows.Media.Imaging.PngBitmapEncoder]::new(); $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
    $flux = [IO.File]::Create((Join-Path $Captures "$Nom.png")); $png.Save($flux); $flux.Close()
}

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    foreach ($nom in 'Ecrans', 'Profils', 'Nettoyage', 'Resultat', 'Maj', 'Options', 'Barre', 'Bilan', 'Dernier', 'Suivi', 'Evenements', 'Conseils') { Set-Variable "Fichier$nom" (Join-Path $Temp "$nom.json") }
    # Rien de ce qui est réel ne doit bouger ni s'ouvrir.
    function Set-Alimentation { throw 'interdit pendant les tests' }
    function Start-Sommeil { throw 'interdit pendant les tests' }
    function Set-FrequenceSouris { throw 'interdit pendant les tests' }; function Set-DpiSouris { throw 'interdit pendant les tests' }
    function Start-Tache { throw 'interdit pendant les tests' }
    function Read-Souris { }
    function Read-Batteries { }
    $script:PagesOuvertes = @()
    function Open-Page([string]$Adresse) { $script:PagesOuvertes += $Adresse }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()

    Write-Host 'Événements : lecture'
    $maintenant = [datetime]::Now
    function New-Message([string]$Source, [int]$Id, [int]$Niveau, [double]$Heures, $Valeurs, [string]$Texte = 'texte de Windows') {
        [pscustomobject]@{ ProviderName = $Source; Id = $Id; Level = $Niveau; TimeCreated = $maintenant.AddHours(-$Heures); Properties = @($Valeurs | ForEach-Object { [pscustomobject]@{ Value = $_ } }); Message = $Texte }
    }
    $midi = ($maintenant - [datetime]::Today.AddDays(-21).AddHours(12)).TotalHours   # le même jour tous les deux, quelle que soit l'heure du test
    $noyau = 'Microsoft-Windows-Kernel-Power'; $materiel = 'Microsoft-Windows-WHEA-Logger'; $dcom = 'Microsoft-Windows-DistributedCOM'
    $script:FauxJournal = @(
        New-Message $dcom 10016 3 1
        New-Message $dcom 10016 3 72
        New-Message $dcom 10010 2 480
        New-Message 'Application Error' 1000 2 2 @('jeu.exe', '1', 'x', 'moteur.dll') "Nom : jeu.exe`nCode : 0xc0000005`nChemin : C:\Users\Moi\jeu.exe"
        New-Message 'Application Error' 1000 2 3 @('svchost.exe', '1', 'x', 'service.dll')
        New-Message '.NET Runtime' 1026 2 2 @("Application : jeu.exe`r`nVersion : 4")
        New-Message '.NET Runtime' 1026 2 5 @("Application : outil.exe`r`nVersion : 4")
        New-Message $noyau 41 1 30 @(159, 0, 0, 0, 0, 0, 0)
        New-Message 'EventLog' 6008 2 30
        New-Message 'Microsoft-Windows-WER-SystemErrorReporting' 1001 2 29.9 @('0x0000009f (0x0000000000000003, 0x1)') 'Erreur : 0x0000009f (0x0000000000000003).'
        New-Message $noyau 41 1 200 @(0, 0, 0, 0, 0, 0, 134422842128823187)
        New-Message $noyau 41 1 900 @(0, 0, 0, 0, 0, 0, 0)
        New-Message $materiel 19 3 $midi
        New-Message $materiel 18 2 ($midi + 0.1)
        New-Message $materiel 17 3 1
        New-Message 'Service Control Manager' 7034 2 10 @('Truc', 1)
        New-Message 'Service Control Manager' 7031 2 100 @('Truc', 2)
        New-Message 'Service Control Manager' 7034 2 300 @('Truc', 3)
        New-Message 'Logiciel X' 5 2 1 $null "Impossible d'ouvrir le port.`nDétails"
        New-Message 'Logiciel X' 5 2 2 $null "Impossible d'ouvrir le port.`nDétails"
        New-Message 'Logiciel X' 5 2 3 $null "Impossible d'ouvrir le port.`nDétails"
        New-Message 'Logiciel Y' 7 3 1 $null ''
        New-Message 'EventLog' 6005 4 2000
    )
    $sujet = { param($source, $id, $texte) Get-SujetEvenement (New-Message $source $id 2 1 @($texte)) (Find-Connu $source $id) }
    Test-Egal 'le nom du programme, dans la langue de Windows' "$(& $sujet '.NET Runtime' 1026 "Anwendung: spiel.exe`r`nFrameworkversion: v4"), $(& $sujet '.NET Runtime' 1026 "Application : jeu.exe`r`nVersion : 4"), $(& $sujet MsiInstaller 11708 'Produkt: Mein Programm -- Installation fehlgeschlagen.'), $(& $sujet MsiInstaller 11708 'Produit : Mon appli -- Échec.')" 'spiel.exe, jeu.exe, Mein Programm, Mon appli'
    $script:FauxDossier = Join-Path $Temp 'Minidump'; [void](New-Item -ItemType Directory -Path $script:FauxDossier)
    function Get-DossierRapports { $script:FauxDossier }
    # Le vrai Read-Journal, avec un faux Windows : des messages, et l'erreur qui les accompagne.
    function Get-WinEvent { [CmdletBinding()] param($FilterHashtable, $MaxEvents, [switch]$Oldest) $script:FauxLus; if ($script:FausseErreur) { Write-Error -Message $script:FausseErreur -ErrorId $script:FausseErreur }; if ($script:FaussePanne) { throw $script:FaussePanne } }
    $journalFaux = { param($lus, $erreur, $panne) $script:FauxLus = $lus; $script:FausseErreur = $erreur; $script:FaussePanne = $panne; try { "$(@(Read-Journal @{}).Count)" } catch { "panne : $($_.Exception.Message)" } }
    Test-Egal 'un message sans texte n''empêche pas de lire les autres' "$(& $journalFaux (1, 2, 3) 'Texte introuvable') / $(& $journalFaux @() 'NoMatchingEventsFound') / $(& $journalFaux @() 'NoMatchingProvidersFound' 'Paramètre incorrect') / $(& $journalFaux @() 'Journal illisible') / $(& $journalFaux @() '' 'service arrêté')" '3 / 0 / 0 / panne : Journal illisible / panne : service arrêté'
    Remove-Item function:Get-WinEvent
    Test-Egal 'disques : retiré sans éjecter, réparé, abîmé' ((140, 130, 55, 211 | ForEach-Object { (Find-Connu 'Microsoft-Windows-Ntfs' $_).Gravite }) -join ', ') 'Surveiller, Normal, Grave, Grave'
    function Read-Journal($Filtre, [int]$Maximum = 500, [switch]$Ancien) {
        $script:FauxJournal | Where-Object {
            (-not $Filtre.ProviderName -or $_.ProviderName -in $Filtre.ProviderName) -and (-not $Filtre.Id -or $_.Id -in $Filtre.Id) -and
            (-not $Filtre.Level -or $_.Level -in $Filtre.Level) -and (-not $Filtre.StartTime -or $_.TimeCreated -ge $Filtre.StartTime)
        } | Sort-Object TimeCreated -Descending:(-not $Ancien) | Select-Object -First $Maximum
    }
    Test-Egal 'codes d''erreur' (('159', '0x0000009f (0x3)', '0x1000007e', '0', '', '0x00000124', '0xc000021a') | ForEach-Object { "[$(ConvertTo-CodeErreur $_)]" }) '[0x9F] [0x9F] [0x7E] [] [] [0x124] [0xC000021A]'
    $a = Get-AnalyseEvenements
    $lireGroupe = { param($cle) $g = $a.Groupes | Where-Object { $_.Cle -eq $cle }; "$($g.Jour) $($g.Semaine) $($g.Mois)" }
    Test-Egal 'même explication, un seul groupe : jour, semaine, mois' (& $lireGroupe $dcom) '1 2 3'
    Test-Egal 'services : 7031 et 7034 ensemble' (& $lireGroupe 'Service Control Manager 7031 Truc') '1 2 3'
    Test-Egal 'un groupe par programme' ((($a.Groupes | Where-Object { $_.Source -eq 'Application Error' }).Sujet | Sort-Object) -join ', ') 'jeu.exe, svchost.exe (service.dll)'
    Test-Egal 'plantages, du plus récent au plus ancien' (($a.Plantages | ForEach-Object { "$($_.Type)$($_.Code)x$($_.Nombre)" }) -join ' ') 'EcranBleu0x9Fx1 Boutonx1 Materielx2 Arretx1'
    Test-Egal 'début du journal' $a.Depuis $maintenant.AddHours(-2000).ToString('s')
    $script:FauxJournal = @($script:FauxJournal | Where-Object { $_.Id -ne 41 -or $_.Properties[0].Value -ne 159 })
    Test-Egal 'écran bleu noté une seule fois par Windows' (@((Get-AnalyseEvenements).Plantages)[0] | ForEach-Object { "$($_.Type) $($_.Code)" }) 'EcranBleu 0x9F'

    $journal = $script:FauxJournal
    $rapport = 'Microsoft-Windows-WER-SystemErrorReporting'
    $direPlantages = { (Get-Plantages | ForEach-Object { "$($_.Type) $($_.Code)$(if ($_.Materiel) { " materiel $($_.Materiel)" })$(if ($_.Pilote) { " pilote $($_.Pilote)" }) x$($_.Nombre)" }) -join ', ' }
    $script:FauxJournal = @((New-Message $noyau 41 1 5 @(209, 0, 0, 0, 0, 0, 0)), (New-Message $rapport 1001 2 4.99 @('0x000000d1 (0x1)')), (New-Message $noyau 41 1 4.85 @(159, 0, 0, 0, 0, 0, 0)), (New-Message $rapport 1001 2 4.84 @('0x0000009f (0x3)')))
    Test-Egal 'deux écrans bleus à 9 minutes : deux, pas trois' (& $direPlantages) 'EcranBleu 0x9F x1, EcranBleu 0xD1 x1'
    $script:FauxJournal = @((New-Message $noyau 41 1 5 @(292, 0, 0, 0, 0, 0, 0)), (New-Message $rapport 1001 2 4.99 @('0x00000124 (0x0)')), (New-Message $materiel 18 2 4.98), (New-Message 'Display' 4101 3 5.05), (New-Message $materiel 19 3 90))
    Test-Egal 'erreur du matériel autour d''un écran bleu : le même plantage' (& $direPlantages) 'EcranBleu 0x124 materiel 1 pilote 1 x1, Materiel  x1'
    $script:Evenements = @{ Plantages = @(Get-Plantages); Depuis = $maintenant.AddDays(-60).ToString('s') }
    Test-Egal 'elle est quand même comptée' (Get-Stabilite | ForEach-Object { "$($_.Materiels) $($_.Pilotes)" }) '2 1'
    Show-Plantages
    Test-Egal 'et montrée sur la ligne du plantage' ((Get-Fiche) -like '*écran bleu (Code 0x124*Au même moment, Windows a noté une erreur du processeur ou de la mémoire. Au même moment, la carte graphique n''a pas répondu à temps.)*') 'True'
    Invoke-Clic $UI.FermerFiche
    $script:FauxJournal = @(foreach ($i in 1..600) { New-Message $materiel 17 3 ($i / 10) }) + @(New-Message $materiel 19 3 200)
    Test-Egal 'une vraie erreur derrière 600 messages sans conséquence' (& $direPlantages) 'Materiel  x1'

    Write-Host "`nÉcrans bleus : lire les rapports"
    # Un petit rapport comme Windows les écrit. Même format que les vrais, vérifié avec le débogueur de Microsoft.
    function ConvertTo-Adresse([string]$Texte) { [Convert]::ToUInt64($Texte, 16) }
    function New-FauxRapport([string]$Nom, $R) {
        $entete = [byte[]]::new(0x2080)
        $u32 = { param($p, $v) [BitConverter]::GetBytes([uint32]$v).CopyTo($entete, $p) }; $u64 = { param($p, $v) [BitConverter]::GetBytes([uint64]$v).CopyTo($entete, $p) }
        [Text.Encoding]::ASCII.GetBytes('PAGEDU64').CopyTo($entete, 0)
        & $u32 0x38 $R.Code; & $u32 0xF98 4; & $u64 0xFA8 $R.Date.ToFileTimeUtc(); & $u64 0x1030 ([uint64](13320 * 1e7))
        for ($i = 0; $i -lt 4; $i++) { & $u64 (0x40 + 8 * $i) $R.Parametres[$i] }
        $suite = [IO.MemoryStream]::new(); $e = [IO.BinaryWriter]::new($suite); $ici = { 0x2080 + $suite.Position }
        & $u32 0x2028 (& $ici); & $u32 0x202C (8 * @($R.Pile).Count); foreach ($v in $R.Pile) { $e.Write([uint64]$v) }
        $noms = @{}; foreach ($m in $script:FauxModules) { $noms[$m.Nom] = & $ici; $e.Write([uint32]$m.Nom.Length); $e.Write([Text.Encoding]::Unicode.GetBytes($m.Nom)); while ($suite.Position % 8) { $e.Write([byte]0) } }
        & $u32 0x2030 (& $ici); & $u32 0x2034 $script:FauxModules.Count
        foreach ($m in $script:FauxModules) { $l = [byte[]]::new(0x90); [BitConverter]::GetBytes([uint32]$noms[$m.Nom]).CopyTo($l, 0); [BitConverter]::GetBytes([uint64]$m.Base).CopyTo($l, 0x38); [BitConverter]::GetBytes([uint32]0x10000).CopyTo($l, 0x48); [BitConverter]::GetBytes([uint32]777).CopyTo($l, 0x88); $e.Write($l) }
        if ($R.Designe) { & $u32 0x2040 $noms[$R.Designe] }
        if ($R.Memoire) {
            & $u32 0x2078 (& $ici); & $u32 0x207C $R.Memoire.Count; $ou = (& $ici) + 16 * $R.Memoire.Count
            foreach ($a in $R.Memoire.Keys) { $e.Write([uint64]$a); $e.Write([uint32]$ou); $e.Write([uint32]8); $ou += 8 }
            foreach ($a in $R.Memoire.Keys) { $e.Write([uint64]$R.Memoire[$a]) }
        }
        $chemin = Join-Path $script:FauxDossier $Nom; [IO.File]::WriteAllBytes($chemin, [byte[]]($entete + $suite.ToArray())); $chemin
    }
    $n = 0; $script:FauxModules = @(foreach ($m in 'ntoskrnl.exe', 'hal.dll', 'tcpip.sys', 'UsbHub3.sys', 'nvlddmkm.sys', 'RTCore64.sys', 'inconnu.sys', 'bidule.sys') { $n++; @{ Nom = $m; Base = ConvertTo-Adresse ('fffff800{0:x2}000000' -f (16 + $n)) } })
    $dans = { param($nom, $plus = 0x123) ($script:FauxModules | Where-Object { $_.Nom -eq $nom }).Base + [uint64]$plus }
    function Get-InfosPilote([string]$Nom) { if ($Nom -eq 'inconnu.sys') { @{ Editeur = 'Truc Inc.'; Description = 'Pilote Truc'; Version = '1.2.0.0'; Chemin = 'C:\x'; Marque = 777 } } elseif ($Nom -eq 'bidule.sys') { } else { @{ Editeur = 'X'; Description = 'X'; Version = '3.4.0.0'; Chemin = 'C:\x'; Marque = $script:FausseMarque } } }
    $script:FausseMarque = 777; $script:FauxJournal = @(); $quand = [datetime]::Today.AddDays(-3).AddHours(2)
    # Un écran bleu, tel qu'il ressort de l'analyse : pilote, preuve, état.
    $lireBleu = { param($r) Get-ChildItem -LiteralPath $script:FauxDossier | Remove-Item; if (-not $r.Date) { $r.Date = $quand }; if (-not $r.Pile) { $r.Pile = @() }; [void](New-FauxRapport 'a.dmp' $r); @(Get-EcransBleus @())[0] | ForEach-Object { "$($_.Code) $($_.Etat) $($_.Pilote.Fichier) $($_.Pilote.Preuve)" } }
    $nt = & $dans 'ntoskrnl.exe'
    Test-Egal 'code fautif dans un pilote ajouté' (& $lireBleu @{ Code = 0xD1; Parametres = @(40, 2, 0, (& $dans 'inconnu.sys')); Pile = @($nt, (& $dans 'tcpip.sys')) }) '0xD1 Lu inconnu.sys Adresse'
    Test-Egal 'code fautif dans Windows, appelé par un pilote ajouté' (& $lireBleu @{ Code = 0xD1; Parametres = @(40, 2, 0, (& $dans 'tcpip.sys')); Pile = @($nt, (& $dans 'inconnu.sys')) }) '0xD1 Lu inconnu.sys Pile'
    Test-Egal 'aucun pilote ajouté : la partie de Windows' (& $lireBleu @{ Code = 0xD1; Parametres = @(40, 2, 0, (& $dans 'tcpip.sys')); Pile = @($nt) }) '0xD1 Lu tcpip.sys Adresse'
    Test-Egal 'seulement le noyau : personne' (& $lireBleu @{ Code = 0x1E; Parametres = @(0, $nt, 0, 0); Pile = @($nt, (& $dans 'hal.dll')) }) '0x1E Lu  '
    Test-Egal 'carte graphique bloquée' (& $lireBleu @{ Code = 0x116; Parametres = @(1, (& $dans 'nvlddmkm.sys'), 0, 0) }) '0x116 Lu nvlddmkm.sys Adresse'
    Test-Egal 'désigné par Windows : passe avant la pile' (& $lireBleu @{ Code = 0xA; Parametres = @(1, 2, 3, 4); Pile = @((& $dans 'RTCore64.sys'), $nt); Designe = 'inconnu.sys' }) '0xA Lu inconnu.sys Windows'
    Test-Egal 'juste après la fin d''un pilote : pas lui' (& $lireBleu @{ Code = 0xA; Parametres = @(1, 2, 3, (& $dans 'inconnu.sys' 0x10000)) }) '0xA Lu  '
    $veille = @{}; foreach ($m in @('ffff948900000b8', 'ffff948900001000'), @('ffff948900001028', 'ffff948900002000'), @('ffff948900002008', 'ffff948900003000')) { $veille[(ConvertTo-Adresse $m[0].Replace('ffff948900000b8', 'ffff9489000000b8'))] = ConvertTo-Adresse $m[1] }
    $veille[(ConvertTo-Adresse 'ffff948900003018')] = & $dans 'UsbHub3.sys' 0
    Test-Egal 'veille : l''appareil bloqué, pas la pile' (& $lireBleu @{ Code = 0x9F; Parametres = @(3, (ConvertTo-Adresse 'ffff948900009000'), 0, (ConvertTo-Adresse 'ffff948900000000')); Pile = @((& $dans 'RTCore64.sys')); Memoire = $veille }) '0x9F Lu UsbHub3.sys Appareil'
    Test-Egal 'veille : appareil absent du rapport' (& $lireBleu @{ Code = 0x9F; Parametres = @(3, 5, 0, 7); Pile = @((& $dans 'RTCore64.sys')) }) '0x9F Lu RTCore64.sys Pile'
    Test-Egal 'erreur du matériel : aucun pilote accusé' (& $lireBleu @{ Code = 0x124; Parametres = @(0, 0, 0, 0); Pile = @((& $dans 'nvlddmkm.sys')) }) '0x124 Lu  '
    # Mémoire abîmée : le pilote qui passait par là est la victime. Et une adresse visée n'est pas celle du code fautif.
    Test-Egal 'mémoire : le pilote de la pile n''est pas accusé' (((0x1A, 0x4E, 0x12B, 0x109 | ForEach-Object { & $lireBleu @{ Code = $_; Parametres = @((& $dans 'RTCore64.sys'), 0, 0, 0); Pile = @((& $dans 'inconnu.sys')) } }) -join ',') -replace '\s+(?=,|$)') '0x1A Lu,0x4E Lu,0x12B Lu,0x109 Lu'
    Test-Egal 'mémoire ou pilote (0x50) : seulement le code fautif' "$(& $lireBleu @{ Code = 0x50; Parametres = @((& $dans 'RTCore64.sys'), 0, (& $dans 'inconnu.sys'), 0); Pile = @() }) / $(& $lireBleu @{ Code = 0x50; Parametres = @((& $dans 'RTCore64.sys'), 0, $nt, 0); Pile = @((& $dans 'RTCore64.sys')) })" '0x50 Lu inconnu.sys Adresse / 0x50 Lu  '
    Test-Egal 'écriture interdite (0xBE) : pas celui dont la mémoire était visée' (& $lireBleu @{ Code = 0xBE; Parametres = @((& $dans 'RTCore64.sys'), 0, 0, 0); Pile = @($nt, (& $dans 'inconnu.sys')) }) '0xBE Lu inconnu.sys Pile'
    Test-Egal 'adresse visée et code fautif (0xD1) : le code' (& $lireBleu @{ Code = 0xD1; Parametres = @((& $dans 'RTCore64.sys'), 2, 0, (& $dans 'inconnu.sys')); Pile = @() }) '0xD1 Lu inconnu.sys Adresse'
    $null = & $lireBleu @{ Code = 0x124; Parametres = @(0, 0, 0, 0) }
    $b = @(Get-EcransBleus @())[0]
    Test-Egal 'date et durée lues dans le rapport' "$($b.Moment) $($b.Allume) $($b.Exact)" "$($quand.ToString('s')) 13320 True"
    Test-Egal 'pas de pilote : un vrai vide dans le fichier' ((ConvertTo-Json -InputObject $b -Depth 5 -Compress) -match '"Pilote":null') 'True'
    $chemin = New-FauxRapport 'a.dmp' @{ Code = 0xD1; Parametres = @(40, 2, 0, (& $dans 'inconnu.sys')); Pile = @($nt); Date = $quand }
    $octets = [IO.File]::ReadAllBytes($chemin); [IO.File]::WriteAllBytes($chemin, [byte[]]$octets[0..0x2150])
    Test-Egal 'rapport coupé : le code quand même' (@(Get-EcransBleus @())[0] | ForEach-Object { "$($_.Code) $($_.Etat)" }) '0xD1 EnTete'
    # Une taille de pile et une date absurdes, dans un fichier d'un Mo : ni attente sans fin, ni rapport perdu.
    $octets = [byte[]]($octets + [byte[]]::new(1MB)); [BitConverter]::GetBytes([uint32]::MaxValue).CopyTo($octets, 0x202C); [BitConverter]::GetBytes([uint64]::MaxValue).CopyTo($octets, 0xFA8); [IO.File]::WriteAllBytes($chemin, $octets)
    $chrono = [Diagnostics.Stopwatch]::StartNew(); $b = @(Get-EcransBleus @())[0]
    Test-Egal 'rapport abîmé : lu quand même, sans tout bloquer' "$($b.Code) $($b.Etat) $($b.Pilote.Fichier) $($chrono.Elapsed.TotalSeconds -lt 8)" '0xD1 Lu inconnu.sys True'
    [IO.File]::WriteAllText($chemin, 'pas un rapport'); [IO.File]::WriteAllBytes((Join-Path $script:FauxDossier 'vide.dmp'), [byte[]]@())
    Test-Egal 'faux fichiers : ignorés' @(Get-EcransBleus @()).Count 0

    Write-Host "`nÉcrans bleus : relier au journal"
    Get-ChildItem -LiteralPath $script:FauxDossier | Remove-Item
    $script:FauxModules | Where-Object { $_.Nom -eq 'nvlddmkm.sys' } | Out-Null
    [void](New-FauxRapport 'un.dmp' @{ Code = 0x116; Parametres = @(1, (& $dans 'nvlddmkm.sys'), 0, 0); Pile = @(); Date = $quand })
    [void](New-FauxRapport 'deux.dmp' @{ Code = 0x3B; Parametres = @(1, (& $dans 'nvlddmkm.sys'), 0, 0); Pile = @((& $dans 'RTCore64.sys')); Date = $quand.AddDays(1) })
    $faux = { param($jours, $code, $fichier) @{ Type = 'EcranBleu'; Date = $quand.AddDays($jours).AddMinutes(1).ToString('s'); Code = $code; Fichier = $fichier; Parametres = @('0x1') } }
    $script:FauxJournal = @([pscustomobject]@{ ProviderName = 'Windows Error Reporting'; Id = 1001; Level = 4; TimeCreated = $quand.AddDays(-1).AddMinutes(5); Properties = @('LKD_0xD1_IMAGE_inconnu.sys_x', 0, 'BlueScreen', '', '', '', '' | ForEach-Object { [pscustomobject]@{ Value = $_ } }) })
    $bleus = @(Get-EcransBleus @((& $faux 0 '0x116' 'C:\Windows\Minidump\un.dmp'), (& $faux 1 '0x3B' 'C:\Windows\MEMORY.DMP'), (& $faux -1 '0xD1' 'C:\Windows\Minidump\parti.dmp'), (& $faux -2 '0x1A' ''), @{ Type = 'Arret'; Date = $quand.ToString('s') }))
    Test-Egal 'par le nom, par la date, effacé, sans fichier' (($bleus | ForEach-Object { "$($_.Code) $($_.Etat) $($_.Pilote.Fichier) $($_.Pilote.Preuve)".Trim() }) -join ', ') '0x3B Lu nvlddmkm.sys Adresse, 0x116 Lu nvlddmkm.sys Adresse, 0xD1 Efface inconnu.sys Microsoft, 0x1A Efface'
    Test-Egal 'un autre pilote en marche' ($bleus[0].Autres -join ', ') 'MSI Afterburner (RTCore64.sys)'
    $script:FausseMarque = 888
    Test-Egal 'pilote remplacé depuis' ((Get-EcransBleus @()) | Where-Object { $_.Code -eq '0x116' }).Pilote.Change 'True'
    $avant = (ConvertTo-Json -InputObject @{ Bleus = @(Get-EcransBleus @((& $faux 0 '0x116' 'C:\Windows\Minidump\un.dmp'))) } -Depth 5 | ConvertFrom-Json).Bleus
    function Get-DossierRapports { throw 'accès refusé' }
    Test-Egal 'dossier protégé : à lire avec une autorisation' (@(Get-EcransBleus @((& $faux 0 '0x116' 'C:\x\un.dmp')))[0].Etat) 'Refuse'
    Test-Egal 'déjà lu avec une autorisation : gardé, seul le nouveau est à lire' ((Get-EcransBleus @((& $faux 0 '0x116' 'C:\Windows\Minidump\un.dmp'), (& $faux 2 '0x1A' 'C:\x\neuf.dmp')) $avant | ForEach-Object { "$($_.Code) $($_.Etat) $($_.Pilote.Fichier)".Trim() }) -join ', ') '0x1A Refuse, 0x116 Lu nvlddmkm.sys'
    function Get-DossierRapports { $script:FauxDossier }

    Write-Host "`nÉcrans bleus : ce qui avait changé avant"
    $pilote = { param($heures, $appareil, $paquet, $version, $editeur, $classe, $inf = 'oem1.inf', $windows = $false) [pscustomobject]@{ Id = 400; Level = 4; TimeCreated = $quand.AddHours(-$heures); Properties = @($appareil, $inf, $classe, '', $version, $editeur, $windows, '', '', '', '', $true, 0, '', $paquet | ForEach-Object { [pscustomobject]@{ Value = $_ } }) } }
    $graphique = '{4d36e968-e325-11ce-bfc1-08002be10318}'; $son = '{4D36E96C-E325-11CE-BFC1-08002BE10318}'
    $script:FauxJournal = @(
        & $pilote 900 'PCI\1' 'u01.inf_amd64_x' '1.0' 'Advanced Micro Devices, Inc.' $graphique
        & $pilote 899 'SWD\VPN' 'vpn.inf_amd64_x' '5.0' 'Machin VPN Ltd.' '{4d36e972-e325-11ce-bfc1-08002be10318}'
        & $pilote 40 'SWD\VPN' 'vpn.inf_amd64_x' '5.0' 'Machin VPN Ltd.' '{4d36e972-e325-11ce-bfc1-08002be10318}'   # recréé à chaque démarrage
        & $pilote 30 'USB\9' 'usb.inf_amd64_x' '10.0' 'Microsoft' '{36fc9e60-c465-11cf-8056-444553540000}' 'usb.inf' $true
        & $pilote 4 'PCI\1' 'u02.inf_amd64_x' '2.0' 'Advanced Micro Devices, Inc.' $graphique
        & $pilote 3.9 'HDAUDIO\1' 'atihd.inf_amd64_x' '2.1' 'AMD' $son
        & $pilote 100 'PCI\7' 'wifi.inf_amd64_x' '3.0' 'Intel Corporation' '{4d36e972-e325-11ce-bfc1-08002be10318}'
        & $pilote 50 'PCI\7' 'wifi.inf_amd64_x' '2.9' 'Intel Corporation' '{4d36e972-e325-11ce-bfc1-08002be10318}'
        & $pilote 20 'PCI\7' 'wifi.inf_amd64_x' '3.0' 'Intel Corporation' '{4d36e972-e325-11ce-bfc1-08002be10318}'   # retour à l'ancien
        [pscustomobject]@{ ProviderName = 'Microsoft-Windows-WindowsUpdateClient'; Id = 19; Level = 4; TimeCreated = $quand.AddHours(-60); Properties = @([pscustomobject]@{ Value = '2026-12 Mise à jour cumulative (KB5099999)' }) }
        [pscustomobject]@{ ProviderName = 'Microsoft-Windows-WindowsUpdateClient'; Id = 19; Level = 4; TimeCreated = $quand.AddHours(-2); Properties = @([pscustomobject]@{ Value = 'Microsoft Defender Antivirus - KB2267602' }) }
    )
    $changes = @(Get-NouveauxPilotes)
    Test-Egal 'regroupés par installation, sans le bruit' (($changes | ForEach-Object { "$($_.Editeur) $($_.Classes -join '+') $($_.Noms.Count)" }) -join ', ') 'Intel réseau 1, Windows  1, Intel réseau 1, Intel réseau 1, AMD carte graphique+son 2'
    Test-Egal 'nom de l''éditeur raccourci' (('Advanced Micro Devices, Inc.', 'NVIDIA Corporation', 'Intel(R) Corporation', 'Machin VPN Ltd.', 'WireGuard LLC', 'Truc') | ForEach-Object { Format-Editeur $_ }) 'AMD NVIDIA Intel Machin VPN WireGuard Truc'

    Write-Host "`nÉcrans bleus : à l'écran"
    $script:FausseMarque = 777
    $bleus = @(Get-EcransBleus @((& $faux 0 '0x116' 'C:\Windows\Minidump\un.dmp'), (& $faux 1 '0x3B' 'C:\Windows\MEMORY.DMP'), (& $faux -1 '0x9F' 'C:\Windows\Minidump\parti.dmp')))
    $script:Evenements = ConvertTo-Json -Depth 6 -InputObject @{ Date = $maintenant.ToString('s'); Depuis = $quand.AddDays(-60).ToString('s'); Total = 1; Complet = $true; Groupes = @(); Bleus = $bleus; Changements = $changes
        Plantages = @((& $faux 1 '0x3B'), (& $faux 0 '0x116'), @{ Type = 'Arret'; Date = $quand.AddHours(1).ToString('s'); Code = ''; Nombre = 1 }, (& $faux -1 '0x9F')) } | ConvertFrom-Json
    $Rangees.RapportsPlantage.Lu = 'Active'
    $UI.OngletEvenements.IsChecked = $true
    $ligneBleue = { param($i) @($UI.ListeBleus.Children)[$i] | ForEach-Object { "$($_.FindName('Titre').Text) | $($_.FindName('Detail').Text)" } }
    Test-Egal 'une ligne par écran bleu' "$($UI.BlocBleus.Visibility) $($UI.ListeBleus.Children.Count)" 'Visible 3'
    Test-Egal 'le même pilote revient : c''est dit' $UI.ConclusionBleus.Text 'Pilote graphique NVIDIA revient dans 2 écrans bleus sur 3 : commence par lui.'
    Test-Egal 'pilote et changement, en une ligne' ((& $ligneBleue 1) -replace '^Écran bleu le \d\d/\d\d à 02:00') ' | Pilote probable : Pilote graphique NVIDIA (nvlddmkm.sys). Changé 4 h avant : pilotes AMD (carte graphique, son).'
    Test-Egal 'rapport effacé : la piste du code' ((& $ligneBleue 2) -like '*| Piste : un pilote resté bloqué pendant une mise en veille*Changé 26 h avant : pilotes Intel (réseau).') 'True'
    Save-Image '1d-ecrans-bleus'
    Invoke-Clic (@($UI.ListeBleus.Children)[2].FindName('Droite').Children[0])
    $lu = Get-Fiche
    Test-Egal 'rapport : pas trouvé, et pourquoi' ($lu -like '*Pas trouvé (Le rapport de Windows n''existe plus*') 'True'
    Test-Egal 'rapport : ce code a ses propres conseils' ($lu -like '*Mets à jour le réseau, le Wi-Fi et la carte graphique*Débranche les appareils USB*Mets à jour la carte graphique, le réseau*') 'True'
    Save-Image '1e-rapport-efface'
    Invoke-Clic $UI.FermerFiche
    Invoke-Clic (@($UI.ListeBleus.Children)[0].FindName('Droite').Children[0])
    $lu = Get-Fiche
    Test-Egal 'rapport : pilote, preuve, autres, changements' ($lu -like '*Pilote graphique NVIDIA (nvlddmkm.sys, version 3.4.0.0, X)*Pourquoi lui (L''erreur s''est produite dans son code.)*Aussi en marche à ce moment (MSI Afterburner*Pilotes AMD (carte graphique, son) (28 h avant*Enlève l''undervolt*Le PC tournait depuis 4 h*') 'True'
    Save-Image '1f-rapport'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'chercher : le code et le pilote' $script:PagesOuvertes[-1] 'https://www.google.com/search?q=0x3B%20SYSTEM_SERVICE_EXCEPTION%20nvlddmkm.sys%20Windows'
    $script:EtatPc = @{ Processeur = 'Processeur X'; Cartes = @(@{ Nom = 'Carte Y' }); Bios = [pscustomobject]@{ Marque = 'ASRock'; Modele = 'B650'; Bios = '3.50' } }
    $copie = Get-TexteRapportBleu $script:Evenements.Bleus[0].Date
    Test-Egal 'copie : complète, sans rien de personnel' "$($copie -like '*0x3B SYSTEM_SERVICE_EXCEPTION*nvlddmkm.sys*Changé 28 h avant*ASRock B650 BIOS 3.50*') $($copie -match '\\Users\\' -or $copie -match [regex]::Escape($env:COMPUTERNAME))" 'True False'
    Show-RapportBleu $script:Evenements.Bleus[0].Date
    $aller = $UI.LignesFiche.Children | Where-Object { $_.Tag -ne 'Groupe' -and $_.FindName('Nom').Text -eq 'Mets le pilote graphique à jour' }
    Invoke-Clic $aller.FindName('Droite').Children[0]
    Test-Egal 'une solution ouvre son onglet' "$($UI.OngletMaj.IsChecked) $($UI.Fiche.Visibility)" 'True Collapsed'
    $UI.OngletEvenements.IsChecked = $true
    Show-Plantages
    Test-Egal 'arrêt brutal : ce qui avait changé avant' ((Get-Fiche) -like '*arrêt brutal (Windows n''a noté aucune cause*Changé 5 h avant : pilotes AMD (carte graphique, son).)*') 'True'
    Invoke-Clic $UI.FermerFiche
    $script:Evenements.Bleus = @(); $Rangees.RapportsPlantage.Lu = 'Desactive'; Update-Evenements
    function Start-Changements($Demandes, [scriptblock]$Fin) { $script:Demande = "$($Demandes.Id) $($Demandes.Voulu)" }
    Test-Egal 'aucun rapport gardé par Windows : propose de les garder' "$($UI.BlocBleus.Visibility) $((& $ligneBleue 0) -like 'Windows ne garde aucun rapport*')" 'Visible True'
    Invoke-Clic (@($UI.ListeBleus.Children)[0].FindName('Droite').Children[0])
    Test-Egal 'les garder' $script:Demande 'RapportsPlantage Active'
    $Rangees.RapportsPlantage.Lu = 'Active'; Update-Evenements
    Test-Egal 'rien à dire : pas de bloc' $UI.BlocBleus.Visibility 'Collapsed'
    Test-Egal 'chaque conseil mène à un vrai onglet' @((Get-SavoirBleus).Genres.Values + @((Get-Connus).Codes.Values.Faire) | ForEach-Object { $_ } | Where-Object { $_.Onglet -and -not $UI[$_.Onglet] }).Count 0
    Test-Egal 'chaque genre a ses conseils' @(@((Get-SavoirBleus).Pilotes.Genre) + @((Get-Connus).Codes.Values.Genre) | Where-Object { $_ -and -not (Get-SavoirBleus).Genres[$_] }).Count 0
    Remove-Item function:Get-InfosPilote; $script:EtatPc = $null; $script:PagesOuvertes = @()
    $UI.OngletSouris.IsChecked = $true

    Write-Host "`nNettoyage : garder les rapports"
    $cases = 'HKCU:\Software\OptiMonorTestDiag'
    try {
        [void](New-Item "$cases\System error minidump files" -Force); [void](New-Item "$cases\System error memory dump files" -Force)
        foreach ($c in 'minidump', 'memory dump') { [void](New-ItemProperty "$cases\System error $c files" -Name StateFlags0050 -Value 2 -PropertyType DWord) }
        Test-Egal 'petits rapports gardés, gros fichier effacé' "$(Protect-Rapports $cases) / $((Get-ItemProperty "$cases\System error minidump files").StateFlags0050) $((Get-ItemProperty "$cases\System error memory dump files").StateFlags0050)" '[OK] Rapports d''écran bleu gardés, pour l''onglet Événements / 0 2'
        Test-Egal 'déjà gardés : rien à dire' "$(Protect-Rapports $cases)" ''
    }
    finally { Remove-Item $cases -Recurse -Force -ErrorAction SilentlyContinue }
    $script:FauxJournal = $journal; $script:Evenements = $null

    Write-Host "`nÉvénements : catalogue"
    $fiches = (Get-Connus).Evenements
    Test-Egal 'chaque message est complet' (@($fiches | Where-Object { -not $_.Source -or -not $_.Nom -or -not $_.Texte -or $_.Gravite -notin 'Grave', 'Surveiller', 'Normal' -or ($_.Nom -like '*{0}*') -ne ($null -ne $_.Sujet) }).Count) 0
    $cles = @(foreach ($c in $fiches) { foreach ($s in $c.Source) { if ($c.Id) { foreach ($i in $c.Id) { "$s $i" } } else { "$s *" } } })
    Test-Egal 'aucun doublon' (@($cles | Group-Object | Where-Object { $_.Count -gt 1 }).Count) 0
    Test-Egal 'un message précis passe avant le cas général' "$((Find-Connu 'disk' 7).Nom) / $((Find-Connu 'disk' 153).Nom)" 'Zone abîmée sur un disque / Un disque a eu du mal à répondre'
    Test-Egal 'codes des écrans bleus' (@((Get-Connus).Codes.GetEnumerator() | Where-Object { $_.Key -cne (ConvertTo-CodeErreur $_.Key) -or -not $_.Value.Nom -or -not $_.Value.Texte }).Count) 0

    Write-Host "`nÉvénements : onglet"
    function Start-Analyse { $script:Lancees++; ConvertTo-Json -InputObject $script:FausseAnalyse -Depth 5 | Set-Content -LiteralPath $FichierEvenements -Encoding UTF8; Complete-Analyse $true }
    $script:Lancees = 0; $script:FausseAnalyse = $a
    $lignes = { param($gravite) @($LignesEvenements[$gravite].Values | ForEach-Object { $_.Titre.Text }) -join ', ' }
    $UI.OngletEvenements.IsChecked = $true
    Test-Egal 'analyse lancée en ouvrant l''onglet' "$script:Lancees $($UI.ResultatEvenements.Visibility)" '1 Visible'
    Test-Egal 'stabilité' "$($UI.ValeurStable.Text) / $($UI.ValeurBleus.Text) / $($UI.ValeurArrets.Text) / $($UI.ValeurMateriels.Text)" '1 jour / 1 / 2 / 2'
    Test-Egal '7 jours : à regarder' (& $lignes Grave) 'Écran bleu, Arrêt brutal du PC'
    Test-Egal '7 jours : à surveiller' (& $lignes Surveiller) 'Logiciel X, Erreur PCI Express corrigée, jeu.exe a planté, svchost.exe (service.dll) a planté, outil.exe a planté (.NET)'
    Test-Egal '7 jours : le reste' (& $lignes Normal) 'Autorisations internes de Windows (DCOM), Le service Truc s''est arrêté tout seul, Logiciel Y'
    $bleu = $LignesEvenements.Grave['Microsoft-Windows-WER-SystemErrorReporting 1001'].Detail.Text
    Test-Egal 'code expliqué' ($bleu -like 'Une fois, * à *. Windows s''est arrêté pour protéger le PC. Le code du message dit pourquoi. Code 0x9F (DRIVER_POWER_STATE_FAILURE). Piste : un pilote resté bloqué*') 'True'
    Save-Image '1-evenements'
    $UI.PeriodeMois.IsChecked = $true
    Test-Egal '30 jours : le service revient souvent' "$(& $lignes Grave) | $((& $lignes Surveiller) -like '*Le service Truc s''est arrêté tout seul*')" 'Écran bleu, Arrêt brutal du PC, Erreur du processeur ou de la mémoire | True'
    $UI.PeriodeJour.IsChecked = $true
    Test-Egal '24 heures : rien de grave' "$($UI.BilanEvenements.Text) $($UI.TitreGrave.Visibility)" 'Rien de grave ces dernières 24 heures. Collapsed'
    Test-Egal 'sans gravité : cachés' "$($UI.LienNormaux.Content) $($UI.BlocNormaux.Visibility)" 'Afficher les 3 messages sans gravité Collapsed'
    Invoke-Clic $UI.LienNormaux
    Test-Egal 'sans gravité : montrés' "$($UI.LienNormaux.Content) $($UI.BlocNormaux.Visibility)" 'Cacher les 3 messages sans gravité Visible'

    $plante = $LignesEvenements.Surveiller['Application Error 1000 jeu.exe'].Droite.Children
    Invoke-Clic $plante[1]
    Test-Egal 'recherche : ni chemin ni nom d''utilisateur' $script:PagesOuvertes[-1] 'https://www.google.com/search?q=jeu.exe%20crash%200xc0000005'
    Invoke-Clic $plante[0]
    Test-Egal 'détails' ((Get-Fiche) -like 'Quoi essayer (Mets-le à jour*) | Une fois en 30 jours (* à *.) | Message de Windows (Application Error, numéro 1000) (Nom : jeu.exe*') 'True'
    Save-Image '1b-evenement-details'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'recherche depuis les détails' "$($script:PagesOuvertes.Count) $($UI.Fiche.Visibility)" '2 Collapsed'
    Invoke-Clic $UI.TuileBleus
    $moments = (Get-Fiche) -split ' \| '
    Test-Egal 'tous les plantages' (@($moments.Count, ($moments[0] -like '* : écran bleu (Code 0x9F*'), ($moments[1] -like 'Le * : PC éteint en maintenant le bouton (*')) -join ' ') '4 True True'
    Save-Image '1c-plantages'
    Invoke-Clic $UI.FermerFiche

    $UI.OngletSouris.IsChecked = $true; $UI.OngletEvenements.IsChecked = $true
    Test-Egal 'analyse récente : pas relancée' $script:Lancees 1
    $script:FausseAnalyse = @{ Date = $maintenant.ToString('s'); Depuis = $maintenant.AddDays(-60).ToString('s'); Total = 0; Complet = $false; Plantages = @(); Groupes = @() }
    Invoke-Clic $UI.BoutonAnalyser
    Test-Egal 'PC sans souci' "$($UI.ValeurStable.Text) $($UI.DetailStable.Text -like 'Aucun plantage depuis le *') $($UI.ValeurBleus.Text) $($UI.ValeurMateriels.Text) / $($UI.BilanEvenements.Text) / $($UI.LienNormaux.Visibility)" '60 jours True Aucun Aucune / Rien d''anormal ces dernières 24 heures. / Collapsed'
    Test-Egal 'journal trop rempli : c''est dit' ($UI.TexteEvenements.Text -like '*seuls les messages les plus récents ont été lus.') 'True'
    Test-Egal 'stable' (Get-Stabilite).Stable 'True'
    Complete-Analyse $false
    Test-Egal 'lecture ratée : message' $UI.TexteEvenements.Text 'Le journal de Windows n''a pas répondu. Réessaie avec « Relancer l''analyse ».'

    Write-Host "`nÉvénements : vraie lecture, à part"
    Remove-Item function:Start-Analyse; . (Join-Path $PSScriptRoot 'Evenements.ps1'); $FichierEvenements = Join-Path $Temp 'vrai.json'
    Start-Analyse
    Test-Egal 'fenêtre libre pendant la lecture' "$($UI.BoutonAnalyser.Content) $script:Occupe" 'Lecture en cours... False'
    Wait-Fenetre { -not $script:Analyse } 60
    Test-Egal 'journal lu' "$($UI.BoutonAnalyser.Content) $($script:Evenements.Total -ge 0) $([bool]$script:Evenements.Depuis)" 'Relancer l''analyse True True'

    Write-Host "`nConseils : reconnaître le matériel"
    Test-Egal 'vitesse annoncée par la référence' ((@('CMH32GX5M2B6000Z30', 'F5-6000J3038F16G', 'F4-3600C16-16GTZNC', 'KF560C30-16', 'KF436C17BB/8', 'CT16G4DFRA32A', 'CT16G4DFD8266', '') | ForEach-Object { "$(Get-VitesseAnnoncee $_)" }) -join '/') '6000/6000/3600/6000/3600///'
    Test-Egal 'mémoire notée à moitié par certains BIOS' ((@(1600, 26), @(3200, 26), @(3000, 34), @(4800, 34), @(3600, 34), @(1600, 24), @(0, 0) | ForEach-Object { ConvertTo-VitesseMemoire $_[0] $_[1] }) -join '/') '3200/3200/6000/4800/3600/1600/0'
    $integrees = 'AMD Radeon(TM) Graphics', 'AMD Radeon 780M Graphics', 'AMD Radeon(TM) RX Vega 11 Graphics', 'Intel(R) UHD Graphics 770', 'Intel(R) Iris(R) Xe Graphics', 'Intel(R) Arc(TM) Graphics'
    $vraies = 'AMD Radeon RX 7900 XTX', 'AMD Radeon RX 6700M', 'NVIDIA GeForce RTX 4070', 'Intel(R) Arc(TM) A770 Graphics'
    Test-Egal 'puce intégrée ou vraie carte' "$(@($integrees | Where-Object { Test-CarteIntegree @{ Nom = $_ } }).Count) $(@($vraies | Where-Object { Test-CarteIntegree @{ Nom = $_ } }).Count)" '6 0'
    $guides = (Get-TextesConseils).Guides
    Test-Egal 'guides complets' (@($guides.Values | Where-Object { -not $_.Nom -or -not $_.Intro -or @($_.Etapes).Count -lt $(if ($_.Risques) { 3 } else { 4 }) -or @($_.Risques | Where-Object { $_ -and (-not $_.Nom -or -not $_.Detail) }).Count -or @($_.Etapes | Where-Object { -not $_.Nom }).Count -or @($_.Etapes.Nom | Select-Object -Unique).Count -ne @($_.Etapes).Count }).Count) 0

    Write-Host "`nConseils : onglet"
    function Start-Analyse { $script:Lancees++; ConvertTo-Json -InputObject $script:FausseAnalyse -Depth 5 | Set-Content -LiteralPath $FichierEvenements -Encoding UTF8; Complete-Analyse $true }
    function New-Plantage([string]$Type, [double]$Jours, [string]$Code) { @{ Type = $Type; Date = [datetime]::Now.AddDays(-$Jours).ToString('s'); Code = $Code; Nombre = 1 } }
    function New-FausseAnalyse($Plantages) { @{ Date = [datetime]::Now.ToString('s'); Depuis = [datetime]::Now.AddDays(-90).ToString('s'); Total = 0; Complet = $true; Plantages = @($Plantages); Groupes = @() } }
    function Read-Alimentation { @{ Plans = @([pscustomobject]@{ Id = $script:FauxPlan; Actif = $true; Nom = 'Mon plan' }); Mode = ''; Ecran = '300'; Veille = '900'; Portable = $script:FauxPortable; VeillePossible = $true } }
    function Read-EtatPc { $script:FauxPc }
    function Show-FauxPc($Pc, [string]$Souris, [string]$Rapide, [string]$Plan, [bool]$Portable, $Plantages) {
        $script:FauxPc = $Pc; $script:FauxPlan = $Plan; $script:FauxPortable = $Portable; $script:FausseAnalyse = New-FausseAnalyse $Plantages
        $script:EtatPc = $null; $script:Alimentation = $null; $script:Evenements = $null; Remove-Item -LiteralPath $FichierEvenements -ErrorAction SilentlyContinue
        $Rangees['AccelerationSouris'].Lu = $Souris; $Rangees['DemarrageRapide'].Lu = $Rapide
        $UI.OngletSouris.IsChecked = $true; $UI.OngletConseils.IsChecked = $true
    }
    $groupe = { param($nom) @($UI["Conseils$nom"].Children | ForEach-Object { $_.FindName('Titre').Text }) -join ', ' }
    $bouton = { param($nom, $id) $LignesConseils[$nom][$id].Droite.Children[0] }
    $etape = { param($debut) ($UI.LignesFiche.Children | Where-Object { $_.Tag -ne 'Groupe' -and $_.FindName('Nom').Text -like $debut }).FindName('Droite').Children[0] }
    $ryzen = @{
        Processeur = 'AMD Ryzen 7 7800X3D 8-Core Processor'; Intel = $false; HagsPossible = $true; Hags = $true; Noyau = $false; Uefi = $true; SecureBoot = $true
        Barrettes = @(@{ Reference = 'CMH32GX5M2B6000Z30'; Base = 4800; Actuelle = 6000 }, @{ Reference = 'CMH32GX5M2B6000Z30'; Base = 4800; Actuelle = 6000 })
        Cartes = @(@{ Nom = 'AMD Radeon(TM) Graphics'; Marque = 'AMD'; Memoire = 512; Visible = 256 }, @{ Nom = 'AMD Radeon RX 7900 XTX'; Marque = 'AMD'; Memoire = 24560; Visible = 32768 })
        Bios = [pscustomobject]@{ Marque = 'ASRock'; Modele = 'B650M-HDV/M.2'; Bios = '3.50'; Date = [datetime]'2025-09-01'; Intel = $false }
    }
    $script:Lancees = 0
    Show-FauxPc $ryzen Desactive Desactive $PlanNormal $false @((New-Plantage EcranBleu 1.2 '0x9F'), (New-Plantage Arret 30))
    Test-Egal 'journal relu en ouvrant l''onglet, une seule fois' $script:Lancees 1
    Test-Egal 'PC qui plante : c''est dit' "$($UI.TitreStabilite.Text) | $($UI.TexteStabilite.Text -match '^2 arrêts brutaux ou écrans bleus depuis le .+, le dernier plantage (hier|le \d\d/\d\d) à .+\. Cherche d''abord la cause')" 'Ton PC n''est pas encore stable | True'
    Test-Egal 'PC qui plante : la cause d''abord' (& $groupe Faire) 'Trouver ce qui fait planter le PC, BIOS à jour'
    Test-Egal 'déjà fait' (& $groupe Fait) 'Mémoire à pleine vitesse (EXPO ou XMP), Resizable BAR, Démarrage sécurisé (Secure Boot), Planification graphique (HAGS), Accélération de la souris, Démarrage rapide de Windows, Plan d''alimentation, Isolation du noyau (intégrité de la mémoire)'
    Test-Egal 'à tester' (& $groupe Tester) 'Puce graphique intégrée, Undervolt du processeur, Undervolt de la carte graphique, Timings de la mémoire'
    Test-Egal 'undervolt : une fois stable' ($LignesConseils.Tester.UndervoltCpu.Detail.Text -like '*une fois le PC stable.') 'True'
    Test-Egal 'déconseillé, avec la raison' (@($LignesConseils.Eviter.Values | ForEach-Object { "$($_.Titre.Text) $($_.Detail.Text.Length -gt 40)" }) -join ', ') 'Boost +200 MHz et Scalar x10 True, Désactiver l''IOMMU True, Couper Defender, SmartScreen ou l''UAC True'
    Test-Egal 'disque pas chiffré : pas un mot sur BitLocker' ($LignesConseils.Faire.Bios.Detail.Text -like '*BitLocker*') 'False'
    Test-Egal 'processeur bridé d''usine' ($LignesConseils.Eviter.BoostX3D.Detail.Text -like 'Ton processeur est bridé d''usine*') 'True'
    Save-Image '2-conseils'
    Invoke-Clic (& $bouton Faire Bios)
    Test-Egal 'BIOS : ouvre l''onglet Mises à jour' $UI.OngletMaj.IsChecked 'True'
    $UI.OngletConseils.IsChecked = $true

    Write-Host "`nConseils : guide et suivi"
    Invoke-Clic (& $bouton Tester UndervoltCpu)
    $lu = (Get-Fiche) -split ' \| '
    Test-Egal 'guide : carte mère, 8 étapes, retour en arrière' "$($lu.Count) $($lu[0]) / $($lu[-1] -like 'Revenir en arrière *')" '10 Où ça se trouve sur ta carte mère (ASRock B650M-HDV/M.2. Chaque BIOS range ses menus à sa façon.) / True'
    Test-Egal 'attendre 2 semaines : coché par l''application' "$((& $etape '1. *').IsEnabled) $((& $etape '1. *').IsChecked) $($lu[1] -like '*Pour l''instant : 1 jour.*')" 'False False True'
    Save-Image '2b-guide'
    Invoke-Clic (& $etape 'Où *')
    Test-Egal 'menu de la carte mère' $script:PagesOuvertes[-1] 'https://www.google.com/search?q=ASRock%20B650M-HDV%2FM.2%20BIOS%20Curve%20Optimizer'
    (& $etape '2. *').IsChecked = $true; (& $etape '3. *').IsChecked = $true; (& $etape '3. *').IsChecked = $false
    Test-Egal 'étapes gardées' ((Read-SuiviConseils).UndervoltCpu.Faits -join ', ') 'BIOS à jour'
    @($UI.OngletsFiche.Children)[1].IsChecked = $true
    Test-Egal 'suivi : pas commencé' "$(Get-Fiche) / $($UI.ValiderFiche.Content)" 'Ce que tu as réglé (Par exemple : -10 sur tous les cœurs.) / Démarrer le suivi'
    $script:NoteConseil.Text = ' -10 '
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'essai commencé' "$($LignesConseils.Tester.UndervoltCpu.Detail.Text -like 'Essai commencé aujourd''hui à * avec « -10 ». Aucun plantage pour l''instant : encore 14 jours pour être sûr.') $((& $bouton Tester UndervoltCpu).Content)" 'True Suivi'
    $script:Evenements.Plantages = @([pscustomobject](New-Plantage EcranBleu -0.01 '0x124')) + @($script:Evenements.Plantages)
    Update-Conseils
    Test-Egal 'plantage depuis : revenir en arrière' ($LignesConseils.Tester.UndervoltCpu.Detail.Text -like 'Un plantage depuis l''essai commencé * avec « -10 » : écran bleu. Reviens un cran en arrière.') 'True'
    Show-Guide UndervoltCpu Suivi
    Save-Image '2c-suivi'
    Test-Egal 'suivi : essai raté' ((Get-Fiche) -like 'Essai raté (Un plantage*) | Tu as changé quelque chose ? (*') 'True'
    $script:NoteConseil.Text = '-5'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'nouvel essai : l''ancien est gardé' ((Read-SuiviConseils).UndervoltCpu | ForEach-Object { "$($_.Note) / $($_.Anciens.Count) $($_.Anciens[0].Note) $($_.Anciens[0].Plantages) $($_.Anciens[0].Noms)" }) '-5 / 1 -10 1 écran bleu'
    $script:SuiviConseils.UndervoltCpu.Debut = [datetime]::Now.AddDays(-15).ToString('s'); $script:Evenements.Plantages = @()
    Update-Conseils
    Test-Egal '15 jours sans plantage : réglage gardé' "$($LignesConseils.Fait.UndervoltCpu.Detail.Text) $($LignesConseils.Tester.Contains('UndervoltCpu'))" 'Aucun plantage en 15 jours avec « -5 ». False'
    Test-Egal 'PC stable : c''est dit, plus de recherche de panne' "$($UI.TitreStabilite.Text) $($LignesConseils.Faire.Contains('Stabilite'))" 'Ton PC est stable False'
    Show-Guide UndervoltCpu Suivi
    Invoke-Clic (& $etape 'Réglage stable')
    Test-Egal 'arrêter l''essai' "$((Get-SuiviConseil UndervoltCpu).Debut)|$((Get-SuiviConseil UndervoltCpu).Anciens.Count)|$((Get-Fiche) -like 'Ce que tu as réglé*[[]Essais d''avant]*« -5 »*« -10 »*')" '|2|True'
    Invoke-Clic $UI.FermerFiche

    Write-Host "`nConseils : ce qui est risqué, expliqué puis guidé"
    $script:PagesWindows = @()
    function Open-PageWindows([string]$Adresse) { $script:PagesWindows += $Adresse }
    Invoke-Clic (& $bouton Eviter Iommu)
    $lu = (Get-Fiche) -split ' \| '
    Test-Egal 'IOMMU : les risques avant les étapes' "$($UI.TitreFiche.Text) / $(@($lu | Where-Object { $_ -like '*Les risques*' }).Count) $([array]::IndexOf(@($UI.LignesFiche.Children | ForEach-Object { if ($_.Tag -eq 'Groupe') { $_.Text } else { $_.FindName('Nom').Text } }), 'Comment faire') -gt 1) / $($UI.AutreFiche.Content)" 'Désactiver l''IOMMU / 1 True / Redémarrer dans le BIOS'
    Invoke-Clic (& $etape 'VALORANT*')
    Test-Egal 'la page de Riot' $script:PagesOuvertes[-1] 'https://support.riotgames.com/en-us/riot/support-tools/enabling-iommu'
    Save-Image '2f-iommu'
    Invoke-Clic (& $bouton Eviter BoostX3D)
    Test-Egal 'Boost : guide et suivi' "$($UI.TitreFiche.Text) / $(@($UI.OngletsFiche.Children).Count)" 'Boost +200 MHz du processeur / 2'
    Save-Image '2g-boost'
    Show-Guide Defender
    Test-Egal 'Defender : pas de cases, ni de BIOS' "$(@($UI.LignesFiche.Children | Where-Object { $_.Tag -ne 'Groupe' } | ForEach-Object { $_.FindName('Droite').Children } | Where-Object { $_ -is [Windows.Controls.Primitives.ToggleButton] }).Count) $($UI.AutreFiche.Visibility)" '0 Collapsed'
    Save-Image '2h-defender'
    Invoke-Clic (& $etape '1. Mieux*')
    Test-Egal 'exclure le dossier de jeux' $script:PagesWindows[-1] 'windowsdefender://exclusions'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'ouvre Sécurité Windows' $script:PagesWindows[-1] 'windowsdefender://threatsettings'
    if ($UI.Fiche.Visibility -eq 'Visible') { Invoke-Clic $UI.FermerFiche }

    Write-Host "`nRéglages : sécurité"
    function Read-Antivirus { $script:FauxAntivirus }
    function Test-AntiFalsification { $script:FausseProtection }
    function Read-Iommu { $script:FauxIommu }
    function Show-FausseSecurite($Antivirus, $Protection, $Iommu) { $script:FauxAntivirus = $Antivirus; $script:FausseProtection = $Protection; $script:FauxIommu = $Iommu; Update-Securite }
    $ligneSec = { param($id) if ($Rangees[$id]) { $Rangees[$id] } else { $LignesSecurite[$id] } }
    $lire = { param($id) $c = & $ligneSec $id; "$($c.Nom.Text) : $($c.Etat.Text)" }
    Show-FausseSecurite @(@{ Nom = 'Windows Defender'; Actif = $true }) $true $true
    Test-Egal 'tout est allumé' "$(& $lire Defender), $(& $lire Iommu), $($Rangees.Defender.Description.Text -like '*falsifications*')" 'Antivirus Microsoft Defender : Activé, IOMMU : Activé, True'
    Test-Egal 'protection active : dit comment pouvoir la couper ici' ($Rangees.Defender.Description.Text -like '*coupe-la d''abord dans Sécurité Windows*') 'True'
    Test-Egal 'processeur bridé : le Boost ne sert à rien' "$($LignesSecurite.Boost.Bloc.Visibility) $($LignesSecurite.Boost.Description.Text -like 'Ton processeur est bridé*')" 'Visible True'
    Show-FausseSecurite @(@{ Nom = 'Windows Defender'; Actif = $true }) $false $false
    Test-Egal 'falsification coupée : l''interrupteur peut couper Defender' "$($Rangees.Defender.Description.Text -like '*l''interrupteur à droite peut donc le couper*') $(& $lire Iommu)" 'True IOMMU : Désactivé'
    Show-FausseSecurite @(@{ Nom = 'Windows Defender'; Actif = $false }, @{ Nom = 'Bitdefender Antivirus'; Actif = $true }) $true $true
    Test-Egal 'Bitdefender n''est pas Defender : boutons cachés' "$(& $lire Defender) $($script:BoutonsDefender.Visibility)" 'Antivirus Bitdefender Antivirus : Activé Collapsed'
    Show-FausseSecurite @(@{ Nom = 'Windows Defender'; Actif = $false }) $true $true
    Test-Egal 'Defender coupé' (& $lire Defender) 'Antivirus Microsoft Defender : Désactivé'
    Test-Egal 'antivirus : actif, coupé, en pause, expiré' ((0x61100, 0x60100, 0x62100, 0x43000 | ForEach-Object { Test-AntivirusActif $_ }) -join ' ') 'True False False False'
    $script:FauxAntivirus = @(@{ Nom = 'McAfee'; Actif = $false }, @{ Nom = 'Windows Defender'; Actif = $false }); Update-Securite
    Test-Egal 'antivirus expiré : dit' "$($Rangees.Defender.Etat.Text) / $($Rangees.Defender.Description.Text)" 'Désactivé / McAfee est installé mais ne te protège pas en ce moment : il est coupé, ou son abonnement est fini. Relance-le, ou désinstalle-le pour que Defender reprenne sa place.'
    function Read-Antivirus { throw 'service arrêté' }; function Read-Iommu { throw 'absent' }
    Update-Securite
    Test-Egal 'Windows ne répond pas : inconnu, pas « désactivé »' "$(& $lire Defender), $(& $lire Iommu)" 'Antivirus Microsoft Defender : État inconnu, IOMMU : État inconnu'

    Write-Host "`nRéglages : interrupteur Defender (sans toucher au vrai antivirus)"
    function Read-DefenderReel { $script:FauxDefender }
    $etatDef = { Reset-DefenderCache; Get-EtatDefender }
    $script:FauxDefender = @{ Present = $true; RealTime = $true; Tamper = $false; Microsoft = $true }
    Test-Egal 'protection active, falsification coupée : réglable' (& $etatDef) 'Active'
    $script:FauxDefender = @{ Present = $true; RealTime = $false; Tamper = $false; Microsoft = $true }
    Test-Egal 'déjà coupée : on peut la rallumer' (& $etatDef) 'Desactive'
    $script:FauxDefender = @{ Present = $true; RealTime = $true; Tamper = $true; Microsoft = $true }
    Test-Egal 'protection contre les falsifications active : interrupteur gris' (& $etatDef) 'Verrouille'
    $script:FauxDefender = @{ Present = $true; RealTime = $false; Tamper = $false; Microsoft = $false }
    Test-Egal 'un autre antivirus est en charge : interrupteur gris' (& $etatDef) 'Verrouille'
    $script:FauxDefender = @{ Present = $false }
    Test-Egal 'pas de Defender : absent' (& $etatDef) 'Absent'
    $script:AppelsDefender = @(); function Set-DefenderTempsReel([bool]$Actif) { $script:AppelsDefender += $Actif; $script:FauxDefender.RealTime = $Actif }
    $reglageDef = @(Get-Reglages | Where-Object { $_.Defender })[0]
    $script:FauxDefender = @{ Present = $true; RealTime = $true; Tamper = $false; Microsoft = $true }; Reset-DefenderCache
    $photoDef = Get-Photo $reglageDef
    Reset-DefenderCache; Set-Reglage $reglageDef 'Desactive' $photoDef
    Test-Egal 'couper appelle Set-MpPreference une fois, protection coupée' "$($script:AppelsDefender -join ',') $((Read-DefenderReel).RealTime)" 'False False'
    Reset-DefenderCache; Restore-Reglage $photoDef
    Test-Egal 'le retour en arrière rallume la protection' "$($script:AppelsDefender -join ',') $((Read-DefenderReel).RealTime)" 'False,True True'
    $script:FauxDefender = @{ Present = $true; RealTime = $true; Tamper = $true; Microsoft = $true }; $script:AppelsDefender = @()
    $refusDef = try { Reset-DefenderCache; Set-Reglage $reglageDef 'Desactive' $photoDef; '' } catch { $_.Exception.Message }
    Test-Egal 'falsification active : refus clair, rien touché' "$($refusDef -like '*falsifications*') $($script:AppelsDefender.Count)" 'True 0'
    function Read-DefenderReel { throw 'namespace absent' }
    Test-Egal 'Defender illisible : absent, sans planter' (& $etatDef) 'Absent'
    Remove-Item function:Read-DefenderReel, function:Set-DefenderTempsReel; Reset-DefenderCache
    Test-Egal 'couper demande confirmation, et le dit' "$(@('SmartScreen', 'Uac', 'MisesAJour' | Where-Object { $Rangees[$_].Reglage.AlerteDesactiver -like 'Risque : *' }).Count) $(@('SmartScreen', 'Uac' | Where-Object { $Rangees[$_].Reglage.HorsProfil }).Count)" '3 2'
    $script:DemandeReglage = $null
    function Open-Trouve($Trouve) { $script:DemandeReglage = "$($Trouve.Titre) $($Trouve.Onglet)" }
    Invoke-Clic (& $bouton Eviter Securite)
    Test-Egal 'Conseils renvoie aux interrupteurs' $script:DemandeReglage 'SmartScreen OngletReglages'
    Remove-Item function:Open-Trouve; . (Join-Path $PSScriptRoot 'Recherche.ps1')
    $UI.OngletConseils.IsChecked = $true

    Write-Host "`nConseils : redémarrer dans le BIOS"
    function Start-Bios { $script:DemandesBios++ }
    $script:DemandesBios = 0
    Show-Guide Integree
    Invoke-Clic $UI.AutreFiche
    Test-Egal 'demande confirmation' "$($UI.TitreFiche.Text) $script:DemandesBios" 'Redémarrer dans le BIOS ? 0'
    Invoke-Clic $UI.FermerFiche
    Test-Egal 'annuler ne fait rien' "$script:DemandesBios $($UI.Fiche.Visibility)" '0 Collapsed'
    Show-Bios; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'confirmé' $script:DemandesBios 1

    Write-Host "`nConseils : un essai reste visible"
    $sansPuce = $ryzen.Clone(); $sansPuce.Cartes = @($ryzen.Cartes[1])
    Show-FauxPc $sansPuce Desactive Desactive $PlanNormal $false @()
    Test-Egal 'pas de puce intégrée : pas de conseil' ([bool]$LignesConseils.Tester.Integree) 'False'
    Set-EtapeConseil Integree 'Ouvre le BIOS' $true; Update-Conseils
    Test-Egal 'coupée en suivant le guide : il reste ouvert pour le suivi' $LignesConseils.Tester.Integree.Detail.Text 'Elle est coupée : démarre le suivi dans le guide, pour voir si le PC reste stable.'
    Start-SuiviConseil Integree 'coupée'; Start-SuiviConseil Boost '+100 MHz'; Update-Conseils
    Test-Egal 'le suivi s''affiche, et le Boost aussi sur un X3D' "$($LignesConseils.Tester.Integree.Detail.Text -like 'Essai commencé*coupée*') $($LignesConseils.Eviter.BoostX3D.Detail.Text -like 'Essai commencé*+100 MHz*')" 'True True'
    Stop-SuiviConseil Integree; Stop-SuiviConseil Boost; Update-Conseils
    Test-Egal 'essai fini : déjà fait' "$($LignesConseils.Fait.Integree.Detail.Text) $($LignesConseils.Eviter.BoostX3D.Detail.Text -like 'Ton processeur est bridé*')" 'Elle est coupée. True'
    foreach ($id in 'Integree', 'Boost') { $script:SuiviConseils.Remove($id) }; Save-SuiviConseils

    Write-Host "`nConseils : disque chiffré, journal court ou illisible"
    $chiffre = $ryzen.Clone(); $chiffre.Chiffre = $true
    Show-FauxPc $chiffre Desactive Desactive $PlanNormal $false @()
    Test-Egal 'la clé avant de toucher au BIOS' ($LignesConseils.Faire.Bios.Detail.Text -like '* Ton disque est chiffré : note d''abord ta clé BitLocker.') 'True'
    Show-Guide UndervoltCpu
    Test-Egal 'dans le guide' (((Get-Fiche) -split ' \| ')[1] -like 'D''abord : note ta clé BitLocker (*') 'True'
    Save-Image '2e-guide-chiffre'
    Invoke-Clic (& $etape 'D''abord *')
    Test-Egal 'où la trouver' $script:PagesOuvertes[-1] 'https://account.microsoft.com/devices/recoverykey'
    Show-Bios
    Test-Egal 'avant de redémarrer dans le BIOS' ($UI.TexteFiche.Text -like '*note ta clé BitLocker avant*') 'True'
    Invoke-Clic $UI.FermerFiche
    $script:Evenements.Depuis = [datetime]::Now.AddDays(-5).ToString('s'); Update-Conseils
    Test-Egal 'Windows tout neuf : ni stable, ni en panne' "$($UI.TitreStabilite.Text) | $($UI.TexteStabilite.Text -like '*trop court pour être sûr. Attends 2 semaines*') | $($LignesConseils.Faire.Contains('Stabilite'))" 'Aucun plantage pour l''instant | True | False'
    function Start-Analyse { Complete-Analyse $false }
    Show-FauxPc $ryzen Desactive Desactive $PlanNormal $false @()
    Test-Egal 'journal illisible : c''est dit' "$($UI.TitreStabilite.Text) | $($UI.TexteStabilite.Text)" 'Stabilité du PC | Le journal de Windows n''a pas répondu. Réessaie dans l''onglet Événements.'
    function Start-Analyse { $script:Lancees++; ConvertTo-Json -InputObject $script:FausseAnalyse -Depth 5 | Set-Content -LiteralPath $FichierEvenements -Encoding UTF8; Complete-Analyse $true }

    Write-Host "`nConseils : autres PC"
    $intel = @{
        Processeur = 'Intel(R) Core(TM) i7-14700K'; Intel = $true; HagsPossible = $true; Hags = $false; Noyau = $true; Uefi = $true; SecureBoot = $false
        Barrettes = @(@{ Reference = 'F5-6000J3038F16G'; Base = 4800; Actuelle = 4800 })
        Cartes = @(@{ Nom = 'NVIDIA GeForce RTX 4070'; Marque = 'NVIDIA'; Memoire = 12282; Visible = 256 })
        Bios = [pscustomobject]@{ Marque = 'ASUS'; Modele = 'Z790-P'; Bios = '1801'; Date = [datetime]::Today.AddDays(-20); Intel = $true }
    }
    Show-FauxPc $intel Active Active $PlanPuissant $false @()
    Test-Egal 'Intel et NVIDIA : à faire' (& $groupe Faire) 'Mémoire bridée (EXPO ou XMP), Resizable BAR, Démarrage sécurisé (Secure Boot), Planification graphique (HAGS), Accélération de la souris, Plan d''alimentation, Réglages d''usine Intel'
    Test-Egal 'Intel et NVIDIA : à tester' (& $groupe Tester) 'Démarrage rapide de Windows, Isolation du noyau (intégrité de la mémoire), Undervolt de la carte graphique, Timings de la mémoire'
    Test-Egal 'BIOS récent' (& $groupe Fait) 'BIOS à jour'
    Test-Egal 'conseils AMD absents' (& $groupe Eviter) 'Désactiver l''IOMMU, Couper Defender, SmartScreen ou l''UAC'
    Test-Egal 'mémoire bridée' $LignesConseils.Faire.Memoire.Detail.Text 'Elle tourne à 4800 MHz, alors qu''elle est faite pour 6000. C''est souvent le réglage qui rapporte le plus.'
    Test-Egal 'plan gourmand' $LignesConseils.Faire.Plan.Detail.Text '« Mon plan » chauffe plus, sans gain visible en jeu. « Utilisation normale » est conseillé.'
    Save-Image '2d-conseils-intel'
    Show-FauxPc $intel Active Active $PlanEconome $false @()
    Test-Egal 'plan économe : il bride le PC' $LignesConseils.Faire.Plan.Detail.Text '« Mon plan » bride le processeur, donc moins de FPS en jeu. « Utilisation normale » est conseillé.'
    $mini = $intel.Clone(); $mini.Processeur = 'Intel(R) Core(TM) i9-14900HX'
    Show-FauxPc $mini Active Active 'autre' $false @()
    Test-Egal 'puce de portable, plan inconnu : rien d''alarmant' "$($LignesConseils.Faire.Contains('Intel')) $($LignesConseils.Tester.Plan.Detail.Text)" 'False « Mon plan » a été ajouté par un logiciel ou par le fabricant. « Utilisation normale » suffit en général, même pour jouer.'
    Show-FauxPc $intel Active Active $PlanPuissant $false @()
    function Start-Changements($Demandes, [scriptblock]$Fin) { $script:Demande = "$($Demandes.Id) $($Demandes.Voulu) $([bool]$Fin)" }
    Invoke-Clic (& $bouton Faire Souris)
    Test-Egal 'couper l''accélération' $script:Demande 'AccelerationSouris Desactive True'
    $portable = $intel.Clone(); $portable.Barrettes = @(@{ Reference = 'F4-3200C22S-16GRS'; Base = 2666; Actuelle = 2666 }); $portable.Cartes = @(@{ Nom = 'Intel(R) UHD Graphics'; Marque = 'Intel'; Memoire = 128; Visible = 256 })
    Show-FauxPc $portable Desactive Absent $PlanNormal $true @()
    Test-Egal 'PC portable : ni undervolt, ni BIOS à bricoler' "$(& $groupe Tester) / $(& $groupe Faire)" 'Démarrage rapide de Windows, Isolation du noyau (intégrité de la mémoire) / Démarrage sécurisé (Secure Boot), Planification graphique (HAGS)'

    Write-Host "`nConseils : ce PC, en vrai"
    Remove-Item function:Read-EtatPc; . (Join-Path $PSScriptRoot 'Conseils.ps1')
    $chrono = [Diagnostics.Stopwatch]::StartNew(); $vrai = Read-EtatPc
    Test-Egal 'processeur, mémoire et carte graphique lus' "$([bool]$vrai.Processeur) $($vrai.Barrettes.Count -gt 0) $($vrai.Cartes.Count -gt 0) $($chrono.ElapsedMilliseconds -lt 4000)" 'True True True True'
    Write-Host "       ($($vrai.Processeur), $($vrai.Barrettes.Actuelle -join '/') MHz, $($vrai.Cartes.Nom -join ' + '), $($chrono.ElapsedMilliseconds) ms)"

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
