# Fenêtre de l'application, lancée par "Opti Monor.exe" (code dans le dossier Lanceur).
# Elle tourne sans droits administrateur et ne les demande qu'au moment d'appliquer.
# -Automatique : sans fenêtre, le temps d'appliquer le profil d'un jeu qui vient de s'ouvrir ou de se fermer (Automatique.ps1).
param([switch]$Automatique)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml

$DossierScripts = $PSScriptRoot
$PourTests = $MyInvocation.InvocationName -eq '.' -and -not $DansOptiMonor   # traduit, ce script est chargé avec un point par Opti Monor.exe

# Garde une trace des erreurs imprévues, pour les comprendre même sur un autre PC. Repart de zéro au-delà de 200 Ko.
function Write-Erreur($Erreur) {
    try {
        $dossier = Join-Path $DossierScripts 'Donnees'
        $fichier = Join-Path $dossier 'erreurs.txt'
        [void][IO.Directory]::CreateDirectory($dossier)
        if ((Test-Path -LiteralPath $fichier) -and (Get-Item -LiteralPath $fichier).Length -gt 200KB) { Remove-Item -LiteralPath $fichier }
        $detail = if ($Erreur -is [Management.Automation.ErrorRecord]) { $Erreur } else { $Erreur.ErrorRecord }
        $message = if ($Erreur.Exception) { $Erreur.Exception.Message } else { $Erreur.Message }
        Add-Content -LiteralPath $fichier -Encoding UTF8 -Value "$([datetime]::Now.ToString('dd/MM/yyyy HH:mm:ss', [Globalization.CultureInfo]::InvariantCulture))`r`n$message`r`n$($detail.ScriptStackTrace)`r`n"
    }
    catch { }
}

