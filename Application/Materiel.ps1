# Onglet Matériel : les mises à jour (Opti Monor, pilote, BIOS, Windows, Revo) puis les réglages de la carte graphique.
# Chargé par Application.ps1. La recherche tourne à part (MisesAJour.ps1), sans bloquer la fenêtre.
# Rien n'est installé en silence : l'application dit ce qui est disponible, puis ouvre le bon logiciel, la page officielle ou,
# pour Revo, son programme d'installation officiel (RevoSetup.ps1).

$FichierMaj = Join-Path $Donnees 'mises-a-jour.json'
$FichierOptions = Join-Path $Donnees 'options.json'
$script:Carte = $null            # carte graphique et version du pilote
$script:CarteMere = $null
$script:Maj = $null              # dernier résultat de recherche
$script:Recherche = $null        # recherche en cours
$script:RechercheUne = $null     # recherche pour une seule ligne en cours : @{ Cle; Nom; Source }
$LignesMaj = [ordered]@{}
$LignesCarte = [ordered]@{}

# --------------------------------------------------------------- Options ------

function Read-Options {
    $o = @{ RechercheAuto = $true }
    if (Test-Path -LiteralPath $FichierOptions) { try { $lu = ConvertTo-Table (Get-Content -LiteralPath $FichierOptions -Raw -Encoding UTF8 | ConvertFrom-Json); foreach ($cle in $lu.Keys) { $o[$cle] = $lu[$cle] } } catch { } }
    $o
}
function Save-Options($Options) { Write-Json $FichierOptions $Options }

function Open-Page([string]$Adresse) {
    if ($Adresse -notlike 'https://*') { return }
    try { Start-Process -FilePath $Adresse } catch { Set-Statut "Impossible d'ouvrir la page : $($_.Exception.Message)" }
}

function Get-LogicielCarte {
    if ($script:Carte.Marque -eq 'AMD') { $f = "$env:ProgramFiles\AMD\CNext\CNext\RadeonSoftware.exe"; if (Test-Path -LiteralPath $f) { return @{ Nom = 'AMD Software'; Cible = $f } } }
    if ($script:Carte.Marque -eq 'NVIDIA') {
        $f = "$env:ProgramFiles\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe"
        if (Test-Path -LiteralPath $f) { return @{ Nom = 'NVIDIA App'; Cible = $f } }
        $f = "$env:SystemRoot\System32\nvcplui.exe"
        if (Test-Path -LiteralPath $f) { return @{ Nom = 'Panneau NVIDIA'; Cible = $f } }
    }
}
function Open-Logiciel($Logiciel) { try { Start-Process -FilePath $Logiciel.Cible } catch { Set-Statut "Impossible d'ouvrir $($Logiciel.Nom) : $($_.Exception.Message)" } }

# -------------------------------------------------------------- Recherche ------

function Read-Maj {
    $script:Maj = $null
    if (Test-Path -LiteralPath $FichierMaj) { try { $script:Maj = Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8 | ConvertFrom-Json } catch { } }
    # La 1.2 a remplacé la 2.0 : ce vieux numéro n'est pas une nouveauté. L'entrée enlevée, la recherche se refait tout de suite.
    if ($script:Maj.OptiMonor.Version -eq '2.0') { $script:Maj.PSObject.Properties.Remove('OptiMonor') }
}

# Une fois par jour à l'ouverture, si l'option est activée.
function Start-RechercheAuto {
    Read-Maj
    Update-OngletMateriel
    Update-OngletOutils
    Update-BoutonMaj
    if (-not (Read-Options).RechercheAuto) { return }
    $derniere = [datetime]::MinValue
    # Un fichier écrit par une version précédente (sans Opti Monor lui-même) est à refaire tout de suite.
    if ($script:Maj.Date -and $script:Maj.PSObject.Properties['OptiMonor']) { [void][datetime]::TryParse($script:Maj.Date, [Globalization.CultureInfo]::InvariantCulture, 'None', [ref]$derniere) }
    if (([datetime]::Now - $derniere).TotalHours -ge 24) { Start-Recherche $true }
}

