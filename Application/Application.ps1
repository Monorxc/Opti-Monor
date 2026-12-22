# Fenêtre de l'application, lancée par "Opti Monor.exe" (code dans le dossier Lanceur).
# Elle tourne sans droits administrateur et ne les demande qu'au moment d'appliquer.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml

# Garde une trace des erreurs imprévues, pour les comprendre même sur un autre PC. Repart de zéro au-delà de 200 Ko.
function Write-Erreur($Erreur) {
    try {
        $dossier = Join-Path $PSScriptRoot 'Donnees'
        $fichier = Join-Path $dossier 'erreurs.txt'
        [void][IO.Directory]::CreateDirectory($dossier)
        if ((Test-Path -LiteralPath $fichier) -and (Get-Item -LiteralPath $fichier).Length -gt 200KB) { Remove-Item -LiteralPath $fichier }
        $detail = if ($Erreur -is [Management.Automation.ErrorRecord]) { $Erreur } else { $Erreur.ErrorRecord }
        $message = if ($Erreur.Exception) { $Erreur.Exception.Message } else { $Erreur.Message }
        Add-Content -LiteralPath $fichier -Encoding UTF8 -Value "$(Get-Date -Format 'dd/MM/yyyy HH:mm:ss')`r`n$message`r`n$($detail.ScriptStackTrace)`r`n"
    }
    catch { }
}

try {
    . (Join-Path $PSScriptRoot 'Moteur.ps1')
    $ScriptModeJeu = Join-Path (Split-Path $PSScriptRoot) 'ModeJeu.ps1'
    . $ScriptModeJeu   # pour Read-Etat, les applis ouvertes, les services, les lanceurs et $FichierConfig
    . (Join-Path $PSScriptRoot 'Controles.ps1')
    . (Join-Path $PSScriptRoot 'Ecrans.ps1')
    . (Join-Path $PSScriptRoot 'Souris.ps1')
    . (Join-Path $PSScriptRoot 'Profils.ps1')
    . (Join-Path $PSScriptRoot 'Modes.ps1')
    . (Join-Path $PSScriptRoot 'Nettoyage.ps1')
    . (Join-Path $PSScriptRoot 'MisesAJour.ps1')
    . (Join-Path $PSScriptRoot 'CarteGraphique.ps1')
    . (Join-Path $PSScriptRoot 'Materiel.ps1')
    . (Join-Path $PSScriptRoot 'RevoSetup.ps1')
    . (Join-Path $PSScriptRoot 'Batteries.ps1')
    . (Join-Path $PSScriptRoot 'Alimentation.ps1')
    . (Join-Path $PSScriptRoot 'Evenements.ps1')
    . (Join-Path $PSScriptRoot 'Conseils.ps1')
    . (Join-Path $PSScriptRoot 'Applis.ps1')
    . (Join-Path $PSScriptRoot 'Demarrage.ps1')
    . (Join-Path $PSScriptRoot 'Outils.ps1')
    . (Join-Path $PSScriptRoot 'Restauration.ps1')
    . (Join-Path $PSScriptRoot 'Peripheriques.ps1')
    . (Join-Path $PSScriptRoot 'Accueil.ps1')

    Add-Type -Namespace OptiMonor -Name Barre -MemberDefinition '[DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int t);'

    $xaml = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'Interface.xaml'))
    $Fenetre = [Windows.Markup.XamlReader]::Parse($xaml)
}
catch {
    Write-Erreur $_
    [void][Windows.MessageBox]::Show("L'application n'a pas pu démarrer.`n`n$($_.Exception.Message)", 'Opti Monor', 'OK', 'Error')
    if ($MyInvocation.InvocationName -eq '.') { throw }
    exit 1
}

