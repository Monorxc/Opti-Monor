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
    $Donnees = $Temp
    foreach ($nom in 'Ecrans', 'Profils', 'Nettoyage', 'Resultat', 'Maj', 'Options', 'Barre', 'Bilan', 'Dernier', 'Suivi', 'Evenements', 'Conseils') { Set-Variable "Fichier$nom" (Join-Path $Temp "$nom.json") }
    # Rien de ce qui est réel ne doit bouger ni s'ouvrir.
    function Set-Alimentation { throw 'interdit pendant les tests' }
    function Start-Sommeil { throw 'interdit pendant les tests' }
    function Set-FrequenceSouris { throw 'interdit pendant les tests' }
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
        New-Message $materiel 19 3 500
        New-Message $materiel 18 2 500.1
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
    $integrees = 'AMD Radeon(TM) Graphics', 'AMD Radeon 780M Graphics', 'AMD Radeon(TM) RX Vega 11 Graphics', 'Intel(R) UHD Graphics 770', 'Intel(R) Iris(R) Xe Graphics', 'Intel(R) Arc(TM) Graphics'
    $vraies = 'AMD Radeon RX 7900 XTX', 'AMD Radeon RX 6700M', 'NVIDIA GeForce RTX 4070', 'Intel(R) Arc(TM) A770 Graphics'
    Test-Egal 'puce intégrée ou vraie carte' "$(@($integrees | Where-Object { Test-CarteIntegree @{ Nom = $_ } }).Count) $(@($vraies | Where-Object { Test-CarteIntegree @{ Nom = $_ } }).Count)" '6 0'
    $guides = (Get-TextesConseils).Guides
    Test-Egal 'guides complets' (@($guides.Values | Where-Object { -not $_.Nom -or -not $_.Intro -or @($_.Etapes).Count -lt 4 -or @($_.Etapes | Where-Object { -not $_.Nom }).Count -or @($_.Etapes.Nom | Select-Object -Unique).Count -ne @($_.Etapes).Count }).Count) 0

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
    Test-Egal 'BIOS : ouvre l''onglet Matériel' $UI.OngletMateriel.IsChecked 'True'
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