try {
    # Les parties en C# (dossier Lanceur) sont dans Opti Monor.exe, qui a déjà tout préparé. Sans lui (les tests), elles sont prises dans ce fichier.
    if (-not ('Chargeur' -as [type])) { try { [void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path (Split-Path $PSScriptRoot) 'Opti Monor.exe'))) } catch { } }
    # Un .exe d'avant la 1.6 ne les a pas : une mise à jour coupée au milieu, par exemple. Windows les compile, l'ouverture est juste plus lente.
    if (-not ('Chargeur' -as [type])) {
        $morceaux = 'Langue', 'Chargeur', 'Lecteur', 'Elements', 'Palette', 'Profils', 'Affichage', 'Programmes' | ForEach-Object { Join-Path $PSScriptRoot "Lanceur\$_.cs" }
        Add-Type -Path $morceaux -ReferencedAssemblies (@([Windows.Window], [Windows.Media.Brush], [Windows.Threading.Dispatcher], [Windows.Markup.XamlReader], [Xaml.XamlReader], [psobject] | ForEach-Object { $_.Assembly.Location } | Sort-Object -Unique) + 'System.Core', 'System.Management')
    }
    # ModeJeu.ps1 : pour Read-Etat, les applis ouvertes, les services, les lanceurs et $FichierConfig.
    $ScriptModeJeu = Join-Path (Split-Path $PSScriptRoot) 'ModeJeu.ps1'
    foreach ($fichier in 'Moteur', '..\ModeJeu', 'Fluide', 'Controles', 'Apparence', 'Ecrans', 'Resolutions', 'Souris', 'Profils', 'Vue', 'Modes', 'Effets', 'Nettoyage',
        'MisesAJour', 'CarteGraphique', 'OngletMaj', 'MajTout', 'Materiel', 'Telechargement', 'RevoSetup', 'MajApp', 'Batteries', 'BarreTaches', 'BarreElements',
        'Alimentation', 'Evenements', 'Conseils', 'Applis', 'Confidentialite', 'Demarrage', 'Services', 'Outils', 'Spotify', 'Restauration', 'Peripheriques', 'Accueil', 'Recherche', 'Navigation',
        'Securite', 'Partage', 'Jeux', 'Automatique', 'Fps', 'Adaptation', 'Signaler', 'Liens', 'ChoixLangue', 'Retirer', 'Copie') {
        . ([Chargeur]::Script([IO.Path]::GetFullPath("$PSScriptRoot\$fichier.ps1")))
    }

    if (-not $PourTests -and ($refus = Get-RefusDossier)) {
        if (-not $Automatique) { if ('Ouverture' -as [type]) { [Ouverture]::Finir() }; [void][Windows.MessageBox]::Show($refus, 'Opti Monor', 'OK', 'Warning') }
        exit 1
    }
    $xaml = [Langue]::Xaml([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Interface.xaml')))
    $Fenetre = [Chargeur]::Fenetre()
    if (-not $Fenetre) { $Fenetre = [Windows.Markup.XamlReader]::Parse($xaml) }
}
catch {
    Write-Erreur $_
    if ('Ouverture' -as [type]) { [Ouverture]::Finir() }   # le logo d'ouverture cacherait le message
    if ($Automatique) { exit 1 }   # rien ne doit s'afficher par-dessus le jeu
    [void][Windows.MessageBox]::Show("L'application n'a pas pu démarrer.`n`n$($_.Exception.Message)", 'Opti Monor', 'OK', 'Error')
    if ($PourTests) { throw }
    exit 1
}

$UI = [Elements]::Nommes($Fenetre, $xaml)   # tous les éléments nommés de la fenêtre

$Rangees = [ordered]@{}      # Id -> réglage, contrôles, état lu, état voulu
# Onglet -> page, et ce qu'il faut relire en l'ouvrant
$Pages = [ordered]@{
    OngletRecherche     = @{ Page = 'PageRecherche'; Ouvrir = { Show-PageRecherche } }
    OngletAccueil       = @{ Page = 'PageAccueil'; Ouvrir = { Show-Accueil } }
    OngletReglages      = @{ Page = 'Defilement'; Ouvrir = { Update-Restauration; Show-Securite } }
    OngletConfidentialite = @{ Page = 'PageConfidentialite'; Ouvrir = { Show-Confidentialite } }
    OngletEcrans        = @{ Page = 'PageEcrans'; Ouvrir = { Open-Ecrans } }
    OngletSouris        = @{ Page = 'PageSouris'; Ouvrir = { Open-Souris } }
    OngletProfils       = @{ Page = 'PageProfils'; Ouvrir = { Show-Profils } }
    OngletBatteries     = @{ Page = 'PageBatteries'; Ouvrir = { Show-Batteries } }
    OngletBarreTaches   = @{ Page = 'PageBarreTaches'; Ouvrir = { Show-BarreTaches } }
    OngletAlimentation  = @{ Page = 'PageAlimentation'; Ouvrir = { Open-Alimentation } }
    OngletApplis        = @{ Page = 'PageApplis'; Ouvrir = { Show-Applis } }
    OngletOutils        = @{ Page = 'PageOutils'; Ouvrir = { Show-Outils } }
    OngletMaj           = @{ Page = 'PageMaj'; Ouvrir = { Show-Maj } }
    OngletPeripheriques = @{ Page = 'PagePeripheriques'; Ouvrir = { Show-Peripheriques } }
    OngletMateriel      = @{ Page = 'PageMateriel'; Ouvrir = { Show-Materiel } }
    OngletFps           = @{ Page = 'PageFps'; Ouvrir = { Update-Fps } }
    OngletNettoyage     = @{ Page = 'PageNettoyage'; Ouvrir = { Show-Revo; Show-TailleTemp } }
    OngletEvenements    = @{ Page = 'PageEvenements'; Ouvrir = { Show-Evenements } }
    OngletConseils      = @{ Page = 'PageConseils'; Ouvrir = { Show-Conseils } }
    OngletApplication   = @{ Page = 'PageApplication'; Ouvrir = { Show-Application } }
}
$ListesReglages = @{ OngletReglages = 'Liste'; OngletConfidentialite = 'ListeConfidentialite' }   # où vont les groupes de Reglages.psd1
$OngletsRelus = 'OngletApplis', 'OngletConfidentialite', 'OngletMateriel', 'OngletMaj', 'OngletPeripheriques'   # relus à chaque retour sur la fenêtre
$script:Occupe = $false
$script:Affichage = $false
$script:Tache = $null

function Switch-Onglet {
    $ouverte = $Pages.Keys | Where-Object { $UI[$_].IsChecked } | Select-Object -First 1
    if (-not $ouverte) { return }   # entre deux onglets
    foreach ($nom in $Pages.Keys) { $UI[$Pages[$nom].Page].Visibility = if ($nom -eq $ouverte) { 'Visible' } else { 'Collapsed' } }
    $UI.Fiche.Visibility = 'Collapsed'
    if (-not $script:Essai -and -not $script:Occupe) { Set-Statut '' }
    if ($ouverte -ne 'OngletApplis') { Stop-Direct }
    Add-Visite $ouverte
    Reset-Recherche $ouverte
    Update-Pied
    Start-Onglet $ouverte
}

# --------------------------------------------------------------- Rangées ------

function Add-Rangees {
    $contenu = Get-Catalogue
    foreach ($groupe in $contenu.Groupes) {
        $lignes = [Windows.Controls.StackPanel]@{ Style = $Fenetre.FindResource('Liste') }
        $liste = $UI[$ListesReglages[$(if ($groupe.Onglet) { $groupe.Onglet } else { 'OngletReglages' })]]
        [void]$liste.Children.Add([Windows.Controls.TextBlock]@{ Text = $groupe.Nom; Style = $Fenetre.FindResource('TitreBloc') })
        [void]$liste.Children.Add([Windows.Controls.Border]@{ Child = $lignes; Style = $Fenetre.FindResource('Bloc') })
        foreach ($id in $groupe.Lignes) { [void]$lignes.Children.Add((New-LigneSecurite $id).Bloc) }
        foreach ($r in $groupe.Reglages) {
            $c = New-Rangee $r.Nom $r.Description $r.Id { param($id) Invoke-Bascule $id }
            $c.Reglage = $r
            $Rangees[$r.Id] = $c
            [void]$lignes.Children.Add($c.Bloc)
        }
    }
    Update-ConseilsPc
}

function Invoke-Bascule([string]$Id) {
    $c = $Rangees[$Id]
    # En partie, inconnu, ou pas dans le profil affiché : le premier clic propose d'activer. Dans Confidentialité, de couper.
    $voulu = if ((Get-DepartRangee $c) -notin 'Active', 'Desactive' -and -not $c.Voulu) { if ($c.Reglage.Onglet -eq 'OngletConfidentialite') { 'Desactive' } else { 'Active' } } elseif ($c.Bascule.IsChecked) { 'Active' } else { 'Desactive' }
    Set-Voulu $c $voulu
    if ($c.Voulu -eq 'Active') { Read-FonctionsReglage $c.Reglage }
    Set-Statut ''
    Update-Pied
}

# $Voulu : Active, Desactive, Retire (l'enlever du profil affiché), ou rien.
function Set-Voulu($Rangee, $Voulu) {
    $Rangee.Voulu = if ($Voulu -eq (Get-DepartRangee $Rangee) -or -not (Test-RangeeLibre $Rangee)) { $null } else { $Voulu }
    Update-Rangee $Rangee
}

function Update-Rangee($c) {
    $autre = $c.Reglage -and -not (Test-VueActive)   # un autre profil que celui du PC est affiché
    $depart = Get-DepartRangee $c
    $affiche = if ($c.Voulu) { $c.Voulu } else { $depart }
    $script:Affichage = $true   # changement fait par le programme, pas par un clic
    $c.Bascule.IsChecked = switch ($affiche) { 'Active' { $true } { $_ -in 'Desactive', 'Absent' } { $false } default { $null } }
    $script:Affichage = $false
    $c.Bascule.IsEnabled = Test-RangeeLibre $c
    $c.Bascule.SetResourceReference([Windows.Controls.Control]::ForegroundProperty, $(if ($depart) { 'Alerte' } else { 'Discret' }))   # au milieu : à vérifier, ou seulement pas dans ce profil
    $c.Marque.Visibility = if ($c.Voulu) { 'Visible' } else { 'Hidden' }

    $texte = switch ($depart) {
        'Active' { 'Activé' }
        'Desactive' { 'Désactivé' }
        'Partiel' { 'Activé en partie' }
        'Inconnu' { 'État inconnu' }
        'Absent' { 'Absent de ce PC' }
        'Verrouille' { if ($c.Reglage.Defender) { 'Protégé par Windows' } else { 'Géré par ton organisation' } }
    }
    $couleur = if ($c.Lu -in 'Partiel', 'Inconnu') { 'Alerte' } else { 'Texte' }
    if ($c.Attente) { $texte = 'Redémarre le PC pour finir'; $couleur = 'Alerte' }
    if ($autre) {
        $couleur = if ($depart) { 'Texte' } else { 'Discret' }
        if (-not $depart) { $texte = 'Pas dans ce profil' } elseif (-not (Test-ReglageProfil $c.Reglage)) { $texte = "$texte, pour tout le PC"; $couleur = 'Discret' }
    }
    if ($c.Voulu) { $texte = switch ($c.Voulu) { 'Active' { 'Sera activé' } 'Retire' { 'Sera retiré du profil' } default { 'Sera désactivé' } }; $couleur = 'Accent' }
    Set-Texte $c.Etat $texte
    $c.Etat.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $couleur)
    $c.Conseil.Visibility = if ($c.Conseil.Text -and -not $autre) { 'Visible' } else { 'Collapsed' }

    # Le lien pour l'enlever du profil n'est créé que la première fois qu'il sert.
    $retirable = $autre -and $depart -and $c.Voulu -ne 'Retire' -and (Test-ReglageProfil $c.Reglage)
    if ($retirable -and -not $c.Retirer) {
        $c.Retirer = [Windows.Controls.Button]@{ Content = 'Retirer de ce profil'; Tag = $c.Reglage.Id; Style = $Fenetre.FindResource('Lien'); HorizontalAlignment = 'Right' }
        $c.Retirer.Add_Click({ param($source) Set-Voulu $Rangees[$source.Tag] 'Retire'; Update-Pied })
        [void]$c.Etat.Parent.Children.Add($c.Retirer)
    }
    if ($c.Retirer) { $c.Retirer.Visibility = if ($retirable) { 'Visible' } else { 'Collapsed' } }
}

