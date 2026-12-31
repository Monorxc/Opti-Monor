# Répondre aux clics tout de suite. Chargé par Application.ps1.
# Une page ou un interrupteur se montre d'abord, le travail suit. Ce qui est long à lire dans Windows se lit dans un PowerShell à part,
# à l'intérieur de ce même programme : la fenêtre ne l'attend pas.
# Tant que $script:Fluide est faux (les tests, ou un jeu qui s'ouvre sans la fenêtre), tout se fait sur place, dans l'ordre.

$script:Fluide = $false
# Ce que le PowerShell à part sait faire : lire. Ces fichiers ne touchent à la fenêtre que dans leurs fonctions d'affichage, qu'il n'appelle pas.
$FichiersLecture = 'Moteur', '..\ModeJeu', 'MisesAJour', 'CarteGraphique', 'Ecrans', 'Resolutions', 'Souris', 'Alimentation', 'Peripheriques', 'Restauration', 'Securite', 'Conseils', 'Batteries', 'Outils', 'Confidentialite', 'Demarrage', 'Services', 'Nettoyage', 'Signaler', 'Liens', 'Retirer'
# Un PowerShell à part commence vide : il charge nos fichiers à sa première lecture, puis les garde.
$OuvertureLecteur = @'
param($FonctionLue, $ValeursLues, $DossierScripts, $FichiersLecture, $Trace)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml
Set-Item function:Write-Erreur $Trace
foreach ($fichier in $FichiersLecture) { . $(if ('Langue' -as [type] -and [Langue]::Traduite) { [Chargeur]::Script([IO.Path]::GetFullPath("$DossierScripts\$fichier.ps1")) } else { "$DossierScripts\$fichier.ps1" }) }
& $FonctionLue @ValeursLues
'@
$LecteursMaximum = 2
$script:Lecteurs = @()
$Lectures = [Collections.Generic.List[object]]::new()   # en cours ou en attente
$MinuteurLecture = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(15) }

# ------------------------------------------------------- Après l'affichage ------

# Fait $Action juste après avoir montré l'effet du clic, et avant le clic suivant : l'interrupteur bouge sans attendre la fin du travail.
function Invoke-Apres([scriptblock]$Action, $Arguments = @()) {
    if (-not $script:Fluide) { return & $Action @Arguments }
    [void]$Fenetre.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Loaded, [Action[object]] { param($suite) $arguments = $suite.Arguments; & $suite.Action @arguments }, @{ Action = $Action; Arguments = $Arguments })
}

# ---------------------------------------------------------- Lire à part ------

# Appelle $Fonction sans figer la fenêtre, puis $Ensuite avec @{ Lu; Erreur }. Lu est toujours une liste.
# Demandée deux fois pendant que les PowerShell à part sont pris, elle n'est lue qu'une fois.
function Read-Apart([string]$Fonction, [scriptblock]$Ensuite, $Arguments = @()) {
    if (-not $script:Fluide) {
        $lecture = @{ Lu = @(); Erreur = '' }
        try { $lecture.Lu = @(& $Fonction @Arguments) } catch { $lecture.Erreur = $_.Exception.GetBaseException().Message }
        return & $Ensuite $lecture
    }
    foreach ($l in @($Lectures | Where-Object { $_.Fonction -eq $Fonction -and -not $_.Travail })) { [void]$Lectures.Remove($l) }
    $Lectures.Add(@{ Fonction = $Fonction; Arguments = $Arguments; Ensuite = $Ensuite; Lecteur = $null; Travail = $null; Attente = $null; Perimee = $false })
    Start-Lectures
}

# Ce qui est en train d'être lu ne vaut plus rien : un changement vient d'être fait, ou une lecture plus récente.
function Stop-Lectures([string[]]$Fonctions) {
    foreach ($l in @($Lectures | Where-Object { $_.Fonction -in $Fonctions })) { if ($l.Travail) { $l.Perimee = $true } else { [void]$Lectures.Remove($l) } }
}
function Test-EnLecture([string]$Fonction) { [bool]@($Lectures | Where-Object { $_.Fonction -eq $Fonction -and -not $_.Perimee }).Count }