# Tous les éléments nommés de la fenêtre. Ceux qui sont à l'intérieur des styles n'en font pas partie : FindName les ignore.
$UI = @{}
foreach ($m in [regex]::Matches($xaml, 'x:Name="(\w+)"')) { $element = $Fenetre.FindName($m.Groups[1].Value); if ($element) { $UI[$m.Groups[1].Value] = $element } }
# Le style « Bloc » cache les listes vides en regardant leur hauteur. Posé avant que la liste existe, il ne la voit pas : on le repose.
foreach ($e in $UI.Values) { if ($e -is [Windows.Controls.Panel] -and $e.Parent -is [Windows.Controls.Border] -and $e.Parent.Style -eq $Fenetre.FindResource('Bloc')) { $e.Parent.Style = $null; $e.Parent.Style = $Fenetre.FindResource('Bloc') } }

$Couleurs = @{ Bureau = '#6FB1EA'; Jeu = '#FF8A5B' }
$Rangees = [ordered]@{}      # Id -> réglage, contrôles, état lu, état voulu
# Onglet -> page, et ce qu'il faut relire en l'ouvrant
$Pages = [ordered]@{
    OngletAccueil       = @{ Page = 'PageAccueil'; Ouvrir = { Show-Accueil } }
    OngletReglages      = @{ Page = 'Defilement'; Ouvrir = { Update-Restauration } }
    OngletEcrans        = @{ Page = 'PageEcrans'; Ouvrir = { Show-Ecrans } }
    OngletSouris        = @{ Page = 'PageSouris'; Ouvrir = { Update-Souris } }
    OngletProfils       = @{ Page = 'PageProfils'; Ouvrir = { Show-Profils } }
    OngletBatteries     = @{ Page = 'PageBatteries'; Ouvrir = { Show-Batteries } }
    OngletAlimentation  = @{ Page = 'PageAlimentation'; Ouvrir = { Show-Alimentation } }
    OngletApplis        = @{ Page = 'PageApplis'; Ouvrir = { Show-Applis } }
    OngletOutils        = @{ Page = 'PageOutils'; Ouvrir = { Show-Outils } }
    OngletPeripheriques = @{ Page = 'PagePeripheriques'; Ouvrir = { Show-Peripheriques } }
    OngletMateriel      = @{ Page = 'PageMateriel'; Ouvrir = { Show-Materiel } }
    OngletNettoyage     = @{ Page = 'PageNettoyage'; Ouvrir = { Show-Revo } }
    OngletEvenements    = @{ Page = 'PageEvenements'; Ouvrir = { Show-Evenements } }
    OngletConseils      = @{ Page = 'PageConseils'; Ouvrir = { Show-Conseils } }
}
$script:Occupe = $false
$script:Affichage = $false
$script:Tache = $null

function New-Pinceau([string]$Couleur) { [Windows.Media.BrushConverter]::new().ConvertFromString($Couleur) }

function Switch-Onglet {
    $ouverte = $Pages.Keys | Where-Object { $UI[$_].IsChecked } | Select-Object -First 1
    if (-not $ouverte) { return }   # entre deux onglets
    foreach ($nom in $Pages.Keys) { $UI[$Pages[$nom].Page].Visibility = if ($nom -eq $ouverte) { 'Visible' } else { 'Collapsed' } }
    $UI.Fiche.Visibility = 'Collapsed'
    if (-not $script:Essai -and -not $script:Occupe) { Set-Statut '' }
    if ($ouverte -ne 'OngletApplis') { Stop-Direct }
    if ($Pages[$ouverte].Ouvrir) { & $Pages[$ouverte].Ouvrir }
    Update-Pied
}

# --------------------------------------------------------------- Rangées ------

function Add-Rangees {
    $contenu = Get-Catalogue
    foreach ($groupe in $contenu.Groupes) {
        $lignes = [Windows.Controls.StackPanel]@{ Margin = '0,-1,0,0' }   # le trait de la première ligne se cache sous le bord du bloc
        [void]$UI.Liste.Children.Add([Windows.Controls.TextBlock]@{ Text = $groupe.Nom; Style = $Fenetre.FindResource('TitreBloc') })
        [void]$UI.Liste.Children.Add([Windows.Controls.Border]@{ Child = $lignes; Style = $Fenetre.FindResource('Bloc') })
        foreach ($r in $groupe.Reglages) {
            $c = New-Rangee $r.Nom $r.Description $r.Id { param($id) Invoke-Bascule $id }
            $c.Reglage = $r
            Set-Texte $c.Conseil $(switch ($r.Conseil) { 'Active' { 'Conseillé : activé' } 'Desactive' { 'Conseillé : désactivé' } default { 'Selon ton usage' } })
            $Rangees[$r.Id] = $c
            [void]$lignes.Children.Add($c.Bloc)
        }
    }
}