# Relit l'état réel du PC. Les choix pas encore appliqués sont gardés.
function Update-Etats {
    $suivi = Read-Suivi
    foreach ($c in $Rangees.Values) {
        $attente = $suivi.Redemarrage[$c.Reglage.Id]
        # Un morceau de Windows en panne ne doit pas empêcher l'application de s'ouvrir.
        $c.Attente = try { [bool]($attente -and (Test-MemeDemarrage $attente.Demarrage)) } catch { Write-Erreur $_; $false }
        $c.Lu = try { Get-EtatReglage $c.Reglage $suivi } catch { Write-Erreur $_; 'Inconnu' }
        if ($c.Attente -and $attente.Voulu -ne 'Origine') { $c.Lu = $attente.Voulu }
        Set-Voulu $c $c.Voulu
    }
    $script:NombreOrigine = $suivi.Origine.Count
    Update-Pied
}

# ------------------------------------------------------------ Pied et mode ------

# $Changements : ce qui vient de changer, à proposer pour un profil (voir Profils.ps1).
function Set-Statut([string]$Texte, $Changements) {
    $script:Changements = @($Changements | Where-Object { $_ })
    $UI.Statut.Text = [Langue]::Lire($Texte)
    $UI.SauverPied.Visibility = if ($script:Changements) { 'Visible' } else { 'Collapsed' }
    Update-Bandeau
}