function Get-LecteurLibre {
    $libre = $script:Lecteurs | Where-Object { -not $_.Pris } | Select-Object -First 1
    if (-not $libre -and $script:Lecteurs.Count -lt $LecteursMaximum) {
        $etat = [Management.Automation.Runspaces.InitialSessionState]::CreateDefault()
        $etat.ExecutionPolicy = 'Bypass'   # pour ce processus seulement, comme Opti Monor.exe : sinon Windows peut refuser nos propres fichiers
        $libre = @{ Espace = [Management.Automation.Runspaces.RunspaceFactory]::CreateRunspace($etat); Pris = $false; Pret = $false }
        $libre.Espace.ApartmentState = 'STA'   # demandé par l'Explorateur (disque chiffré)
        $libre.Espace.Open()
        $script:Lecteurs += $libre
    }
    $libre
}

function Start-Lectures {
    foreach ($l in @($Lectures)) {
        if ($l.Travail -or @($Lectures | Where-Object { $_.Travail -and $_.Fonction -eq $l.Fonction }).Count) { continue }   # la même est en cours : chacune son tour, pour finir par la plus récente
        $lecteur = Get-LecteurLibre
        if (-not $lecteur) { break }
        $lecteur.Pris = $true
        $l.Lecteur = $lecteur
        $l.Travail = [PowerShell]::Create()
        $l.Travail.Runspace = $lecteur.Espace
        if ($lecteur.Pret) { [void]$l.Travail.AddScript('param($FonctionLue, $ValeursLues) & $FonctionLue @ValeursLues').AddArgument($l.Fonction).AddArgument($l.Arguments) }
        else { [void]$l.Travail.AddScript($OuvertureLecteur).AddArgument($l.Fonction).AddArgument($l.Arguments).AddArgument($DossierScripts).AddArgument($FichiersLecture).AddArgument(${function:Write-Erreur}.ToString()) }
        $l.Attente = $l.Travail.BeginInvoke()
    }
    if ($Lectures.Count) { $MinuteurLecture.Start() } else { $MinuteurLecture.Stop() }
}

$MinuteurLecture.Add_Tick({
        foreach ($l in @($Lectures | Where-Object { $_.Travail -and $_.Attente.IsCompleted })) {
            [void]$Lectures.Remove($l)
            $lecture = @{ Lu = @(); Erreur = '' }
            try { $lecture.Lu = @($l.Travail.EndInvoke($l.Attente)); $l.Lecteur.Pret = $true } catch { $lecture.Erreur = $_.Exception.GetBaseException().Message }
            $l.Travail.Dispose()
            $l.Lecteur.Pris = $false
            if ($l.Perimee) { continue }
            try { & $l.Ensuite $lecture } catch { Write-Erreur $_; Set-Statut "Erreur : $($_.Exception.Message)" }
        }
        Start-Lectures
    })

# ------------------------------------------- Attendre l'autorisation de Windows ------

# Lance un programme en administrateur. Windows ne répond qu'une fois l'autorisation donnée ou refusée : demandée d'ici, la fenêtre resterait
# figée pendant ce temps, et cliquer dessus ferait dire à Windows qu'Opti Monor ne répond pas. Elle continue donc de vivre, mais rien ne peut y être lancé.
function Start-Autorise($Options) {
    $Options.Verb = 'RunAs'
    if (-not $script:Fluide) { return Start-Process @Options }
    $occupe = $script:Occupe
    $script:Occupe = $true
    Update-Pied
    $travail = [PowerShell]::Create().AddScript('param($options) $ErrorActionPreference = ''Stop''; Start-Process @options').AddArgument($Options)
    $attente = $travail.BeginInvoke()
    $cadre = [Windows.Threading.DispatcherFrame]::new()
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(40); Tag = @{ Attente = $attente; Cadre = $cadre } }
    $minuteur.Add_Tick({ param($source) if ($source.Tag.Attente.IsCompleted) { $source.Stop(); $source.Tag.Cadre.Continue = $false } })
    $minuteur.Start()
    try { [Windows.Threading.Dispatcher]::PushFrame($cadre); $travail.EndInvoke($attente) | Select-Object -First 1 }
    finally { $minuteur.Stop(); $travail.Dispose(); $script:Occupe = $occupe; Update-Pied }
}

