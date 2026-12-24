# Vérifie que la fenêtre répond tout de suite (Fluide.ps1) : l'onglet se montre avant d'être rempli, les lectures se font à part,
# la fenêtre d'un changement de mode s'ouvre avant d'avoir la réponse de Windows, et les onglets se préparent quand rien ne bouge.
# Ce qui se lit à part vient d'un faux fichier : rien n'est changé sur ce PC.
#   powershell -STA -File Tests-Fluide.ps1
$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorFluide-$PID"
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
        Start-Sleep -Milliseconds 10
    }
}
function Wait-Lectures { Wait-Fenetre { -not $Lectures.Count } 15 }
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)) }

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }   # jamais une vraie demande d'administrateur, ni un vrai service
    foreach ($c in $Rangees.Values) { $c.Reglage.Admin = $false }   # jamais le vrai moteur en administrateur
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }
    $Donnees = $Temp
    $FichierConfig = Join-Path $Temp 'Config.psd1'; Copy-Item -LiteralPath (Join-Path (Split-Path $PSScriptRoot) 'Config.psd1') $FichierConfig
    $vraisFichiers = $FichiersLecture; $vraiDossier = $DossierScripts
    # Ce que le PowerShell à part charge : de fausses lectures, lentes, qui notent chaque passage.
    [IO.File]::WriteAllText("$Temp\Faux.ps1", @'
$Journal = Join-Path $DossierScripts 'lectures.txt'
if (Test-Path (Join-Path $DossierScripts 'casse.txt')) { throw 'fichier abîmé' }
$script:Chargements++
function Note([string]$Quoi) { [IO.File]::AppendAllText($Journal, "$Quoi ") }
function Lire-Vite($a, $b) { "$a+$b"; "charge $script:Chargements fois" }
function Lire-Lent([string]$Nom) { Note $Nom; Start-Sleep -Milliseconds 250; $Nom }
function Lire-Autre { Start-Sleep -Milliseconds 250; 'autre' }
function Lire-Rien { }
function Lire-Erreur { throw 'Windows ne répond pas' }
function Lire-Fil { [Threading.Thread]::CurrentThread.ManagedThreadId; "$([Threading.Thread]::CurrentThread.ApartmentState)" }
function Get-ServicesConcernes($Config) { Start-Sleep -Milliseconds 200; if (Test-Path (Join-Path $DossierScripts 'panne.txt')) { throw 'services muets' }
    @{ Nom = 'FauxService'; Modele = 'FauxService'; Affichage = 'Faux service'; Type = 'Windows'; Raison = ''; Programme = '' } }
function Read-Ouverts($Config, [bool]$AvecTaches) { Start-Sleep -Milliseconds 100; Note "ouverts-$AvecTaches"; @{ Applis = @(@{ Nom = 'Brave'; Garder = $false; Type = 'Appli' }); Taches = @() } }
'@, [Text.UTF8Encoding]::new($true))
    $FichiersLecture = @('Faux'); $DossierScripts = $Temp
    $journal = { if (Test-Path "$Temp\lectures.txt") { [IO.File]::ReadAllText("$Temp\lectures.txt").Trim(); Remove-Item "$Temp\lectures.txt" } }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); Wait-Fenetre -Secondes 0.3

    Write-Host "`nSans la fenêtre : tout sur place, dans l'ordre"
    function Lire-Ici { 'ici' }; function Lire-Casse { throw 'cassé' }
    $script:recu = @(); Read-Apart Lire-Ici { param($l) $script:recu += "$($l.Lu) [$($l.Erreur)]" }; Read-Apart Lire-Casse { param($l) $script:recu += "$(@($l.Lu).Count) [$($l.Erreur)]" }
    Test-Egal 'la lecture, et son erreur' ($script:recu -join ' / ') 'ici [] / 0 [cassé]'
    $script:recu = @(); Invoke-Apres { param($a, $b) $script:recu += "$a$b" } @('x', 1); Test-Egal 'une action' $script:recu 'x1'

    Write-Host "`nLire à part"
    $script:Fluide = $true
    $noter = { param($l) $script:recu += "$($l.Lu -join ',')[$($l.Erreur)]" }
    $script:recu = @(); $c = [Diagnostics.Stopwatch]::StartNew(); Read-Apart Lire-Lent $noter @('a'); $rendu = $c.ElapsedMilliseconds
    Test-Egal 'la main est rendue avant la réponse' "$($rendu -lt 200) $($script:recu.Count) $(Test-EnLecture Lire-Lent)" 'True 0 True'
    Wait-Lectures; Test-Egal 'puis la réponse arrive' "$($script:recu) $(Test-EnLecture Lire-Lent) $($MinuteurLecture.IsEnabled)" 'a[] False False'
    $script:recu = @(); Read-Apart Lire-Vite $noter @(1, 'deux'); Wait-Lectures; Test-Egal 'plusieurs valeurs, et les fichiers chargés une seule fois' $script:recu '1+deux,charge 1 fois[]'
    $script:recu = @(); Read-Apart Lire-Rien { param($l) $script:recu += "$($null -eq $l.Lu) $($l.Lu.Count)" }; Wait-Lectures; Test-Egal 'rien à lire : une liste vide' $script:recu 'False 0'
    $script:recu = @(); Read-Apart Lire-Erreur $noter; Wait-Lectures; Test-Egal 'une erreur est transmise' $script:recu '[Windows ne répond pas]'
    $script:recu = @(); Read-Apart Lire-Fil { param($l) $script:recu += "$($l.Lu[0] -ne [Threading.Thread]::CurrentThread.ManagedThreadId) $($l.Lu[1])" }; Wait-Lectures; Test-Egal 'pas dans la fenêtre' $script:recu 'True STA'
    $script:recu = @(); $c.Restart(); Read-Apart Lire-Lent $noter @('b'); Read-Apart Lire-Autre $noter; Wait-Lectures
    Test-Egal 'deux lectures à la fois, pas plus' "$(($script:recu | Sort-Object) -join ' ') $($script:Lecteurs.Count)" 'autre[] b[] 2'
    [void](& $journal); $script:recu = @(); foreach ($n in 'c', 'd', 'e') { Read-Apart Lire-Lent $noter @($n) }; Wait-Lectures
    Test-Egal 'demandée trois fois : celle du milieu ne sert à rien' "$($script:recu) / $(& $journal)" 'c[] e[] / c e'
    $script:recu = @(); Read-Apart Lire-Lent $noter @('f'); Read-Apart Lire-Lent $noter @('g'); Stop-Lectures Lire-Lent; Test-Egal 'un changement entre-temps' (Test-EnLecture Lire-Lent) 'False'
    Wait-Lectures; Test-Egal '... la vieille réponse est jetée' "$($script:recu.Count) $($script:Lecteurs.Pris -contains $true)" '0 False'
    $script:recu = @(); Read-Apart Lire-Rien { throw 'mal affiché' }; Wait-Lectures; Read-Apart Lire-Vite $noter @(3, 4); Wait-Lectures
    Test-Egal 'un affichage raté est dit, et n''arrête pas la suite' "$($UI.Statut.Text) $($script:recu) $([IO.File]::ReadAllText("$Temp\Donnees\erreurs.txt") -match 'mal affiché')" 'Erreur : mal affiché 3+4,charge 1 fois[] True'
    $script:Lecteurs | ForEach-Object { $_.Espace.Dispose() }; $script:Lecteurs = @(); [IO.File]::WriteAllText("$Temp\casse.txt", ''); $script:recu = @(); Read-Apart Lire-Vite $noter @(5, 6); Wait-Lectures
    Remove-Item "$Temp\casse.txt"; Read-Apart Lire-Vite $noter @(7, 8); Wait-Lectures
    Test-Egal 'fichiers illisibles : dit, puis retenté' ($script:recu -join ' ') '[fichier abîmé] 7+8,charge 1 fois[]'

    Write-Host "`nLe clic se voit d'abord"
    $script:recu = @(); $menu = New-Choix 'Essai' @(@{ Texte = 'A'; Valeur = 'a' }, @{ Texte = 'B'; Valeur = 'b' }) 'a' 'menu' { param($d, $v) $script:recu += "$d=$v" } 100
    $bascule = New-Bascule 'Essai' $false 'bascule' { param($d, $v) $script:recu += "$d=$v" }
    $menu.SelectedIndex = 1; $bascule.IsChecked = $true; Test-Egal 'le menu et l''interrupteur ont bougé, le travail attend' "$($menu.SelectedItem.Content) $($bascule.IsChecked) $($script:recu.Count)" 'B True 0'
    $avantClic = $null; [void]$Fenetre.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Input, [Action] { $script:avantClic = $script:recu -join ' ' })
    Wait-Fenetre { $null -ne $script:avantClic }; Test-Egal 'il est fait, dans l''ordre, avant le clic suivant' $script:avantClic 'menu=b bascule=True'
    $script:recu = @(); $script:Affichage = $true; $bascule.IsChecked = $false; $script:Affichage = $false; Wait-Fenetre -Secondes 0.1; Test-Egal 'une valeur mise par l''application ne lance rien' $script:recu.Count '0'

    Write-Host "`nLes onglets"
    $script:ouverts = @(); $vraisOnglets = @{}; foreach ($o in 'OngletFps', 'OngletNettoyage', 'OngletSouris') { $vraisOnglets[$o] = $Pages[$o].Ouvrir; $Pages[$o].Ouvrir = [scriptblock]::Create("`$script:ouverts += '$o'") }
    $UI.OngletFps.IsChecked = $true; Test-Egal 'la page est là, pas encore remplie' "$($UI[$Pages.OngletFps.Page].Visibility) $($UI[$Pages.OngletAccueil.Page].Visibility) $($script:ouverts.Count)" 'Visible Collapsed 0'
    Wait-Fenetre { $script:ouverts }; Test-Egal 'puis elle se remplit' $script:ouverts 'OngletFps'
    $script:ouverts = @(); $UI.OngletNettoyage.IsChecked = $true; $UI.OngletSouris.IsChecked = $true; Wait-Fenetre -Secondes 0.2; Test-Egal 'vite d''un onglet à l''autre : seul le dernier' $script:ouverts 'OngletSouris'
    $script:ouverts = @(); $UI.OngletFps.IsChecked = $true; Complete-Onglet; $deja = "$($script:ouverts)"; Wait-Fenetre -Secondes 0.2; Test-Egal 'depuis la recherche : rempli tout de suite, une seule fois' "$deja / $($script:ouverts)" 'OngletFps / OngletFps'
    foreach ($o in $vraisOnglets.Keys) { $Pages[$o].Ouvrir = $vraisOnglets[$o] }

    Write-Host "`nChanger de mode"
    function Test-GHub { $false }; function Read-Ecrans { }; function Update-Etats { }; $script:lance = 0; function Start-Passage { $script:lance++ }
    $voir = { "$($UI.Fiche.Visibility) $($UI.ValiderFiche.IsEnabled) $(@($UI.OngletsFiche.Children).Count) [$($UI.TexteFiche.Text)]" }
    [void](& $journal); Show-Passage Jeu
    Test-Egal 'la fenêtre s''ouvre avant la réponse, sans pouvoir valider' "$(& $voir) $($UI.TitreFiche.Text)" 'Visible False 4 [Je regarde ce qui est ouvert sur ton PC...] Passer en mode Jeu'
    Wait-Lectures; Test-Egal 'puis elle se remplit' "$($UI.Fiche.Visibility) $($UI.ValiderFiche.IsEnabled) $($UI.TexteFiche.Text -like 'Je regarde*') $(($script:ChoixPassage | ForEach-Object { $_.Nom }) -join ',') $($script:ServicesPassage.Nom)" 'Visible True False Brave FauxService'
    Invoke-Clic $UI.FermerFiche; Show-Passage Jeu; Invoke-Clic $UI.FermerFiche; Wait-Lectures; Test-Egal 'annulée pendant la lecture : elle ne revient pas' "$($UI.Fiche.Visibility) $script:lance" 'Collapsed 0'
    Show-Passage Jeu; Show-Fiche @{ Titre = 'Autre chose'; Texte = 'x' }; Wait-Lectures; Test-Egal 'une autre fenêtre ouverte entre-temps reste' "$($UI.TitreFiche.Text) $($UI.Fiche.Visibility)" 'Autre chose Visible'; Close-Fiche
    Show-Passage Bureau; Wait-Fenetre -Secondes 0.03; Close-Fiche; $script:remplies = 0; $vraie = ${function:Get-ChoixPassage}; function Get-ChoixPassage([string]$Mode, $Ouvertes) { $script:remplies++; & $vraie $Mode $Ouvertes }
    [void](& $journal); Show-Passage Jeu; Wait-Lectures; Test-Egal 'l''autre mode annulé juste avant : sa réponse ne sert pas' "$($UI.TitreFiche.Text) $($UI.Fiche.Visibility) $script:remplies $((& $journal) -split ' ' | Select-Object -Last 1)" 'Passer en mode Jeu Visible 1 ouverts-True'; Close-Fiche
    Show-Passage Bureau; Wait-Lectures; Test-Egal 'rien à choisir : le changement se fait' "$($UI.Fiche.Visibility) $script:lance" 'Collapsed 1'; $script:lance = 0
    [IO.File]::WriteAllText("$Temp\panne.txt", ''); Show-Passage Jeu; Wait-Lectures; Remove-Item "$Temp\panne.txt"
    Test-Egal 'Windows ne répond pas : dit, et rien n''est lancé' "$($UI.Fiche.Visibility) $($UI.Statut.Text) $script:lance" 'Collapsed Erreur : services muets 0'

    Write-Host "`nPréparer la suite quand rien ne bouge"
    $script:faits = @(); $Preparations = @({ $script:faits += 'un' }, { throw 'raté' }, { $script:faits += 'trois' }); $MinuteurPreparation.Interval = [timespan]::FromMilliseconds(20)
    $script:Occupe = $true; Start-Preparation; Wait-Fenetre -Secondes 0.2; $pendant = $script:faits.Count; $script:Occupe = $false
    $UI.Fiche.Visibility = 'Visible'; Wait-Fenetre -Secondes 0.2; $pendant += $script:faits.Count; $UI.Fiche.Visibility = 'Collapsed'
    Test-Egal 'pas pendant un changement, ni derrière une fenêtre' $pendant '0'
    Wait-Fenetre { -not $MinuteurPreparation.IsEnabled }; Test-Egal 'une fois chacune, même si l''une échoue' "$($script:faits) $($MinuteurPreparation.IsEnabled)" 'un trois False'
    Start-Preparation; Test-Egal 'et une seule fois' $MinuteurPreparation.IsEnabled 'False'

    Write-Host "`nLes vraies lectures de ce PC, à part (lecture seule)"
    $FichiersLecture = $vraisFichiers; $DossierScripts = $vraiDossier; $script:Lecteurs | ForEach-Object { $_.Espace.Dispose() }; $script:Lecteurs = @()
    $script:recu = @{}; foreach ($f in 'Read-EcransApart', 'Read-EtatSouris', 'Read-Alimentation', 'Read-CarteReglee', 'Read-Peripheriques', 'Read-Point', 'Read-Securite', 'Read-EtatPc', 'Read-AutresLogiciels', 'Get-CarteGraphique', 'Get-ProgrammesInstalles') {
        Read-Apart $f ([scriptblock]::Create("param(`$l) `$script:recu['$f'] = `$l")) }
    Wait-Lectures; Test-Egal 'chacune se fait hors de la fenêtre, sans erreur' "$($script:recu.Count) $(($script:recu.Keys | Where-Object { $script:recu[$_].Erreur } | ForEach-Object { "$_ : $($script:recu[$_].Erreur)" }) -join ' ; ')" '11 '
    . (Join-Path (Split-Path $PSScriptRoot) 'ModeJeu.ps1'); $config = Import-PowerShellDataFile -LiteralPath $FichierConfig; $ensemble = Get-ProgrammesParNom
    $ids = { param($liste) (@($liste | ForEach-Object { $_.Id }) | Sort-Object) -join ',' }
    $differents = @(foreach ($a in @($config.Applis) + @{ Nom = 'jokers'; Processus = 'svc*', 'expl?rer'; Systeme = $true }) { if ((& $ids (Get-ProcessusAppli $a)) -ne (& $ids (Get-ProcessusAppli $a $ensemble))) { $a.Nom } })
    Test-Egal 'les applis ouvertes trouvées d''un coup sont les mêmes qu''une par une' "$($differents -join ',') $((Get-ProcessusAppli @{ Processus = 'expl?rer' } $ensemble).Count -ge 1)" ' True'

    $Fenetre.Close()
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally { Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue }

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