# Le bandeau du bas n'apparaît que s'il a quelque chose à dire ou à proposer. Un message passe avant ce qui attend (Vue.ps1).
function Update-Bandeau {
    Set-Texte $UI.TexteAttente $(if (-not $UI.Statut.Text -and -not $script:Occupe) { $script:TexteVue })
    $UI.Statut.Visibility = if ($UI.TexteAttente.Text) { 'Collapsed' } else { 'Visible' }
    $UI.Pied.Visibility = if ($UI.Statut.Text -or $UI.TexteAttente.Text -or $script:Occupe -or 'Visible' -in $UI.ChoixReglages.Visibility, $UI.ChoixEssai.Visibility, $UI.ChoixAutreVue.Visibility) { 'Visible' } else { 'Collapsed' }
}

function Update-Pied {
    $libre = -not $script:Occupe -and -not $script:Essai
    foreach ($nom in 'ModeBureau', 'ModeJeu', 'BoutonConseil', 'BoutonTout', 'Liste') { $UI[$nom].IsEnabled = $libre }
    $UI.LienDernier.IsEnabled = Test-Path -LiteralPath $FichierDernier
    Update-PiedVue
    $UI.BoutonOrigine.IsEnabled = $script:NombreOrigine -and $libre
    foreach ($nom in 'BoutonTout', 'BoutonOrigine') { $UI[$nom].Visibility = if (Test-VueActive) { 'Visible' } else { 'Collapsed' } }   # ils valent pour le PC, pas pour un profil
    Update-PiedEcrans
    Update-PiedSouris
    Update-PiedProfils
    Update-PiedNettoyage
    Update-PiedMaj
    Update-PiedBatteries
    Update-PiedAlimentation
    Update-PiedApplis
    Update-PiedConfidentialite
    Update-PiedPeripheriques
    Update-PiedServices
    Update-PiedAdaptation
    Update-PiedAccueil
    Update-PiedFps
    Update-Bandeau
}

function Update-Mode {
    $etat = try { Read-Etat } catch { $null }
    $script:EnJeu = [bool]($etat -and $etat.MemeDemarrage)
    Set-Accent

    $script:AppliARouvrir = $etat -and -not $etat.MemeDemarrage -and $etat.Applis.Count
    if ($script:EnJeu) {
        $UI.TexteJeu.Text = "$($etat.Services.Count) services en pause, $($etat.Applis.Count) applis à rouvrir ensuite."
        $UI.TexteBureau.Text = 'Rouvre tes applis et relance les services.'
    }
    else {
        $UI.TexteJeu.Text = 'Ferme les applis que tu choisis et met en pause les services inutiles en jeu.'
        $partie = Read-Partie
        $UI.TexteBureau.Text = if ($partie) { Format-Partie $partie } elseif ($script:AppliARouvrir) { 'Le PC a redémarré pendant le mode Jeu : tes applis sont encore à rouvrir.' } elseif (Test-Avant) { 'Des réglages du profil Jeu sont encore en place.' } else { 'Tes applis et tes services tournent normalement.' }
    }
    Update-SuiviVue
    Update-CartesModes
}