# --------------------------------------------------- Remplir un onglet ------

# L'onglet se montre avec ce qu'il affichait la dernière fois, puis il est relu. Si on est déjà passé à un autre, il ne l'est pas.
$script:OngletARemplir = ''
function Start-Onglet([string]$Onglet) {
    $script:OngletARemplir = $Onglet
    if ($script:Fluide) { [void]$Fenetre.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Background, [Action] { Complete-Onglet }) } else { Complete-Onglet }
}
function Complete-Onglet {
    $onglet = $script:OngletARemplir
    $script:OngletARemplir = ''
    if (-not $onglet -or -not $UI[$onglet].IsChecked) { return }
    if ($Pages[$onglet].Ouvrir) { & $Pages[$onglet].Ouvrir }
    Update-Pied
}

# --------------------------------------------------- Préparer la suite ------

# Peu après l'ouverture, pendant que rien ne bouge : ce que la première visite d'un onglet, ou la première recherche, aurait à créer.
# Une étape à la fois, et rien de déjà fait n'est refait. Aucune ne lance de programme ni ne change quoi que ce soit.
$Preparations = @(
    { if (-not $script:Alimentation) { Read-Apart Read-Alimentation { param($lecture) if (-not $lecture.Erreur -and -not $script:Alimentation) { $script:Alimentation = $lecture.Lu[0] } } } }
    { if ($null -eq $script:NomsInstalles) { Read-Apart Get-ProgrammesInstalles { param($lecture) if (-not $lecture.Erreur -and $null -eq $script:NomsInstalles) { $script:NomsInstalles = @($lecture.Lu | ForEach-Object { $_.Nom }) } } } }
    { Initialize-Colonne Bureau }
    { Initialize-Colonne Jeu }
    { Update-Apparence }
    { Add-Applis }
    { if (-not $LignesOutils.Count) { Add-Outils; Update-Outils } }
    { if (-not $UI.ListeTaille.Children.Count) { Update-Icones; Update-BarreTaches } }
    { if (-not $UI.ListeElements.Children.Count) { Update-Elements } }
    { if (-not $script:Evenements) { Read-Evenements }; Update-Evenements }
    { foreach ($onglet in $Pages.Keys) { if ($onglet -notin $SansIndex) { foreach ($l in (Read-Section $onglet).Lignes) { [void](Get-TextesLigne $l.Element) } } } }   # la recherche en deux fois : plus court
    { if (-not $script:IndexRecherche) { Update-Index } }
)
$script:Etape = 0
$script:SourisVue = $null
$MinuteurPreparation = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(350) }

function Start-Preparation { if ($script:Fluide -and $script:Etape -eq 0) { $MinuteurPreparation.Start() } }

# La souris bouge, une fenêtre est ouverte ou un changement est en cours : ce n'est pas le moment.
function Test-Calme {
    $ou = "$([Windows.Input.Mouse]::GetPosition($Fenetre))"
    $immobile = $ou -eq $script:SourisVue
    $script:SourisVue = $ou
    $immobile -and [Windows.Input.Mouse]::LeftButton -eq 'Released' -and -not ([Windows.Input.Keyboard]::FocusedElement -is [Windows.Controls.TextBox]) -and
    -not $Lectures.Count -and -not $script:Occupe -and -not $script:Essai -and $UI.Fiche.Visibility -ne 'Visible'
}

$MinuteurPreparation.Add_Tick({
        if (-not (Test-Calme)) { return }
        $etape = $Preparations[$script:Etape++]
        if ($script:Etape -ge $Preparations.Count) { $MinuteurPreparation.Stop() }
        try { & $etape } catch { Write-Erreur $_ }   # l'onglet le fera lui-même, et dira ce qui ne va pas
    })