function Invoke-Bascule([string]$Id) {
    $c = $Rangees[$Id]
    # En partie ou inconnu : le premier clic propose d'activer.
    $voulu = if ($c.Lu -in 'Partiel', 'Inconnu' -and -not $c.Voulu) { 'Active' } elseif ($c.Bascule.IsChecked) { 'Active' } else { 'Desactive' }
    Set-Voulu $c $voulu
    Update-Pied
}

function Set-Voulu($Rangee, $Voulu) {
    $Rangee.Voulu = if ($Voulu -eq $Rangee.Lu -or $Rangee.Lu -in 'Absent', 'Verrouille') { $null } else { $Voulu }
    Update-Rangee $Rangee
}

function Update-Rangee($c) {
    $affiche = if ($c.Voulu) { $c.Voulu } else { $c.Lu }
    $script:Affichage = $true   # changement fait par le programme, pas par un clic
    $c.Bascule.IsChecked = switch ($affiche) { 'Active' { $true } { $_ -in 'Desactive', 'Absent' } { $false } default { $null } }
    $script:Affichage = $false
    $c.Bascule.IsEnabled = $c.Lu -notin 'Absent', 'Verrouille'
    $c.Marque.Visibility = if ($c.Voulu) { 'Visible' } else { 'Hidden' }

    $texte = switch ($c.Lu) {
        'Active' { 'Activé' }
        'Desactive' { 'Désactivé' }
        'Partiel' { 'Activé en partie' }
        'Inconnu' { 'État inconnu' }
        'Absent' { 'Absent de ce PC' }
        'Verrouille' { 'Géré par ton organisation' }
    }
    $couleur = if ($c.Lu -in 'Partiel', 'Inconnu') { 'Alerte' } else { 'Texte' }
    if ($c.Attente) { $texte = 'Redémarre le PC pour finir'; $couleur = 'Alerte' }
    if ($c.Voulu) { $texte = if ($c.Voulu -eq 'Active') { 'Sera activé' } else { 'Sera désactivé' }; $couleur = 'Accent' }
    Set-Texte $c.Etat $texte
    $c.Etat.SetResourceReference([Windows.Controls.TextBlock]::ForegroundProperty, $couleur)
}