# ------------------------------------------------------------------ Tâches ------

# Start-Process prend les [crochets] d'un dossier pour un motif : il lui faut un chemin protégé, et un fichier de sortie déjà créé.
function New-Sortie([string]$Fichier) { [IO.File]::WriteAllText($Fichier, ''); [WildcardPattern]::Escape($Fichier) }

# Lance PowerShell sans figer la fenêtre, puis exécute $Ensuite avec le processus terminé.
function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) {
    $options = @{ FilePath = 'powershell.exe'; PassThru = $true; WindowStyle = 'Hidden'; ArgumentList = "-NoProfile -ExecutionPolicy Bypass $Arguments" }
    try {
        if ($Sortie) { $options.RedirectStandardOutput = New-Sortie $Sortie }
        $processus = if ($Admin) { Set-Statut 'Windows te demande l''autorisation...'; Start-Autorise $options } else { Start-Process @options }
    }
    catch { Set-Statut $(if ($Admin) { 'Autorisation administrateur refusée : rien n''a été changé.' } else { "Rien n'a été changé : $($_.Exception.GetBaseException().Message)" }); return $false }

    try { [void]$processus.Handle } catch { }   # garde l'accès au processus après sa fin
    $script:Occupe = $true
    $UI.Progression.Visibility = 'Visible'
    Set-Statut $Message
    Update-Pied

    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(300) }
    $script:Tache = @{ Processus = $processus; Ensuite = $Ensuite; Minuteur = $minuteur }
    $minuteur.Add_Tick({
            if (-not $script:Tache.Processus.HasExited) { return }
            $script:Tache.Minuteur.Stop()
            $script:Occupe = $false
            $UI.Progression.Visibility = 'Collapsed'
            Set-Statut ''
            try { & $script:Tache.Ensuite $script:Tache.Processus } catch { Write-Erreur $_; Set-Statut "Erreur : $($_.Exception.Message)" }
            Update-Mode
            Update-Pied
        })
    $minuteur.Start()
    $true
}

# Lance un de nos scripts à part, sans rien bloquer dans la fenêtre. $Ensuite reçoit $true s'il s'est bien terminé.
# Lit quelque chose sans figer la fenêtre : $Script tourne à part, dans ce même programme. $Ensuite reçoit ce qu'il a trouvé, puis $Suivi.
function Start-Lecture([scriptblock]$Script, $Argument, [scriptblock]$Ensuite, $Suivi) {
    $travail = [PowerShell]::Create().AddScript($Script.ToString()).AddArgument($Argument)
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(50); Tag = @{ Travail = $travail; Attente = $travail.BeginInvoke(); Ensuite = $Ensuite; Suivi = $Suivi } }
    $minuteur.Add_Tick({ param($source)
            $l = $source.Tag
            if (-not $l.Attente.IsCompleted) { return }
            $source.Stop()
            $trouve = try { @($l.Travail.EndInvoke($l.Attente)) } catch { Write-Erreur $_; return } finally { $l.Travail.Dispose() }
            & $l.Ensuite $trouve $l.Suivi
        })
    $minuteur.Start()
}

