# Vérifie « Retirer Opti Monor » : ce qui reste est bien trouvé, tout part en une seule autorisation, et ce qui n'a pas pu être remis est dit.
# Rien n'est changé sur ce PC : Windows, les logos, la barre et le dossier sont remplacés par des faux.
#   powershell -STA -File Tests-Retirer.ps1
#   powershell -STA -File Tests-Retirer.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorRetirer-$PID"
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
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre -Secondes 0.05 }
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
    foreach ($place in $PlacesLien.Keys) { $PlacesLien[$place].Dossier = Join-Path $Temp $place; [void][IO.Directory]::CreateDirectory($PlacesLien[$place].Dossier) }   # jamais les vrais raccourcis
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services', 'Set-Alimentation', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Start-Fond', 'Invoke-Icones', 'Invoke-Changements', 'Start-Logos', 'Stop-AnciensLogos') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp; $DossierBarre = Join-Path $Temp 'Barre'; [void][IO.Directory]::CreateDirectory($DossierBarre)
    function Update-Jeux { }
    function Read-Souris { }
    function Read-Batteries { }
    function Update-BarreTaches { $script:Faits += 'barre relue' }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.Width = 1180; $Fenetre.Height = 900; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()
    $commencer = { Invoke-Clic $LignesApplication.Retirer.Droite.Children[0] }
    $lignesFiche = { (@($script:LignesVues | ForEach-Object { "$($_.Nom) : $($_.Detail)$($_.Souci)" }) -join ' // ') }
    $vraieFiche = ${function:Show-Fiche}; function Show-Fiche($Contenu) { $script:LignesVues = @($Contenu.Lignes | Where-Object { $_ }); & $vraieFiche $Contenu }

    Write-Host 'La lecture, à part'
    $UI.OngletApplication.IsChecked = $true; Wait-Fenetre -Secondes 0.2
    $journalSpicetify = Join-Path $PSScriptRoot 'SPICETIFY AUTO.log'; $dejaLa = [IO.File]::Exists($journalSpicetify)
    $script:LuVrai = $null; Read-Apart Read-RestesWindows { param($lecture) $script:LuVrai = $lecture }
    Wait-Fenetre { $script:LuVrai } 30
    $reste = $script:LuVrai.Lu | Select-Object -Last 1
    Test-Egal 'sur ce PC, sans rien changer' "[$($script:LuVrai.Erreur)] $(@($reste.Keys | Sort-Object) -join ',') $($reste.Spotify.GetType().Name)" '[] Appareils,Liens,Redemarrer,Services,Spotify Boolean'

    Test-Egal 'sans laisser de journal' ([IO.File]::Exists($journalSpicetify)) $dejaLa

    # Un faux Windows : ce que le « passage en administrateur » change est relu ici.
    $script:Departs = @{ MapsBroker = 'Desactive'; TrkWks = 'Manuel'; Spooler = 'Automatique' }
    $script:AppareilsFaux = [ordered]@{ 'USB\VID_1&PID_2\A&1' = 'Desactive'; 'HDAUDIO\B' = 'Active'; 'ROOT\C' = 'Active' }
    function Read-DepartService([string]$Nom) { $script:Departs[$Nom] }
    function Get-Service($Name) { if ($Name -eq 'TrkWks') { throw 'inconnu' }; @{ DisplayName = "Service $Name" } }
    function Read-Peripheriques { foreach ($id in $script:AppareilsFaux.Keys) { @{ Id = $id; Nom = "Appareil $id"; Etat = $script:AppareilsFaux[$id]; Attente = $script:EnAttente } } }
    $script:SpotifyFaux = $false; $vraiRestes = ${function:Read-RestesWindows}
    function Read-RestesWindows { $r = & $vraiRestes; $r.Spotify = $script:SpotifyFaux; $r }
    function Read-Apart($Fonction, $Ensuite) { if ($Fonction -ne 'Read-RestesWindows') { return }; & $Ensuite $(try { @{ Lu = @(Read-RestesWindows); Erreur = '' } } catch { @{ Lu = $null; Erreur = "$_" } }) }
    $script:Faits = @(); $script:Tache2 = ''; $script:Tourne = $false
    function Invoke-Icones([string]$Action) { $script:Faits += "icones $Action" }
    function Set-Demarrage([bool]$Actif) { $script:Faits += "demarrage $Actif"; if (-not $script:TacheCollee) { $script:Tourne = $Actif } }
    function Get-CommandeDemarrage { if ($script:Tourne) { 'x' } }
    function Set-DemarrageBarre([bool]$Actif) { $script:Faits += "barre au demarrage $Actif" }
    function Start-TravailBarre([string]$Quoi, [scriptblock]$Ensuite) { $script:Faits += "barre $Quoi"; $script:VerrouVu = $script:Occupe; if (-not $script:SouciBarre) { [IO.File]::Delete("$DossierBarre\TrayCompact.exe") }; & $Ensuite $script:SouciBarre }
    function Show-Dossier([string]$Fichier) { $script:Faits += "dossier $(Split-Path $Fichier -Leaf)" }
    function Close-Application { $script:Faits += 'fermée' }
    function Show-Passage([string]$Mode) { $script:Faits += "passage $Mode" }
    function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) { $script:Tache2 = $Arguments; $script:Faits += "admin $Admin"; if ($script:RefusFaux) { return $false }; & $script:Travail; & $Ensuite $null; $true }

    Write-Host "`nRien à remettre"
    & $commencer
    Test-Egal 'c''est dit, et le dossier est proposé' "$($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content) / $($UI.FermerFiche.Content) / $($UI.AutreFiche.Content) / $($script:Faits.Count)" 'Il n''y a rien à remettre / Fermer et montrer le dossier / Garder Opti Monor / Garder une copie / 0'
    $script:CopieFausse = $null; function Save-MaCopie { $script:CopieFausse }
    $vueCopie = { "$($UI.Fiche.Visibility) / $($UI.TitreFiche.Text) / $(& $lignesFiche) / $($UI.AutreFiche.Visibility) $($UI.TexteFiche.Text -match 'gardes-en une copie')" }
    Invoke-Clic $UI.AutreFiche; Test-Egal 'copie annulée : la fenêtre revient' (& $vueCopie) 'Visible / Il n''y a rien à remettre /  / Visible True'
    $script:CopieFausse = @{ Nom = 'Copie'; Souci = 'Pas enregistrée.' }; Invoke-Clic $UI.AutreFiche; Test-Egal 'copie ratée : c''est dit, et reproposé' (& $vueCopie) 'Visible / Il n''y a rien à remettre / Copie : Pas enregistrée. / Visible True'
    $script:CopieFausse = @{ Nom = 'Copie'; Detail = 'Gardée.' }; Invoke-Clic $UI.AutreFiche; Test-Egal 'copie gardée' (& $vueCopie) 'Visible / Il n''y a rien à remettre / Copie : Gardée. / Collapsed False'
    Test-Egal 'rien sur Spotify' ($UI.TexteFiche.Text -match 'Spotify') 'False'
    Invoke-Clic $UI.FermerFiche; Test-Egal 'garder : rien ne se passe' "$($UI.Fiche.Visibility) $($script:Faits.Count)" 'Collapsed 0'
    $script:SpotifyFaux = $true; & $commencer; Test-Egal 'Spotify a ses thèmes : c''est rappelé' ($UI.TexteFiche.Text -match 'Revenir au Spotify normal') 'True'
    Invoke-Clic $UI.ValiderFiche; Test-Egal 'le dossier est montré, puis l''application se ferme' ($script:Faits -join ', ') 'dossier Opti Monor.exe, fermée'
    $script:SpotifyFaux = $false; $script:Faits = @()

    Write-Host "`nCe qui n'est plus comme avant"
    $direct = @($Rangees.Keys | Where-Object { -not $Rangees[$_].Reglage.Admin })[0]; $admins = @($Rangees.Keys | Where-Object { $Rangees[$_].Reglage.Admin })[0..1]
    $noterOrigine = { $s = Read-Suivi; foreach ($id in @($direct) + $admins) { $s.Origine[$id] = [pscustomobject]@{ Registre = @() } }; Save-Suivi $s }
    & $noterOrigine
    Write-Json $FichierDeparts @{ MapsBroker = 'AutoDiffere'; TrkWks = 'Automatique'; Spooler = 'Automatique'; Disparu = 'Manuel' }
    $FichierPeripheriques = Join-Path $Temp 'peripheriques.json'; Write-Json $FichierPeripheriques @{ 'USB\VID_1&PID_2\A&1' = 'Active'; 'HDAUDIO\B' = 'Desactive'; 'ROOT\C' = 'Active'; 'USB\PARTI' = 'Active' }
    Save-Barre @{ Actif = $true; Demarrage = $true; Prevenir = $true; Gauche = $true; Taille = 20; Masques = @('E1'); Jeux = $true; Icones = $true; Raccourcis = $null; Rig = $false }; $script:Tourne = $true
    [IO.File]::WriteAllText("$DossierBarre\TrayCompact.exe", 'x'); Add-Lien $PlacesLien.Bureau.Dossier; $l = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path $PlacesLien.Demarrer.Dossier 'Autre.lnk')); $l.TargetPath = "$env:windir\notepad.exe"; $l.Save()
    function Invoke-Changements($Actions) { $s = Read-Suivi; foreach ($a in $Actions) { $script:Faits += "$($a.Id -eq $direct) $($a.Voulu)"; $s.Origine.Remove($a.Id); [pscustomobject]@{ Id = $a.Id; Nom = 'N'; Voulu = $a.Voulu; Ok = $true; Message = '' } }; Save-Suivi $s }
    & $commencer
    $noms = "$($Rangees[$direct].Reglage.Nom)|$($Rangees[$admins[0]].Reglage.Nom)|$($Rangees[$admins[1]].Reglage.Nom)"
    Test-Egal 'chaque partie est là' (@($script:LignesVues | ForEach-Object { $_.Nom }) -join ', ') 'Réglages de Windows, Services, Appareils, Programme en arrière-plan, Taille de la barre des tâches, Raccourcis'
    Test-Egal 'les réglages par leur nom' (@($noms -split '\|' | Where-Object { -not $script:LignesVues[0].Detail.Contains($_) }).Count) 0
    Test-Egal 'seulement les services et appareils changés' "$($script:LignesVues[1].Detail.Contains('Service MapsBroker')) $($script:LignesVues[1].Detail.Contains('TrkWks')) $($script:LignesVues[1].Detail -match 'Spooler|Disparu') / $($script:LignesVues[2].Detail)" 'True True False / Appareil USB\VID_1&PID_2\A&1, Appareil HDAUDIO\B.'
    Test-Egal 'le programme s''arrête toujours : pas d''interrupteur' "$($script:LignesVues[3].Detail) $([bool]$script:LignesVues[3].Controle) $([bool]$script:LignesVues[4].Controle)" 'Il s''arrête dans tous les cas : logos des batteries, profil qui change tout seul, icônes toujours visibles, icône d''Opti Monor. False True'
    Test-Egal 'les réglages gardés sont annoncés' ($UI.TexteFiche.Text -match 'gardent ce que tu as choisi') 'True'
    Test-Egal 'rien avant le clic' $script:Faits.Count 0
    Save-Image '40-retirer'
    Invoke-Clic $UI.FermerFiche; Test-Egal 'annuler : rien' $script:Faits.Count 0

    Write-Host "`nTout remettre"
    $script:Travail = {
        $script:Departs.MapsBroker = 'AutoDiffere'; $script:Departs.TrkWks = 'Automatique'; $script:AppareilsFaux['USB\VID_1&PID_2\A&1'] = 'Active'; $script:AppareilsFaux['HDAUDIO\B'] = 'Desactive'
        $s = Read-Suivi; foreach ($id in $admins) { $s.Origine.Remove($id) }; Save-Suivi $s
        ConvertTo-Json -InputObject @($admins | ForEach-Object { @{ Id = $_; Nom = 'N'; Ok = $true; Message = '' } }) | Set-Content -LiteralPath $FichierResultat -Encoding UTF8
    }
    & $commencer; $script:ChoixRetrait[1].Coche = $false; $script:CopieFausse = $null; Invoke-Clic $UI.AutreFiche
    Test-Egal 'copie annulée : ce qui était décoché le reste' "$(@($script:ChoixRetrait | ForEach-Object { $_.Coche }) -join ' ') $($script:LignesVues[1].Controle.IsChecked)" 'True False True True True True False'; $script:CopieFausse = @{ Nom = 'Copie'; Detail = 'Gardée.' }
    Invoke-Clic $UI.FermerFiche; & $commencer; Test-Egal 'une nouvelle fois : tout est coché' (@($script:ChoixRetrait | Where-Object { -not $_.Coche }).Count) 0
    Invoke-Clic $UI.AutreFiche; Test-Egal 'une copie avant de remettre' "$($UI.TitreFiche.Text) $($script:LignesVues[-2].Detail) $($script:LignesVues[-1].Detail) $($UI.AutreFiche.Visibility)" 'Retirer Opti Monor bureau. Gardée. Collapsed'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'rien d''autre pendant que la barre change, puis c''est relâché' "$($script:VerrouVu) $($script:Occupe)" 'True False'
    Test-Egal 'les raccourcis d''Opti Monor, pas les autres' "$([IO.Directory]::GetFiles($PlacesLien.Bureau.Dossier).Count) $([IO.Directory]::GetFiles($PlacesLien.Demarrer.Dossier).Count)" '0 1'
    Test-Egal 'dans l''ordre, avec une seule autorisation' ($script:Faits -join ', ') 'icones rendre, demarrage False, True Origine, barre Enlever, barre au demarrage False, admin True, barre relue'
    $moi = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value; $attendus = $Rangees.Keys | Where-Object { $_ -in $admins }
    Test-Egal 'ce qui est demandé' ($script:Tache2.Replace($PSScriptRoot, 'A').Replace($Temp, 'T').Replace($moi, 'MOI')) ('-File "A\Retirer.ps1" -ServicesRemis "' + (@('MapsBroker=AutoDiffere', 'TrkWks=Automatique' | Sort-Object { $script:Tache2.IndexOf($_) }) -join '|') + '" -CompteRemis "T\services.tsv" -AppareilsCoupes "HDAUDIO\B" -AppareilsRemis "USB\VID_1&PID_2\A&1" -ReglagesRemis "' + ($attendus -join ',') + '" -SidRetrait MOI')
    Test-Egal 'le bilan' "$($UI.TitreFiche.Text) / $(& $lignesFiche) / $($UI.AutreFiche.Visibility)" 'C''est fait / Réglages de Windows : Comme avant. // Services : Comme avant. // Appareils : Comme avant. // Programme en arrière-plan : Arrêté. // Taille de la barre des tâches : Comme avant. // Raccourcis : Enlevés. // Copie : Gardée. / Collapsed'
    $b = Read-Barre; Test-Egal 'le programme n''a plus rien à faire, ses choix restent' "$(@(Get-RolesProgramme).Count) $($b.Raccourcis) $($b.Gauche) $($b.Taille) $($b.Masques)" '0 False True 20 E1'
    Test-Egal 'plus rien à retenir, sauf l''appareil et le service partis' "$(@((Read-DepartsAvant).Keys).Count) $(@((Read-OriginePeripheriques).Keys).Count)" '0 0'
    Save-Image '41-fait'
    Invoke-Clic $UI.FermerFiche; & $commencer; Test-Egal 'une deuxième fois : plus rien' $UI.TitreFiche.Text 'Il n''y a rien à remettre'; Invoke-Clic $UI.FermerFiche

    Write-Host "`nUn redémarrage à faire"
    & $noterOrigine; $script:AppareilsFaux['USB\VID_1&PID_2\A&1'] = 'Desactive'; Write-Json $FichierPeripheriques @{ 'USB\VID_1&PID_2\A&1' = 'Active' }; $script:EnAttente = $true
    $vraiEtats = ${function:Update-Etats}; function Update-Etats { & $vraiEtats; $Rangees[$admins[0]].Attente = $script:EnAttente }
    & $commencer; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'c''est dit, pas « comme avant » tout court' "$($UI.TitreFiche.Text) / $(& $lignesFiche) / $($UI.TexteFiche.Text)" "C'est fait / Réglages de Windows : Comme avant au prochain redémarrage : $($Rangees[$admins[0]].Reglage.Nom). // Appareils : Comme avant au prochain redémarrage : Appareil USB\VID_1&PID_2\A&1. / Pour finir, supprime le dossier d'Opti Monor et redémarre le PC. Tes profils sont dedans : gardes-en une copie si tu comptes revenir."
    $script:EnAttente = $false; Invoke-Clic $UI.FermerFiche

    Write-Host "`nUn profil de jeu encore en place"
    $script:Faits = @(); Write-Json $FichierPartie @{ Nom = 'Mon jeu'; Profil = 'Jeu'; Date = (Get-Date).ToString('s') }
    & $commencer; Test-Egal 'appliqué tout seul : repasser d''abord' "$($UI.TitreFiche.Text) / $($UI.AutreFiche.Content)" 'Repasse d''abord en Bureautique / Continuer quand même'
    Invoke-Clic $UI.ValiderFiche; Test-Egal 'le bouton y mène' ($script:Faits -join ',') 'passage Bureau'
    & $commencer; Invoke-Clic $UI.AutreFiche; Test-Egal 'ou continuer' $UI.TitreFiche.Text 'Il n''y a rien à remettre'; Invoke-Clic $UI.FermerFiche; Clear-Partie
    $script:Profils.Avant.Alimentation.Mode = 'x'; & $commencer; Test-Egal 'une valeur d''avant attend encore : pareil' $UI.TitreFiche.Text 'Repasse d''abord en Bureautique'; $script:Profils.Avant.Alimentation.Clear(); Invoke-Clic $UI.FermerFiche

    Write-Host "`nQuand ça ne marche pas"
    & $noterOrigine; Write-Json $FichierDeparts @{ TrkWks = 'Manuel' }; $script:Faits = @(); $script:RefusFaux = $true
    & $commencer; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'autorisation refusée : ce qui reste est dit' "$($UI.TitreFiche.Text) / $(@($script:LignesVues | ForEach-Object { [bool]($_.Souci -match '^Autorisation refusée\. Reste à remettre') }) -join ' ') / $($script:LignesVues[1].Souci) / $($UI.AutreFiche.Content)" 'Il reste quelque chose à remettre / True True / Autorisation refusée. Reste à remettre : TrkWks. / Recommencer'
    Test-Egal 'le démarrage d''avant est gardé' (Read-DepartsAvant).TrkWks 'Manuel'
    Save-Image '42-refus'
    $script:RefusFaux = $false; $script:Travail = { ConvertTo-Json -InputObject @(@{ Id = $admins[0]; Nom = 'Un réglage'; Ok = $false; Message = 'refusé par Windows' }) | Set-Content -LiteralPath $FichierResultat -Encoding UTF8 }
    Invoke-Clic $UI.AutreFiche; Test-Egal 'recommencer relit tout' $UI.TitreFiche.Text 'Retirer Opti Monor'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'Windows refuse : la raison est dite' "$($script:LignesVues[0].Souci -match '^Pas remis : .+ Un réglage : refusé par Windows$') / $($script:LignesVues[1].Souci)" 'True / Pas remis : TrkWks.'
    Invoke-Clic $UI.FermerFiche
    [IO.File]::WriteAllText("$DossierBarre\TrayCompact.exe", 'x'); $script:SouciBarre = 'TrayCompact ne s''est pas fermé.'; $b = Read-Barre; $b.Jeux = $true; Save-Barre $b; $script:Tourne = $true; $script:TacheCollee = $true
    Write-Json $FichierDeparts @{}; $s = Read-Suivi; $s.Origine.Clear(); Save-Suivi $s; $script:Faits = @()
    & $commencer; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'barre et programme qui résistent, sans demander l''autorisation' "$(& $lignesFiche) / $($script:Faits -match 'admin')" 'Programme en arrière-plan : Windows le lance encore à chaque démarrage. // Taille de la barre des tâches : Pas remis : TrayCompact. TrayCompact ne s''est pas fermé. / '
    Invoke-Clic $UI.FermerFiche

    Write-Host "`nGarder une partie"
    $script:SouciBarre = ''; $script:TacheCollee = $false; $script:Faits = @(); & $noterOrigine
    & $commencer; foreach ($c in $script:ChoixRetrait) { $c.Coche = $false }; Invoke-Clic $UI.ValiderFiche
    Test-Egal 'tout décoché : rien n''est touché' "$($script:Faits.Count) $($UI.TitreFiche.Text) / $($script:LignesVues[-1].Detail)" '0 C''est fait / Gardé, comme tu l''as choisi : TrayCompact.'
    Invoke-Clic $UI.FermerFiche

    Write-Host "`nPas maintenant"
    $script:Faits = @(); $script:EnJeu = $true; & $commencer
    Test-Egal 'mode Jeu actif : d''abord la Bureautique' "$($UI.TitreFiche.Text) / $($UI.ValiderFiche.Content)" 'Repasse d''abord en Bureautique / Repasser en Bureautique'
    Invoke-Clic $UI.ValiderFiche; Test-Egal 'le retour est lancé' ($script:Faits -join ',') 'passage Bureau'
    $script:EnJeu = $false; $script:Occupe = $true; Start-Retirer; Test-Egal 'un changement en cours' "$($UI.Statut.Text) $($UI.Fiche.Visibility)" 'Encore un instant : un changement est en cours. Collapsed'; $script:Occupe = $false
    function Read-RestesWindows { throw 'panne' }; & $commencer
    Test-Egal 'Windows ne répond pas' "$($UI.Statut.Text) $($UI.Fiche.Visibility) $($LignesApplication.Retirer.Droite.Children[0].IsEnabled)" 'Windows n''a pas répondu : panne Collapsed True'

    Write-Host "`nLe passage en administrateur, avec de faux scripts"
    $faux = Join-Path $Temp 'Faux [1] é'; [void][IO.Directory]::CreateDirectory($faux); [IO.File]::Copy((Join-Path $PSScriptRoot 'Retirer.ps1'), "$faux\Retirer.ps1")
    foreach ($f in 'Services', 'Peripheriques', 'Moteur') { [IO.File]::WriteAllText("$faux\$f.ps1", "[IO.File]::AppendAllText((Join-Path `$PSScriptRoot 'recu.txt'), '$f ' + (`$args -join ' ; ') + [char]10)$(if ($f -eq 'Services') { "; throw 'panne'" })", [Text.UTF8Encoding]::new($true)) }
    $p = Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$faux\Retirer.ps1`" -ServicesRemis `"A=Manuel|B=AutoDiffere`" -CompteRemis `"C:\Un dossier\s.tsv`" -AppareilsRemis `"USB\VID_1&PID_2\A&1|ROOT\C`" -ReglagesRemis `"Un,Deux`" -SidRetrait S-1" -WindowStyle Hidden -PassThru -Wait
    Test-Egal 'chacun reçoit sa part, même si le premier échoue' "$($p.ExitCode) $([IO.File]::ReadAllText("$faux\recu.txt").Trim() -replace "`n", ' // ')" '0 Services -ServicesVoulus ; A=Manuel|B=AutoDiffere ; -CompteServices ; C:\Un dossier\s.tsv // Peripheriques -PeripheriquesRemis ; USB\VID_1&PID_2\A&1|ROOT\C // Moteur -Retablir ; Un,Deux ; -Sid ; S-1'

    Update-Index
    Test-Egal 'trouvé par la recherche' (@(Find-Reglages 'désinstaller opti monor')[0].Titre) 'Retirer Opti Monor'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    $script:Occupe = $false; $script:Essai = $null
    if ($Fenetre) { $Fenetre.Close() }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