function Start-Recherche([bool]$Auto) {
    if ($script:Recherche -or $script:RechercheUne) { return }
    $script:RechercheAuto = $Auto
    try { $script:Recherche = Start-Fond 'MisesAJour.ps1' "-Rechercher -Vers `"$FichierMaj`"" { param($ok) $script:Recherche = $null; Complete-Recherche $script:RechercheAuto $ok } 150 }
    catch { return Set-Statut "Recherche impossible : $($_.Exception.Message)" }
    Update-Recherche
}

# La petite flèche ronde d'une ligne : chercher pour elle seule. Source : ce que MisesAJour.ps1 doit relire. winget répond pour tous les
# logiciels à la fois, presque aussi vite que pour un seul.
function New-Rafraichir([string]$Cle, [string]$Nom, [string]$Source) {
    $bouton = New-Bouton "$([char]0xE72C)" @{ Cle = $Cle; Nom = $Nom; Source = $Source } { param($demande) Start-RechercheUne $demande }
    $bouton.Style = $Fenetre.FindResource('Rafraichir')
    $bouton.ToolTip = "Rechercher une mise à jour de $Nom"
    [Windows.Automation.AutomationProperties]::SetName($bouton, $bouton.ToolTip)
    $bouton.IsEnabled = -not $script:Recherche -and -not $script:RechercheUne
    if ($script:RechercheUne.Cle -eq $Cle) {
        $bouton.Tag.Tourne = $true; $bouton.Opacity = 1
        $tour = [Windows.Media.RotateTransform]::new(); $bouton.RenderTransform = $tour
        if ([Windows.SystemParameters]::ClientAreaAnimation) { $tour.BeginAnimation([Windows.Media.RotateTransform]::AngleProperty, [Windows.Media.Animation.DoubleAnimation]@{ From = 0; To = 360; Duration = [timespan]::FromSeconds(1); RepeatBehavior = [Windows.Media.Animation.RepeatBehavior]::Forever }) }
    }
    $bouton
}

function Start-RechercheUne($Demande) {
    if ($script:Recherche -or $script:RechercheUne) { return }
    $script:RechercheUne = $Demande
    try { [void](Start-Fond 'MisesAJour.ps1' "-Rechercher -Seulement $($Demande.Source) -Vers `"$FichierMaj`"" { param($ok) $d = $script:RechercheUne; $script:RechercheUne = $null; Complete-RechercheUne $d $ok } 90) }
    catch { $script:RechercheUne = $null; return Set-Statut "Recherche impossible : $($_.Exception.Message)" }
    Set-Statut "$($Demande.Nom) : recherche d'une mise à jour..."
    if ($Demande.Source -eq 'Winget') { Start-Inventaire }   # la version installée a pu changer
    Update-Recherche
}
function Complete-RechercheUne($Demande, [bool]$Reussie) {
    Read-Maj
    Update-Recherche
    $etat = if ($Demande.Source -ne 'Winget') { Get-EtatMaj $Demande.Source } else {
        $o = Get-EtatOutil ((Get-CatalogueOutils).Categories.Outils | Where-Object { $_.Cle -eq $Demande.Cle })
        @{ Cle = $Demande.Cle; Installee = $o.Copie.Version; Derniere = $(if ($o.Nouvelle) { $o.Nouvelle } else { $o.Copie.Version }); Nouveau = [bool]$o.Nouvelle; Erreur = $script:Maj.Winget.Erreur }
    }
    if ($etat.Erreur) { $etat.Derniere = '' }
    Set-Statut $(if ($Reussie) { "$($Demande.Nom) : $((Format-EtatMaj $etat) -replace '^V', 'v')" } else { "$($Demande.Nom) : la recherche n'est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie." })
}

# Partout où l'état des mises à jour se voit.
function Update-Recherche {
    Update-LignesMaj
    Update-BoutonMaj
    Update-PiedMateriel
    if ($UI.OngletAccueil.IsChecked) { Update-TuileMaj }
    if ($UI.OngletNettoyage.IsChecked) { Show-Revo }
    if ($UI.OngletOutils.IsChecked) { Update-Outils } else { Update-OngletOutils }
}

function Complete-Recherche([bool]$Auto, [bool]$Reussie = $true) {
    Read-Maj
    $nombre = Update-OngletMateriel   # même si l'onglet Matériel n'a jamais été ouvert
    Update-Recherche
    if ($Auto) { return }
    if (-not $Reussie) { return Set-Statut 'La recherche n''est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.' }
    $logiciels = @(Get-OutilsAJour).Count + @(Get-AutresMaj).Count
    $total = $nombre + $logiciels
    $pannes = @('OptiMonor', 'Pilote', 'Revo', 'Winget' | Where-Object { $script:Maj.$_.Erreur -and ($_ -ne 'Winget' -or (Test-Winget)) }).Count   # winget absent n'est pas une panne
    $texte = if ($total -gt 1) { "$total mises à jour disponibles$(if ($nombre -and $logiciels) { " : $nombre dans Matériel, $logiciels dans Outils" } elseif ($logiciels) { ', dans Outils' })." } elseif ($total) { "1 mise à jour disponible$(if ($logiciels) { ', dans Outils' })." } elseif (-not $pannes) { 'Recherche terminée : rien de nouveau.' } else { 'Rien de nouveau.' }
    Set-Statut "$texte$(if ($pannes -gt 1) { " $pannes sites n'ont pas répondu : réessaie plus tard." } elseif ($pannes) { ' Un site n''a pas répondu : réessaie plus tard.' })"
}

# Où en est un logiciel : @{ Installee; Derniere; Nouveau; Erreur; Page }
function Get-EtatMaj([string]$Nom) {
    $installee = switch ($Nom) { 'OptiMonor' { Get-VersionOptiMonor } 'Pilote' { $script:Carte.Version } 'Revo' { Get-VersionExe (Get-ExeRevo) } }
    $lu = if ($script:Maj) { $script:Maj.$Nom }
    @{ Cle = $Nom; Installee = "$installee"; Derniere = "$($lu.Version)"; Page = "$($lu.Page)"; Erreur = "$($lu.Erreur)"; Nouveau = [bool]($installee -and $lu.Version -and (Test-PlusRecent $lu.Version $installee)) }
}

function Format-EtatMaj($Etat) {
    if ($script:Recherche -or ($Etat.Cle -and $script:RechercheUne.Cle -eq $Etat.Cle)) { return "Installé : $(if ($Etat.Installee) { $Etat.Installee } else { 'non' }). Recherche en cours..." }
    if (-not $Etat.Installee) { return "Pas installé.$(if ($Etat.Derniere) { " Dernière version : $($Etat.Derniere)." })" }
    $texte = "Version $($Etat.Installee)"
    if ($Etat.Nouveau) { "$texte. La version $($Etat.Derniere) est disponible." }
    elseif ($Etat.Derniere) { "$texte, à jour." }
    elseif ($Etat.Erreur) { "$texte. Recherche impossible : $($Etat.Erreur)." }
    elseif ($Etat.Page) { "$texte. Cette carte a un pilote à part : compare le numéro sur la page officielle." }
    else { "$texte. Pas encore vérifié." }
}

# Petit compteur sur l'onglet, visible depuis les autres. Renvoie le nombre de mises à jour.
function Update-OngletMateriel {
    if (-not $script:Carte) { $script:Carte = Get-CarteGraphique }
    $nombre = @('OptiMonor', 'Pilote', 'Revo' | Where-Object { (Get-EtatMaj $_).Nouveau }).Count
    $UI.OngletMateriel.Content = if ($nombre) { "Matériel ($nombre)" } else { 'Matériel' }
    $nombre
}

function Get-VersionWindows {
    $v = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    "Windows $(if ([int]$v.CurrentBuild -ge 22000) { 11 } else { 10 }) $($v.DisplayVersion) ($($v.CurrentBuild).$($v.UBR))"
}

function Set-Actions($Ligne, $Boutons) {
    $Ligne.Droite.Children.Clear()
    foreach ($b in $Boutons) { if ($b) { if ($Ligne.Droite.Children.Count) { $b.Margin = '8,0,0,0' }; [void]$Ligne.Droite.Children.Add($b) } }
}

function Update-LignesMaj {
    if (-not $LignesMaj.Count) { return }
    [void](Update-OngletMateriel)
    $page = { param($adresse) Open-Page $adresse }

    $e = Get-EtatMaj OptiMonor
    Set-Detail $LignesMaj.OptiMonor (Format-EtatMaj $e) -Alerte:$e.Nouveau
    Set-Actions $LignesMaj.OptiMonor @((New-Rafraichir OptiMonor 'Opti Monor' OptiMonor); Get-ActionOptiMonor $e)

    # Pilote : AMD Software et NVIDIA App savent l'installer proprement, on leur laisse ce travail.
    $e = Get-EtatMaj Pilote
    $connue = $script:Carte.Marque -in 'AMD', 'NVIDIA'
    $LignesMaj.Pilote.Titre.Text = "Pilote $(if ($connue) { $script:Carte.Marque } else { 'graphique' })"
    Set-Detail $LignesMaj.Pilote $(if ($connue) { "$($script:Carte.Nom). $(Format-EtatMaj $e)" } else { "$($script:Carte.Nom). La recherche marche seulement avec les cartes AMD et NVIDIA." }) -Alerte:$e.Nouveau
    $logiciel = Get-LogicielCarte
    Set-Actions $LignesMaj.Pilote @(
        if ($connue) { New-Rafraichir Pilote "Pilote $($script:Carte.Marque)" Pilote }
        if ($e.Page) { New-Bouton 'Page officielle' $e.Page $page }
        if ($e.Nouveau -and $logiciel) { New-Bouton "Mettre à jour avec $($logiciel.Nom)" $logiciel { param($l) Open-Logiciel $l; Set-Statut "Dans $($l.Nom), clique sur la mise à jour proposée." } -Principal }
    )

    # BIOS : les sites des fabricants refusent la lecture par un programme, la comparaison se fait à l'œil.
    $cm = $script:CarteMere
    Set-Detail $LignesMaj.Bios "$(Get-NomCarteMere $cm). BIOS $($cm.Bios)$(if ($cm.Date) { ' du {0:dd/MM/yyyy}' -f $cm.Date }). Les fabricants bloquent la vérification automatique : ouvre la page et compare le numéro.$(if ($script:Chiffre) { ' Ton disque est chiffré : avant une mise à jour, note ta clé BitLocker.' })"
    Set-Actions $LignesMaj.Bios @(if ($script:Chiffre) { New-Bouton 'Voir ma clé' $PageCle $page }; New-Bouton 'Voir les BIOS' (Get-PageBios $cm) $page)

    # Windows : l'application dit où on en est, elle n'installe rien.
    $etat = $Rangees.MisesAJour.Lu
    $derniere = if ($script:Maj.Windows.Installee) { [datetime]$script:Maj.Windows.Installee }
    $bloquees = $etat -in 'Desactive', 'Partiel'
    Set-Detail $LignesMaj.Windows "$(Get-VersionWindows)$(if ($derniere) { '. Dernière mise à jour installée le {0:dd/MM/yyyy}' -f $derniere }).$(if ($bloquees) { ' Elles sont bloquées sur ce PC : pense à les rouvrir de temps en temps pour les correctifs de sécurité.' } elseif ($etat -eq 'Verrouille') { ' Elles sont gérées par ton organisation.' })" -Alerte:($bloquees -and $derniere -and ([datetime]::Now - $derniere).TotalDays -gt 60)
    Set-Actions $LignesMaj.Windows @(
        if ($bloquees) { New-Bouton 'Voir le réglage' $null { Open-Reglage MisesAJour } }
        New-Bouton 'Ouvrir Windows Update' $null { try { Start-Process -FilePath 'ms-settings:windowsupdate' } catch { Set-Statut 'Windows Update n''a pas été ouvert.' } }
    )

    $e = Get-EtatMaj Revo
    Set-Detail $LignesMaj.Revo (Format-EtatMaj $e) -Alerte:$e.Nouveau
    Set-Actions $LignesMaj.Revo @(Get-ActionRevo $e)

    $UI.DateRecherche.Text = if ($script:Recherche) { 'Recherche sur les sites officiels...' }
    elseif ($script:Maj.Date) { 'Dernière recherche le {0:dd/MM/yyyy à HH:mm}.' -f [datetime]::Parse($script:Maj.Date, [Globalization.CultureInfo]::InvariantCulture) }
    else { 'Pas encore de recherche.' }
}

# Deux chemins : si l'un ne marche pas, il reste l'autre.
function Get-ActionRevo($Etat) {
    if ($Etat.Installee) { New-Rafraichir Revo 'Revo Uninstaller' Revo }
    if ($Etat.Installee -and -not $Etat.Nouveau) { return }
    New-Bouton 'Télécharger sur le site' $PageRevo { param($a) Open-Page $a; Set-Statut 'Prends la version gratuite (Freeware), puis lance le fichier. Tes réglages de Revo sont gardés.' }
    $bouton = New-Bouton $(if ($Etat.Installee) { 'Mettre à jour' } else { 'Installer' }) $Etat.Derniere { param($version) Start-SetupRevo $version } -Principal
    $bouton.IsEnabled = -not $script:Reception
    $bouton
}

# ------------------------------------------------------ Revo, onglet Nettoyage ------

function Show-Revo {
    $e = Get-EtatMaj Revo
    $exe = Get-ExeRevo
    $UI.ListeRevo.Children.Clear()
    $boutons = @(
        Get-ActionRevo $e
        if ($exe) { New-Bouton 'Ouvrir Revo' $exe { param($f) try { Start-Process -FilePath $f } catch { Set-Statut 'Revo Uninstaller n''a pas été ouvert.' } } -Principal:(-not $e.Nouveau) }
    )
    $ligne = New-Ligne 'Revo Uninstaller' (Format-EtatMaj $e) $boutons -Horizontal
    [void]$UI.ListeRevo.Children.Add($ligne.Bloc)
}

# ------------------------------------------------------ Réglages de la carte ------

function Update-ReglagesCarte {
    $marque = $script:Carte.Marque
    $UI.TitreCarte.Text = if ($marque -in 'AMD', 'NVIDIA') { "Réglages $marque" } else { 'Réglages de la carte graphique' }
    $logiciel = Get-LogicielCarte
    $UI.BoutonPilote.Visibility = if ($logiciel) { 'Visible' } else { 'Collapsed' }
    if ($logiciel) { $UI.BoutonPilote.Content = "Ouvrir $($logiciel.Nom)" }
    if ($marque -notin 'AMD', 'NVIDIA') { $UI.ListeCarte.Children.Clear(); $UI.TexteCarte.Text = 'Disponible seulement avec une carte AMD ou NVIDIA.'; return }

    $script:Options = $null
    try { $script:Options = @(Read-OptionsCarte $marque) }
    catch { $UI.ListeCarte.Children.Clear(); $LignesCarte.Clear(); $UI.TexteCarte.Text = $_.Exception.GetBaseException().Message; return }
    $UI.TexteCarte.Text = "$($script:Carte.Nom). Ce sont les réglages du pilote lui-même : ce que tu changes ici change aussi dans son logiciel, et inversement. C'est appliqué tout de suite. Si un jeu a son propre profil dans le logiciel, ce profil garde la priorité."

    foreach ($o in $script:Options) {
        $r = $ReglagesCarte[$marque][$o.Cle]
        if (-not $r) { continue }
        if (-not $LignesCarte[$o.Cle]) {
            $agir = { param($cle, $valeur) Invoke-OptionCarte $cle ([int]$valeur) }
            $controle = if ($r.Choix -or $r.Fps) { New-Choix $r.Nom (Get-ChoixCarte $r $o) $o.Valeur $o.Cle $agir 262 } else { New-Bascule $r.Nom ([bool]$o.Valeur) $o.Cle $agir }
            $ligne = New-Ligne $r.Nom $r.Detail $controle
            $ligne.Controle = $controle
            $LignesCarte[$o.Cle] = $ligne
            [void]$UI.ListeCarte.Children.Add($ligne.Bloc)
        }
        $ligne = $LignesCarte[$o.Cle]
        if ($r.Choix -or $r.Fps) { Set-Choix $ligne.Controle (Get-ChoixCarte $r $o) $o.Valeur } else { Set-Bascule $ligne.Controle ([bool]$o.Valeur) }
        $ligne.Controle.IsEnabled = $o.Possible
        Set-Detail $ligne $(if ($o.Possible) { $r.Detail } else { "$($r.Detail) Pas disponible sur cette carte." })
    }
}

# Certains réglages en coupent d'autres (Chill coupe Anti-Lag, par exemple) : on relit tout et on le dit.
function Invoke-OptionCarte([string]$Cle, [int]$Valeur) {
    $marque = $script:Carte.Marque
    $avant = @{}
    foreach ($o in $script:Options) { $avant[$o.Cle] = $o }
    $erreur = ''
    try { Set-OptionCarte $marque $Cle $Valeur } catch { $erreur = $_.Exception.GetBaseException().Message }
    Update-ReglagesCarte
    if ($erreur) { return Set-Statut $erreur }
    $changes = @(foreach ($o in $script:Options) {
            $r = $ReglagesCarte[$marque][$o.Cle]
            if ($r -and $avant[$o.Cle] -and $avant[$o.Cle].Valeur -ne $o.Valeur) { @{ Cle = $o.Cle; Texte = "$($r.Nom) : $(Format-OptionCarte $r $avant[$o.Cle]) → $(Format-OptionCarte $r $o)" } }
        })
    $principal = $changes | Where-Object { $_.Cle -eq $Cle }
    if (-not $principal) { return Set-Statut "Le pilote n'a pas gardé ce changement ($($ReglagesCarte[$marque][$Cle].Nom))." }
    $autres = @($changes | Where-Object { $_.Cle -ne $Cle } | ForEach-Object { $_.Texte })
    Set-Statut "$($principal.Texte).$(if ($autres) { " Le pilote a aussi changé : $($autres -join ', ')." })"
}

# ----------------------------------------------------------------- Onglet ------

function Show-Materiel {
    if (-not $script:CarteMere) { $script:CarteMere = Get-CarteMere; $script:Chiffre = Test-DisqueChiffre }
    $script:Carte = Get-CarteGraphique   # relu à chaque fois : le pilote a pu être mis à jour
    if (-not $script:Maj) { Read-Maj }
    if (-not $LignesMaj.Count) {
        foreach ($l in @{ Cle = 'OptiMonor'; Nom = 'Opti Monor' }, @{ Cle = 'Pilote'; Nom = 'Pilote graphique' }, @{ Cle = 'Bios'; Nom = 'BIOS de la carte mère' }, @{ Cle = 'Windows'; Nom = 'Windows' }, @{ Cle = 'Revo'; Nom = 'Revo Uninstaller' }) {
            $LignesMaj[$l.Cle] = New-Ligne $l.Nom '' @() -Horizontal
            [void]$UI.ListeMaj.Children.Add($LignesMaj[$l.Cle].Bloc)
        }
        $bascule = New-Bascule 'Rechercher à l''ouverture' ([bool](Read-Options).RechercheAuto) $null { param($rien, $actif) $o = Read-Options; $o.RechercheAuto = $actif; Save-Options $o }
        [void]$UI.ListeMaj.Children.Add((New-Ligne 'Rechercher à l''ouverture' 'Une fois par jour, sans rien installer. Un chiffre apparaît sur l''onglet s''il y a du nouveau.' $bascule).Bloc)
    }
    Update-LignesMaj
    Update-ReglagesCarte
}

function Update-PiedMateriel {
    $UI.BoutonRechercher.IsEnabled = -not $script:Recherche -and -not $script:RechercheUne
    $UI.BoutonRechercher.Content = if ($script:Recherche) { 'Recherche en cours...' } else { 'Rechercher les mises à jour' }
}

function Connect-Materiel {
    $UI.BoutonRechercher.Add_Click({ Start-Recherche $false })
    $UI.BoutonPilote.Add_Click({ $l = Get-LogicielCarte; if ($l) { Open-Logiciel $l } })
    # De retour d'AMD Software ou du Panneau NVIDIA : on montre ce qui y a été changé.
    $Fenetre.Add_Activated({ if ($UI.OngletMateriel.IsChecked -and -not $script:Occupe) { Show-Materiel } })
}