function Start-Fond([string]$Script, [string]$Arguments, [scriptblock]$Ensuite, [int]$Secondes) {
    New-DossierDonnees
    $processus = Start-Process -FilePath powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$(Join-Path $PSScriptRoot $Script)`" $Arguments" -WindowStyle Hidden -PassThru
    try { [void]$processus.Handle } catch { }   # garde l'accès au processus après sa fin
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(300); Tag = @{ Processus = $processus; Ensuite = $Ensuite; Fin = [datetime]::Now.AddSeconds($Secondes) } }
    $minuteur.Add_Tick({ param($source)
            $f = $source.Tag
            if (-not $f.Processus.HasExited) { if ([datetime]::Now -lt $f.Fin) { return }; try { $f.Processus.Kill() } catch { } }
            $source.Stop()
            & $f.Ensuite ($f.Processus.HasExited -and $f.Processus.ExitCode -eq 0)
        })
    $minuteur.Start()
    $minuteur
}

function Read-Sortie([string]$Fichier) {
    # Le PowerShell qui l'a écrit vient de se fermer : Windows peut le tenir encore un instant.
    $lecteur = [IO.StreamReader]::new([IO.File]::Open($Fichier, 'Open', 'Read', 'ReadWrite, Delete'), [Text.Encoding]::UTF8)
    try { while ($null -ne ($ligne = $lecteur.ReadLine())) { $ligne } } finally { $lecteur.Dispose() }
}

function Get-FichierSortie { New-DossierDonnees; Join-Path $Donnees 'sortie.txt' }

# --------------------------------------------------------------- Réglages ------

function Show-Resultats($Resultats) {
    foreach ($r in $Resultats) { if ($r.Ok -and $Rangees[$r.Id]) { $Rangees[$r.Id].Voulu = $null } }
    Reset-DefenderCache   # un changement administrateur a pu couper ou rallumer Defender : relire l'état réel
    Update-Etats
    $attente = @($Rangees.Values | Where-Object { $_.Attente } | ForEach-Object { $_.Reglage.Nom })
    $faits = @($Resultats | Where-Object { $_.Ok }).Count
    $effets = @(Compare-Effets $script:EffetsPrevus $Resultats)
    $texte = if ($faits -gt 1) { "$faits changements appliqués." } elseif ($faits) { '1 changement appliqué.' } elseif (Get-Bouges $effets) { 'Appliqué en partie.' } else { 'Aucun changement appliqué.' }
    if ($attente) { $texte += " Redémarre le PC pour finir : $($attente -join ', ')." }
    Set-Statut $texte

    # Ces réglages peuvent aussi suivre un profil : celui du mode en cours d'un clic, ou un autre.
    $profil = Get-ProfilChoisi (Get-ModeActuel)
    $changements = @($Resultats | Where-Object { $_.Ok -and $Rangees[$_.Id] -and (Test-ReglageProfil $Rangees[$_.Id].Reglage) -and $Rangees[$_.Id].Lu -in 'Active', 'Desactive' } | ForEach-Object { @{ Partie = 'Reglage'; Id = $_.Id; Valeur = $Rangees[$_.Id].Lu } })
    $script:AGarder = @($changements | Where-Object { -not $profil.Reglages.Inclus -or $profil.Reglages.Etats[$_.Id] -ne $_.Valeur })
    $lignes = @(foreach ($r in $Resultats) {
            $c = $Rangees[$r.Id]
            $nom = if ($c) { $c.Reglage.Nom } else { $r.Nom }
            if ($r.Ok -and $c) { @{ Nom = $nom; Avant = Format-EtatReglage $script:AvantReglages[$r.Id]; Apres = Format-EtatReglage $c.Lu; Souci = $(if ($r.Message) { $r.Message } elseif ($c.Attente) { 'Au prochain redémarrage.' }) } }
            else { @{ Nom = $nom; Souci = $r.Message } }
        })
    Show-Fiche @{
        Titre = 'Réglages appliqués'; Texte = $texte
        Lignes = $lignes
        Onglets = @(Get-OngletsReglages $lignes $effets)
        Autre = $(if ($script:AGarder) { "Garder aussi dans « $($profil.Nom) »" })
        ActionAutre = { $profil = Get-ProfilChoisi (Get-ModeActuel); Add-AuProfil $profil $script:AGarder; Set-Statut "Enregistré dans le profil « $($profil.Nom) »." }
        Sauver = $changements
        Garde  = $(if (-not $script:AGarder) { $profil.Id })   # il les avait déjà tous
    }
}

# $Demandes : liste de @{ Id; Voulu }. $Fin reçoit les résultats à la place du compte rendu habituel.
function Start-Changements($Demandes, [scriptblock]$Fin) {
    $script:FinChangements = $Fin
    $script:AvantReglages = @{}
    foreach ($d in $Demandes) { $script:AvantReglages[$d.Id] = $Rangees[$d.Id].Lu }
    $script:EffetsPrevus = @(Get-Effets $Demandes)   # l'état d'avant, à comparer une fois le travail fait
    $directs = @($Demandes | Where-Object { -not $Rangees[$_.Id].Reglage.Admin })
    $admin = @($Demandes | Where-Object { $Rangees[$_.Id].Reglage.Admin })
    $script:Resultats = @(if ($directs) { Invoke-Changements $directs })
    if (-not $admin) { return Complete-Changements }
    $script:RefusAdmin = @($admin | ForEach-Object { [pscustomobject]@{ Id = $_.Id; Nom = $Rangees[$_.Id].Reglage.Nom; Voulu = $_.Voulu; Ok = $false; Message = 'autorisation administrateur refusée ou sans réponse' } })

    if (Test-Path -LiteralPath $FichierResultat) { Remove-Item -LiteralPath $FichierResultat -Force }
    $arguments = "-File `"$(Join-Path $PSScriptRoot 'Moteur.ps1')`" -Sid $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)"
    foreach ($paire in @{ Active = 'Activer'; Desactive = 'Desactiver'; Origine = 'Retablir' }.GetEnumerator()) {
        $ids = @($admin | Where-Object { $_.Voulu -eq $paire.Key } | ForEach-Object { $_.Id })
        if ($ids) { $arguments += " -$($paire.Value) `"$($ids -join ',')`"" }
    }
    $lance = Start-Tache -Admin 'Application des réglages. La virtualisation peut prendre quelques minutes.' $arguments {
        param($p)
        if (-not (Test-Path -LiteralPath $FichierResultat)) {
            if ($script:FinChangements) { $script:Resultats += $script:RefusAdmin; return Complete-Changements }
            Update-Etats; return Set-Statut 'Les réglages administrateur n''ont pas répondu. Réessaie.'
        }
        # Parenthèses : ConvertFrom-Json envoie le tableau d'un bloc, sinon il compte pour un seul élément.
        $script:Resultats += @((Get-Content -LiteralPath $FichierResultat -Raw -Encoding UTF8 | ConvertFrom-Json) | ForEach-Object { Read-Traduit $_ })
        Complete-Changements
    }
    if (-not $lance -and $Fin) { $script:Resultats += $script:RefusAdmin; return Complete-Changements }
    if (-not $lance -and $directs) {
        Show-Resultats $script:Resultats
        Set-Statut "Autorisation administrateur refusée : seuls $($directs.Count) réglages sans droits administrateur ont été appliqués."
    }
}

function Complete-Changements {
    if (-not $script:FinChangements) { return Show-Resultats $script:Resultats }
    foreach ($r in $script:Resultats) { if ($r.Ok -and $Rangees[$r.Id]) { $Rangees[$r.Id].Voulu = $null } }
    Reset-DefenderCache
    Update-Etats
    & $script:FinChangements $script:Resultats
}

function Confirm-Choix([string]$Texte) { [Windows.MessageBox]::Show($Fenetre, $Texte, 'Opti Monor', 'OKCancel', 'Warning', 'Cancel') -eq 'OK' }

function Invoke-Origine {
    $origine = (Read-Suivi).Origine
    $demandes = @($Rangees.Keys | Where-Object { $origine[$_] } | ForEach-Object { @{ Id = $_; Voulu = 'Origine' } })
    if (-not $demandes) { return }
    $noms = $demandes | ForEach-Object { "- $($Rangees[$_.Id].Reglage.Nom)" }
    if (-not (Confirm-Choix "Ces réglages vont revenir à l'état d'avant l'application :`n`n$($noms -join "`n")`n`nContinuer ?")) { return }
    foreach ($c in $Rangees.Values) { $c.Voulu = $null }
    Start-Changements $demandes
}