# Relit l'état réel du PC. Les choix pas encore appliqués sont gardés.
function Update-Etats {
    $suivi = Read-Suivi
    foreach ($c in $Rangees.Values) {
        $attente = $suivi.Redemarrage[$c.Reglage.Id]
        $c.Attente = [bool]($attente -and (Test-MemeDemarrage $attente.Demarrage))
        $c.Lu = Get-EtatReglage $c.Reglage $suivi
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
    $UI.Statut.Text = $Texte
    $UI.SauverPied.Visibility = if ($script:Changements) { 'Visible' } else { 'Collapsed' }
    Update-Bandeau
}

# Le bandeau du bas n'apparaît que s'il a quelque chose à dire ou à proposer.
function Update-Bandeau { $UI.Pied.Visibility = if ($UI.Statut.Text -or $script:Occupe -or 'Visible' -in $UI.ChoixReglages.Visibility, $UI.ChoixEssai.Visibility) { 'Visible' } else { 'Collapsed' } }

# « Appliquer » ne concerne que les lignes de l'onglet ouvert.
function Get-RangeesOnglet { if ($UI.OngletPeripheriques.IsChecked) { $LignesPeripheriques.Values } else { $Rangees.Values } }

function Update-Pied {
    $nombre = @(Get-RangeesOnglet | Where-Object { $_.Voulu }).Count
    $libre = -not $script:Occupe -and -not $script:Essai
    $UI.BoutonAppliquer.Content = if ($nombre -gt 1) { "Appliquer $nombre changements" } elseif ($nombre) { 'Appliquer 1 changement' } else { 'Appliquer' }
    $UI.BoutonAppliquer.IsEnabled = $nombre -and $libre
    $UI.BoutonAnnuler.IsEnabled = $nombre -and $libre
    $UI.BoutonOrigine.IsEnabled = $script:NombreOrigine -and $libre
    foreach ($nom in 'ModeBureau', 'ModeJeu', 'BoutonConseil', 'BoutonTout', 'Liste') { $UI[$nom].IsEnabled = $libre }
    $UI.LienDernier.IsEnabled = Test-Path -LiteralPath $FichierDernier
    Update-PiedEcrans
    Update-PiedSouris
    Update-PiedProfils
    Update-PiedNettoyage
    Update-PiedMateriel
    Update-PiedBatteries
    Update-PiedAlimentation
    Update-PiedApplis
    Update-PiedPeripheriques
    Update-PiedAccueil
    Update-Bandeau
}

function Update-Mode {
    $etat = try { Read-Etat } catch { $null }
    $script:EnJeu = [bool]($etat -and $etat.MemeDemarrage)
    $Fenetre.Resources['Accent'] = New-Pinceau $(if ($script:EnJeu) { $Couleurs.Jeu } else { $Couleurs.Bureau })

    $script:AppliARouvrir = $etat -and -not $etat.MemeDemarrage -and $etat.Applis.Count
    if ($script:EnJeu) {
        $UI.TexteJeu.Text = "$($etat.Services.Count) services en pause, $($etat.Applis.Count) applis à rouvrir ensuite."
        $UI.TexteBureau.Text = 'Rouvre tes applis et relance les services.'
    }
    else {
        $UI.TexteJeu.Text = 'Ferme les applis que tu choisis et met en pause les services inutiles en jeu.'
        $UI.TexteBureau.Text = if ($script:AppliARouvrir) { 'Le PC a redémarré pendant le mode Jeu : tes applis sont encore à rouvrir.' } elseif (Test-Avant) { 'Des réglages du profil Jeu sont encore en place.' } else { 'Tes applis et tes services tournent normalement.' }
    }
    Update-CartesModes
}

# ------------------------------------------------------------------ Tâches ------

# Lance PowerShell sans figer la fenêtre, puis exécute $Ensuite avec le processus terminé.
function Start-Tache([string]$Message, [string]$Arguments, [scriptblock]$Ensuite, [switch]$Admin, [string]$Sortie) {
    $options = @{ FilePath = 'powershell.exe'; PassThru = $true; WindowStyle = 'Hidden'; ArgumentList = "-NoProfile -ExecutionPolicy Bypass $Arguments" }
    if ($Admin) { $options.Verb = 'RunAs' }
    if ($Sortie) { $options.RedirectStandardOutput = $Sortie }
    try { $processus = Start-Process @options }
    catch { Set-Statut 'Autorisation administrateur refusée : rien n''a été changé.'; return $false }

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
    $page = [Text.Encoding]::GetEncoding([Globalization.CultureInfo]::CurrentCulture.TextInfo.OEMCodePage)
    [IO.File]::ReadAllLines($Fichier, $page)
}

function Get-FichierSortie { New-DossierDonnees; Join-Path $Donnees 'sortie.txt' }

# --------------------------------------------------------------- Réglages ------

function Show-Resultats($Resultats) {
    foreach ($r in $Resultats) { if ($r.Ok -and $Rangees[$r.Id]) { $Rangees[$r.Id].Voulu = $null } }
    Update-Etats
    $attente = @($Rangees.Values | Where-Object { $_.Attente } | ForEach-Object { $_.Reglage.Nom })
    $faits = @($Resultats | Where-Object { $_.Ok }).Count
    $texte = if ($faits -gt 1) { "$faits changements appliqués." } elseif ($faits) { '1 changement appliqué.' } else { 'Aucun changement appliqué.' }
    if ($attente) { $texte += " Redémarre le PC pour finir : $($attente -join ', ')." }
    Set-Statut $texte

    # Ces réglages peuvent aussi suivre un profil : celui du mode en cours d'un clic, ou un autre.
    $profil = Get-ProfilChoisi (Get-ModeActuel)
    $changements = @($Resultats | Where-Object { $_.Ok -and $Rangees[$_.Id] -and (Test-ReglageProfil $Rangees[$_.Id].Reglage) -and $Rangees[$_.Id].Lu -in 'Active', 'Desactive' } | ForEach-Object { @{ Partie = 'Reglage'; Id = $_.Id; Valeur = $Rangees[$_.Id].Lu } })
    $script:AGarder = @($changements | Where-Object { -not $profil.Reglages.Inclus -or $profil.Reglages.Etats[$_.Id] -ne $_.Valeur })
    Show-Fiche @{
        Titre = 'Réglages appliqués'; Texte = $texte
        Lignes = @(foreach ($r in $Resultats) {
                $c = $Rangees[$r.Id]
                $nom = if ($c) { $c.Reglage.Nom } else { $r.Nom }
                if ($r.Ok -and $c) { @{ Nom = $nom; Avant = Format-EtatReglage $script:AvantReglages[$r.Id]; Apres = Format-EtatReglage $c.Lu; Souci = $(if ($r.Message) { $r.Message } elseif ($c.Attente) { 'Au prochain redémarrage.' }) } }
                else { @{ Nom = $nom; Souci = $r.Message } }
            })
        Autre = $(if ($script:AGarder) { "Garder aussi dans « $($profil.Nom) »" })
        ActionAutre = { $profil = Get-ProfilChoisi (Get-ModeActuel); Add-AuProfil $profil $script:AGarder; Set-Statut "Enregistré dans le profil « $($profil.Nom) »." }
        Sauver = $changements
    }
}

# $Demandes : liste de @{ Id; Voulu }. $Fin reçoit les résultats à la place du compte rendu habituel.
function Start-Changements($Demandes, [scriptblock]$Fin) {
    $script:FinChangements = $Fin
    $script:AvantReglages = @{}
    foreach ($d in $Demandes) { $script:AvantReglages[$d.Id] = $Rangees[$d.Id].Lu }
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
        $script:Resultats += @((Get-Content -LiteralPath $FichierResultat -Raw -Encoding UTF8 | ConvertFrom-Json) | ForEach-Object { $_ })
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
    Update-Etats
    & $script:FinChangements $script:Resultats
}

function Confirm-Choix([string]$Texte) { [Windows.MessageBox]::Show($Fenetre, $Texte, 'Opti Monor', 'OKCancel', 'Warning', 'Cancel') -eq 'OK' }

function Invoke-Appliquer {
    $demandes = @($Rangees.Values | Where-Object { $_.Voulu } | ForEach-Object { @{ Id = $_.Reglage.Id; Voulu = $_.Voulu } })
    if (-not $demandes) { return }
    $alertes = @(foreach ($d in $demandes) {
            $r = $Rangees[$d.Id].Reglage
            $alerte = if ($d.Voulu -eq 'Active') { $r.AlerteActiver } else { $r.AlerteDesactiver }
            if ($alerte) { "$($r.Nom)`n$alerte" }
        })
    if ($alertes -and -not (Confirm-Choix (($alertes -join "`n`n") + "`n`nContinuer ?"))) { return }
    Start-Changements $demandes
}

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
$UI.BoutonConseil.Add_Click({
        foreach ($c in $Rangees.Values) { if ($c.Reglage.Conseil) { Set-Voulu $c $c.Reglage.Conseil } }
        Update-Pied
        Set-Statut $(if (@($Rangees.Values | Where-Object { $_.Voulu })) { 'Vérifie les lignes marquées, puis applique.' } else { 'Tes réglages suivent déjà les conseils.' })
    })
$UI.BoutonTout.Add_Click({
        foreach ($c in $Rangees.Values) { if (-not $c.Reglage.SurDemande -and $c.Lu -ne 'Inconnu') { Set-Voulu $c 'Active' } }
        Update-Pied
        Set-Statut 'Vérifie les lignes marquées, puis applique. La virtualisation s''active à part.'
    })
$UI.BoutonAnnuler.Add_Click({ foreach ($c in @(Get-RangeesOnglet)) { Set-Voulu $c $null }; Update-Pied; Set-Statut '' })
$UI.BoutonAppliquer.Add_Click({ if ($UI.OngletPeripheriques.IsChecked) { Invoke-AppliquerPeripheriques } else { Invoke-Appliquer } })
$UI.BoutonOrigine.Add_Click({ Invoke-Origine })
foreach ($nom in $Pages.Keys) { $UI[$nom].Add_Checked({ Switch-Onglet }) }
Connect-Ecrans
Connect-Souris
Connect-Profils
Connect-Nettoyage
Connect-Materiel
Connect-SetupRevo
Connect-Batteries
Connect-Evenements
Connect-Conseils
Connect-Applis
Connect-Outils
Connect-Peripheriques
Connect-Accueil
Connect-Fiche
Connect-Sauver
$Fenetre.Add_Activated({ if (-not $script:Occupe) { Update-Mode; Update-Pied } })
$Fenetre.Add_Closing({ param($source, $e)
        if ($script:Occupe) { $e.Cancel = $true; Set-Statut 'Encore un instant : un changement est en cours.' }
        else { Close-Ecrans; Stop-Direct }
    })
$Fenetre.Add_SourceInitialized({
        $poignee = [Windows.Interop.WindowInteropHelper]::new($Fenetre).Handle
        # Barre de titre sombre, puis de la couleur du menu (0xBBGGRR ; Windows 10 ignore ce second réglage).
        foreach ($a in @{ Numero = 20; Valeur = 1 }, @{ Numero = 35; Valeur = 0x151110 }) { $valeur = $a.Valeur; [void][OptiMonor.Barre]::DwmSetWindowAttribute($poignee, $a.Numero, [ref]$valeur, 4) }
    })
# Une erreur dans un clic s'affiche au lieu de fermer la fenêtre.
$Fenetre.Dispatcher.Add_UnhandledException({ param($source, $e) $e.Handled = $true; Write-Erreur $e.Exception; Set-Statut "Erreur : $($e.Exception.Message)" })

$Fenetre.Height = [math]::Min($Fenetre.Height, [Windows.SystemParameters]::WorkArea.Height)   # petits écrans
$Fenetre.Width = [math]::Min($Fenetre.Width, [Windows.SystemParameters]::WorkArea.Width)
$exe = Join-Path (Split-Path $PSScriptRoot) 'Opti Monor.exe'
if (Test-Path -LiteralPath $exe) { $v = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe); $UI.TexteVersion.Text = "Version $($v.FileMajorPart).$($v.FileMinorPart)" }
$icone = Join-Path $PSScriptRoot 'Lanceur\Logo.ico'
if (Test-Path -LiteralPath $icone) {
    $Fenetre.Icon = [Windows.Media.Imaging.BitmapFrame]::Create([Uri]$icone)
    $UI.Logo.Source = [Windows.Media.Imaging.BitmapFrame]::Create([Uri](Join-Path $PSScriptRoot 'Lanceur\Logo.png'))
}

Add-Rangees
Update-Mode
Update-Etats
Update-Profils
Switch-Onglet
if ($MyInvocation.InvocationName -ne '.') { $Fenetre.Add_ContentRendered({ Show-Accueil; Start-RechercheAuto; Repair-Demarrage; Start-Veille }) }

if ($MyInvocation.InvocationName -eq '.') { return }   # chargé pour les tests
[void]$Fenetre.ShowDialog()