# -------------------------------------------------------------- Branchement ------

foreach ($nom in 'ModeJeu', 'PetitJeu') { $UI[$nom].Add_Click({ Show-Passage Jeu }) }
foreach ($nom in 'ModeBureau', 'PetitBureau') { $UI[$nom].Add_Click({ Show-Passage Bureau }) }
$UI.LienListe.Add_Click({ Start-Process notepad.exe -ArgumentList "`"$FichierConfig`"" })
$UI.LienDernier.Add_Click({ Show-Dernier })
$UI.LienLanceurs.Add_Click({ Show-Lanceurs })
$UI.BoutonConseil.Add_Click({
        foreach ($c in $Rangees.Values) { if ($c.Reglage.Onglet -ne 'OngletReglages') { continue }; $etat = (Get-ConseilPc $c.Reglage).Etat; if ($etat) { Set-Voulu $c $etat } }
        Update-Pied
        Set-Statut $(if (@($Rangees.Values | Where-Object { $_.Voulu })) { 'Vérifie les lignes marquées, puis applique.' } elseif (Test-VueActive) { 'Tes réglages suivent déjà les conseils.' } else { 'Ce profil suit déjà les conseils.' })
    })
$UI.BoutonTout.Add_Click({
        foreach ($c in $Rangees.Values) { if ($c.Reglage.Onglet -eq 'OngletReglages' -and -not $c.Reglage.SurDemande -and $c.Lu -ne 'Inconnu') { Set-Voulu $c 'Active' } }
        Update-Pied
        Set-Statut 'Vérifie les lignes marquées, puis applique. La virtualisation s''active à part.'
    })
$UI.BoutonAnnuler.Add_Click({
        if ($UI.OngletPeripheriques.IsChecked) { foreach ($c in $LignesPeripheriques.Values) { Set-Voulu $c $null }; Update-Pied } elseif (Test-VueServices) { Clear-ServicesVoulus } else { Clear-EnAttente; Update-Vue }
        Set-Statut ''
    })
$UI.BoutonAppliquer.Add_Click({
        if ($UI.OngletPeripheriques.IsChecked) { Invoke-AppliquerPeripheriques }
        elseif (Test-VueServices) { Invoke-AppliquerServices }
        elseif (@(Get-ChangementsAttente)) { Invoke-Parametres }
        else { Start-Profil (Get-ProfilActif) '' }   # le profil actif, changé dans l'onglet Profils
    })
$UI.BoutonOrigine.Add_Click({ Invoke-Origine })
foreach ($nom in $Pages.Keys) { $UI[$nom].Add_Checked({ Switch-Onglet }) }
$script:AutrePc = if (-not $PourTests) { try { Test-AutrePc } catch { Write-Erreur $_ } }   # avant de relire quoi que ce soit
Connect-Ecrans
Connect-Souris
Connect-Profils
Connect-Vue
Connect-Apparence
if ($script:AutrePc) { Switch-Avant }
Connect-Nettoyage
Connect-Maj
Connect-Materiel
Connect-SetupRevo
Connect-MajApp
Connect-Batteries
Connect-Evenements
Connect-Conseils
Connect-Applis
Connect-Confidentialite
Connect-Outils
Connect-Peripheriques
Connect-Services
Connect-Accueil
Connect-Recherche
Connect-Navigation
Connect-Fiche
Connect-Sauver
Connect-Partage
Connect-Automatique
Connect-Fps
Connect-Adaptation
Connect-Application
Connect-Liens
Connect-ChoixLangue
Connect-Retirer
Connect-Copie
$Fenetre.Add_Activated({
        if ($script:Occupe) { return }
        if (-not $PourTests) { Sync-AutrePc }
        Update-Mode; Update-Pied
        if ($script:EtatSouris -eq 'Prete' -and $UI.OngletSouris.IsChecked) { Open-Souris }   # changée entre-temps dans G HUB ou par l'icône à côté de l'horloge
        # Un appareil branché, un réglage changé dans AMD Software, un logiciel installé ou fermé... Le clic qui ramène la fenêtre passe avant.
        $relire = $OngletsRelus | Where-Object { $UI[$_].IsChecked } | Select-Object -First 1
        if ($relire) { Start-Onglet $relire }
    })
$Fenetre.Add_Closing({ param($source, $e)
        if ($script:Occupe) { $e.Cancel = $true; Set-Statut 'Encore un instant : un changement est en cours.' }
        elseif (-not $script:Essai -and -not (Confirm-Attente 'de fermer' { $Fenetre.Close() })) { $e.Cancel = $true }
        else { Close-Ecrans; Stop-Direct; Stop-Mesure }
    })
# Une erreur dans un clic s'affiche au lieu de fermer la fenêtre.
$Fenetre.Dispatcher.Add_UnhandledException({ param($source, $e) $e.Handled = $true; Write-Erreur $e.Exception; Set-Statut "Erreur : $($e.Exception.Message)" })

# Petits écrans, ou textes agrandis dans Windows : la fenêtre doit pouvoir devenir plus petite que son minimum habituel.
foreach ($sens in 'Height', 'Width') { foreach ($taille in "Min$sens", $sens) { $Fenetre.$taille = [math]::Min($Fenetre.$taille, [Windows.SystemParameters]::WorkArea.$sens) } }
if ($version = Get-VersionOptiMonor) { $UI.TexteVersion.Text = "Version $version" }
$FichierLogo = Join-Path $PSScriptRoot 'Lanceur\Logo.png'
if ([IO.File]::Exists($FichierLogo)) { $UI.Logo.Source = [Chargeur]::Logo($FichierLogo) }
# Jusque-là, Windows montre celle de Opti Monor.exe : la même.
function Show-Icone { try { $Fenetre.Icon = [Windows.Media.Imaging.BitmapFrame]::Create([Uri](Join-Path $DossierScripts 'Lanceur\Logo.ico')) } catch { } }

Add-Rangees
Connect-Securite
Update-Mode
Update-Etats
Update-Profils
if ($Automatique) { return Start-SansFenetre }
Switch-Onglet
if (-not $PourTests) {
    $Fenetre.Add_ContentRendered({
            $script:Fluide = $true
            Start-Fondu
            Show-MajFaite; Show-AutrePc; Show-Abimes
            [void]$Fenetre.Dispatcher.BeginInvoke([Windows.Threading.DispatcherPriority]::Background, [Action] { Read-Accueil })
            $MinuteurOuverture.Start()
        })
    # Le reste attend la fin du fondu, pour ne pas le saccader.
    $MinuteurOuverture = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(320) }
    $MinuteurOuverture.Add_Tick({ $MinuteurOuverture.Stop(); Unlock-Programmes; Resume-Nettoyage; Resume-Spotify; Show-Icone; Start-RechercheAuto; Repair-Demarrage; Start-Veille; Start-Ecoute; Start-Adaptation })
}

if ($PourTests) { return }
[void]$Fenetre.ShowDialog()
