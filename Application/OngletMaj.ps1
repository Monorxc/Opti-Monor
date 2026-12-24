# Onglet Mises à jour : ce qui est à mettre à jour, ce qui est à jour, puis ce que l'application ne peut pas vérifier (BIOS, Windows,
# outils sans installation). Chargé par Application.ps1. La recherche tourne à part (MisesAJour.ps1), sans bloquer la fenêtre.
# Rien n'est installé en silence : l'application dit ce qui est disponible, puis ouvre le bon logiciel, la page officielle ou
# l'installation de l'éditeur (RevoSetup.ps1 pour Revo, winget pour les autres : Outils.ps1). MajTout.ps1 les fait toutes, l'une après l'autre.

$FichierMaj = Join-Path $Donnees 'mises-a-jour.json'
$FichierOptions = Join-Path $Donnees 'options.json'
$script:CarteMere = $null
$script:Maj = $null              # dernier résultat de recherche
$script:Recherche = $null        # recherche en cours
$script:RechercheUne = $null     # recherche pour une seule ligne en cours : @{ Cle; Nom; Source }
$LignesMaj = [ordered]@{}        # Cle -> ligne, rangée dans la section qui lui convient
$PartiesMaj = [ordered]@{ Dispo = 'À mettre à jour'; AJour = 'À jour'; Inconnu = 'Pas vérifié'; Main = 'À vérifier toi-même'; Ignore = 'Laissés de côté' }

# --------------------------------------------------------------- Options ------

function Read-Options {
    $o = @{ RechercheAuto = $true }
    $lu = ConvertTo-Table (Read-JsonGarde $FichierOptions)
    foreach ($cle in $lu.Keys) { $o[$cle] = $lu[$cle] }
    $o
}
function Save-Options($Options) { Write-Json $FichierOptions $Options -Garder }

# Ceux que l'utilisateur ne veut plus voir proposés. Ils restent en bas de l'onglet, sans compter et sans entrer dans « Tout mettre à jour ».
function Get-MajIgnorees { @((Read-Options).MajIgnorees | Where-Object { $_ }) }
function Set-MajIgnoree($Suivi, [bool]$Ignorer) {
    $o = Read-Options
    $o.MajIgnorees = @(@($o.MajIgnorees | Where-Object { $_ -and $_ -ne $Suivi.Cle }) + @(if ($Ignorer) { $Suivi.Cle }))
    Save-Options $o
    Update-Recherche
    Set-Statut $(if ($Ignorer) { "$($Suivi.Nom) ne sera plus proposé. Il est rangé en bas de la page, dans « $($PartiesMaj.Ignore) »." } else { "$($Suivi.Nom) est de nouveau proposé." })
}

function Open-Page([string]$Adresse) {
    if ($Adresse -notlike 'https://*') { return }
    try { Start-Process -FilePath $Adresse } catch { Set-Statut "Impossible d'ouvrir la page : $($_.Exception.Message)" }
}

# -------------------------------------------------------------- Recherche ------

function Read-Maj {
    $script:Maj = $null
    if (Test-Path -LiteralPath $FichierMaj) { try { $script:Maj = Read-Traduit (Get-Content -LiteralPath $FichierMaj -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { } }
    # La 1.2 a remplacé la 2.0 : ce vieux numéro n'est pas une nouveauté. L'entrée enlevée, la recherche se refait tout de suite.
    if ($script:Maj.OptiMonor.Version -eq '2.0') { $script:Maj.PSObject.Properties.Remove('OptiMonor') }
}

# Une fois par jour à l'ouverture, si l'option est activée.
function Start-RechercheAuto {
    Read-Maj
    Update-OngletMaj
    Update-BoutonMaj
    if (-not (Read-Options).RechercheAuto) { return }
    $derniere = [datetime]::MinValue
    # Un fichier écrit par une version précédente (sans Opti Monor lui-même) est à refaire tout de suite.
    if ($script:Maj.Date -and $script:Maj.PSObject.Properties['OptiMonor']) { [void][datetime]::TryParse($script:Maj.Date, [Globalization.CultureInfo]::InvariantCulture, 'None', [ref]$derniere) }
    if (([datetime]::Now - $derniere).TotalHours -ge 24) { Start-Recherche $true }
}

function Start-Recherche([bool]$Auto) {
    if ($script:Recherche -or $script:RechercheUne) { return }
    $MinuteurRepriseMaj.Stop()
    $script:RechercheAuto = $Auto
    try { $script:Recherche = Start-Fond 'MisesAJour.ps1' "-Rechercher -Vers `"$FichierMaj`"" { param($ok) $script:Recherche = $null; Complete-Recherche $script:RechercheAuto $ok } 150 }
    catch { return Set-Statut "Recherche impossible : $($_.Exception.Message)" }
    Update-Recherche
}

# Le PC n'était pas encore connecté (Wi-Fi lent au démarrage) : la recherche d'ouverture se refait trois fois, puis attend la prochaine ouverture.
$script:ReprisesMaj = 0
$MinuteurRepriseMaj = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMinutes(3) }
$MinuteurRepriseMaj.Add_Tick({ $MinuteurRepriseMaj.Stop(); if (-not $script:FileMaj -and -not $script:Installation) { Start-Recherche $true } })
function Resume-Recherche {
    if ($script:ReprisesMaj -ge 3 -or -not (Read-Options).RechercheAuto) { return }
    $script:ReprisesMaj++
    $MinuteurRepriseMaj.Start()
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

# L'œil barré d'une ligne : ne plus proposer cette mise à jour.
function New-Ignorer($Suivi) {
    $bouton = New-Bouton "$([char]0xED1A)" $Suivi { param($s) Set-MajIgnoree $s $true }
    $bouton.Style = $Fenetre.FindResource('Rafraichir')
    $bouton.ToolTip = "Ne plus proposer $($Suivi.Nom)"
    [Windows.Automation.AutomationProperties]::SetName($bouton, $bouton.ToolTip)
    $bouton.IsEnabled = -not $script:FileMaj -and $script:Installation.Cle -ne $Suivi.Cle
    $bouton
}

function Start-RechercheUne($Demande) {
    if ($script:Recherche -or $script:RechercheUne) { return }
    $script:RechercheUne = $Demande
    try { [void](Start-Fond 'MisesAJour.ps1' "-Rechercher -Seulement $($Demande.Source) -Vers `"$FichierMaj`"" { param($ok) $d = $script:RechercheUne; $script:RechercheUne = $null; Complete-RechercheUne $d $ok } 90) }
    catch { $script:RechercheUne = $null; return Set-Statut "Recherche impossible : $($_.Exception.Message)" }
    Set-Statut "$($Demande.Nom) : recherche d'une mise à jour..."
    if ($Demande.Source -in 'Winget', 'Spicetify') { Start-Inventaire }   # la version installée a pu changer
    Update-Recherche
}
function Complete-RechercheUne($Demande, [bool]$Reussie) {
    Read-Maj
    Update-Recherche
    $etat = if ($Demande.Cle -eq 'Spicetify') { @{} } elseif ($Demande.Source -ne 'Winget') { Get-EtatMaj $Demande.Source } else {
        $outil = (Get-CatalogueOutils).Categories.Outils | Where-Object { $_.Cle -eq $Demande.Cle }
        $o = Get-EtatOutil $outil
        if (-not $o.Suivi) { Get-EtatPortable $outil $o } else { @{ Cle = $Demande.Cle; Installee = $o.Copie.Version; Derniere = $(if ($o.Nouvelle) { $o.Nouvelle } else { $o.Copie.Version }); Nouveau = [bool]$o.Nouvelle; Erreur = $script:Maj.Winget.Erreur } }
    }
    if ($Demande.Cle -eq 'Spicetify' -and $Reussie) { $e = Get-EtatSpotify; return Set-Statut "$($Demande.Nom) : $(if ($e.Erreur) { "recherche impossible : $($e.Erreur)." } else { (Format-MajSpotify $e) -replace '^Spotify s', 'il s' })" }
    if ($etat.Erreur) { $etat.Derniere = ''; $etat.Nouveau = $etat.Site = $false }   # c'est la panne qui répond au clic, pas ce qu'on savait déjà
    Set-Statut $(if ($Reussie) { "$($Demande.Nom) : $((Format-EtatMaj $etat) -replace '^V', 'v')" } else { "$($Demande.Nom) : la recherche n'est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie." })
}

# Partout où l'état des mises à jour se voit.
function Update-Recherche {
    Update-LignesMaj
    Update-BoutonMaj
    Update-PiedMaj
    if ($UI.OngletAccueil.IsChecked) { Update-TuileMaj }
    if ($UI.OngletNettoyage.IsChecked) { Show-Revo }
    if ($UI.OngletOutils.IsChecked) { Update-Outils }
}

function Complete-Recherche([bool]$Auto, [bool]$Reussie = $true) {
    Read-Maj
    Update-Recherche
    $muets = Test-SitesMuets $script:Maj
    if ($Auto) { if ($muets) { Resume-Recherche }; return }
    if (-not $Reussie) { return Set-Statut 'La recherche n''est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.' }
    if ($muets) { return Set-Statut "Aucun site n'a répondu : vérifie ta connexion à Internet, puis réessaie.$(if ($script:Maj.Date) { ' En attendant, voici ce qui était connu.' })" }
    $total = @(Get-MajDisponibles).Count
    $pannes = @('OptiMonor', 'Pilote', 'Revo', 'Spicetify', 'Winget' | Where-Object { $script:Maj.$_.Erreur -and ($_ -ne 'Winget' -or (Test-Winget)) }).Count   # winget absent n'est pas une panne
    $texte = if ($total -gt 1) { "$total mises à jour disponibles." } elseif ($total) { '1 mise à jour disponible.' } elseif (-not $pannes) { 'Recherche terminée : rien de nouveau.' } else { 'Rien de nouveau.' }
    Set-Statut "$texte$(if ($pannes -gt 1) { " $pannes sites n'ont pas répondu : réessaie plus tard." } elseif ($pannes) { ' Un site n''a pas répondu : réessaie plus tard.' })"
}

# Où en est un logiciel : @{ Installee; Derniere; Nouveau; Erreur; Page }
function Get-EtatMaj([string]$Nom) {
    $installee = switch ($Nom) { 'OptiMonor' { Get-VersionOptiMonor } 'Pilote' { $script:Carte.Version } 'Revo' { Get-VersionExe (Get-ExeRevo) } }
    $lu = if ($script:Maj) { $script:Maj.$Nom }
    $nouveau = [bool]($installee -and $lu.Version -and (Test-PlusRecent $lu.Version $installee))
    # Le site n'a pas répondu : une version plus récente déjà vue reste vraie, « à jour » ne l'est peut-être plus.
    $derniere = if ($lu.Erreur -and $installee -and -not $nouveau) { '' } else { "$($lu.Version)" }
    @{ Cle = $Nom; Installee = "$installee"; Derniere = $derniere; Page = "$($lu.Page)"; Erreur = "$($lu.Erreur)"; Nouveau = $nouveau }
}

# Un outil sans installation : winget dit sa dernière version, mais c'est à prendre sur son site.
function Get-EtatPortable($Outil, $Trouve) {
    $panne = "$($script:Maj.Winget.Erreur)"
    $installee = if ($Trouve.Copie.Version) { $Trouve.Copie.Version } else { 'inconnue' }
    @{ Cle = $Outil.Cle; Installee = $installee; Installe = $Trouve.Copie.Installe; Site = $true; Cherche = [bool]$Outil.Winget; Nouveau = [bool]$Trouve.AuSite; Erreur = $panne; Derniere = $(if ($Trouve.AuSite) { $Trouve.AuSite } elseif ($Trouve.AJour -and -not $panne) { $installee }) }
}

function Format-EtatMaj($Etat) {
    if (($script:Recherche -and (-not $Etat.Site -or $Etat.Cherche)) -or ($Etat.Cle -and $script:RechercheUne.Cle -eq $Etat.Cle)) { return "Installé : $(if ($Etat.Installee) { $Etat.Installee } else { 'non' }). Recherche en cours..." }
    if (-not $Etat.Installee) { return "Pas installé.$(if ($Etat.Derniere) { " Dernière version : $($Etat.Derniere)." })" }
    $texte = "Version $($Etat.Installee)$(if ($Etat.Site -and -not $Etat.Installe) { ', sans installation' })"
    if ($Etat.Nouveau) { "$texte. La version $($Etat.Derniere) est disponible." }
    elseif ($Etat.Derniere) { "$texte, à jour." }
    elseif ($Etat.Site) { "$texte. Compare le numéro sur le site." }
    elseif ($Etat.Erreur) { "$texte. Recherche impossible : $($Etat.Erreur)." }
    elseif ($Etat.Page) { "$texte. Cette carte a un pilote à part : compare le numéro sur la page officielle." }
    else { "$texte. Pas encore vérifié." }
}

# ------------------------------------------------------------ Ce qui est suivi ------

# Tout ce que l'onglet montre, dans l'ordre : @{ Cle; Nom; Genre; Section; Etat; Outil; Id }.
function Get-SuivisMaj {
    if (-not $script:Carte) { $script:Carte = Get-CarteGraphique }
    $ignorees = Get-MajIgnorees
    $ranger = { param($e) if ($e.Nouveau) { if ($e.Cle -in $ignorees) { 'Ignore' } else { 'Dispo' } } elseif ($e.Derniere) { 'AJour' } else { 'Inconnu' } }

    $e = Get-EtatMaj OptiMonor
    @{ Cle = 'OptiMonor'; Nom = 'Opti Monor'; Genre = 'OptiMonor'; Etat = $e; Section = & $ranger $e }

    $connue = $script:Carte.Marque -in 'AMD', 'NVIDIA'
    $e = Get-EtatMaj Pilote
    @{ Cle = 'Pilote'; Nom = "Pilote $(if ($connue) { $script:Carte.Marque } else { 'graphique' })"; Genre = 'Pilote'; Etat = $e; Section = $(if (-not $connue -or ($e.Page -and -not $e.Derniere -and -not $e.Erreur)) { 'Main' } else { & $ranger $e }) }

    $e = Get-EtatMaj Revo
    if ($e.Installee) { @{ Cle = 'Revo'; Nom = 'Revo Uninstaller'; Genre = 'Revo'; Etat = $e; Section = & $ranger $e } }

    @{ Cle = 'Bios'; Nom = 'BIOS de la carte mère'; Genre = 'Bios'; Section = 'Main' }
    @{ Cle = 'Windows'; Nom = 'Windows'; Genre = 'Windows'; Section = 'Main' }

    $e = Get-EtatSpotify
    if ($e.Etat -in 'Pret', 'Parti') { @{ Cle = 'Spicetify'; Nom = 'Spotify personnalisé'; Genre = 'Spicetify'; Etat = $e; Section = & $ranger $e } }

    $w = $script:Maj.Winget
    foreach ($o in (Get-CatalogueOutils).Categories.Outils) {
        if ($o.Cle -in 'Revo', 'Spicetify' -or $o.MajSeul -or ($o.Carte -and $o.Carte -ne $script:Carte.Marque)) { continue }
        $t = Get-EtatOutil $o
        if (-not $t.Copie) { continue }
        $installee = if ($t.Copie.Version) { $t.Copie.Version } else { 'inconnue' }
        if ($t.Suivi -and (Test-WingetPresent)) {
            $e = @{ Cle = $o.Cle; Installee = $installee; Derniere = $(if ($t.Nouvelle) { $t.Nouvelle } elseif ($w -and -not $w.Erreur) { $installee }); Nouveau = [bool]$t.Nouvelle; Erreur = "$($w.Erreur)" }
            @{ Cle = $o.Cle; Nom = $o.Nom; Genre = 'Outil'; Etat = $e; Section = & $ranger $e; Outil = $o; Id = $t.Id }
        }
        elseif ($o.Site) {
            $e = Get-EtatPortable $o $t
            @{ Cle = $o.Cle; Nom = $o.Nom; Genre = 'Site'; Etat = $e; Section = $(if ($e.Derniere) { & $ranger $e } else { 'Main' }); Outil = $o }
        }
    }

    # Les autres logiciels du PC : winget ne donne que ceux qui ont une version plus récente.
    $autres = foreach ($a in Get-AutresMaj) { @{ Nom = $a.Nom -replace '^Uninstall '; Lu = $a } }   # certains s'inscrivent dans Windows sous le nom de leur désinstallation
    foreach ($a in $autres | Sort-Object { $_.Nom }) {
        $e = @{ Cle = "winget:$($a.Lu.Id)"; Installee = $a.Lu.Version; Derniere = $a.Lu.Derniere; Nouveau = $true }
        @{ Cle = $e.Cle; Nom = $a.Nom; Genre = 'Autre'; Section = & $ranger $e; Id = $a.Lu.Id; Etat = $e }
    }
}
function Get-MajDisponibles { Get-SuivisMaj | Where-Object { $_.Section -eq 'Dispo' } }

# Petit compteur sur l'onglet, visible depuis les autres.
function Update-OngletMaj($Suivis = @(Get-SuivisMaj)) {
    $nombre = @($Suivis | Where-Object { $_.Section -eq 'Dispo' }).Count
    $script:NombreMaj = $nombre
    $UI.OngletMaj.Content = if ($nombre) { "Mises à jour ($nombre)" } else { 'Mises à jour' }
}

# ------------------------------------------------------------------ Les lignes ------

function Get-VersionWindows {
    $v = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    "Windows $(if ([int]$v.CurrentBuild -ge 22000) { 11 } else { 10 }) $($v.DisplayVersion) ($($v.CurrentBuild).$($v.UBR))"
}

function Set-Actions($Ligne, $Boutons) {
    $Ligne.Droite.Children.Clear()
    foreach ($b in $Boutons) { if ($b) { if ($Ligne.Droite.Children.Count) { $b.Margin = '8,0,0,0' }; [void]$Ligne.Droite.Children.Add($b) } }
}

function Set-LigneMaj($Ligne, $Suivi) {
    $e = $Suivi.Etat
    $page = { param($adresse) Open-Page $adresse }
    $demande = @{ Id = $Suivi.Id; Nom = $Suivi.Nom; Cle = $Suivi.Cle; Nouveau = $false }
    $Ligne.Titre.Text = $Suivi.Nom
    if ($Suivi.Genre -in 'OptiMonor', 'Pilote', 'Revo', 'Outil', 'Autre', 'Site') { Set-Detail $Ligne (Format-EtatMaj $e) }   # le titre de la partie dit déjà ce qui est à mettre à jour
    if ($script:Installation.Processus -and $script:Installation.Cle -eq $Suivi.Cle) { Set-Detail $Ligne 'winget le télécharge chez l''éditeur. Son installation va s''ouvrir.' }

    if ($Suivi.Section -eq 'Ignore') { return Set-Actions $Ligne @(New-Bouton 'Proposer à nouveau' $Suivi { param($s) Set-MajIgnoree $s $false }) }

    Set-Actions $Ligne @(if ($Suivi.Section -eq 'Dispo' -and $Suivi.Genre -ne 'OptiMonor') { New-Ignorer $Suivi }; switch ($Suivi.Genre) {
            'OptiMonor' { New-Rafraichir OptiMonor 'Opti Monor' OptiMonor; Get-ActionOptiMonor $e }
            'Pilote' {
                # AMD Software et NVIDIA App savent l'installer proprement, on leur laisse ce travail.
                $connue = $script:Carte.Marque -in 'AMD', 'NVIDIA'
                Set-Detail $Ligne $(if ($connue) { "$($script:Carte.Nom). $(Format-EtatMaj $e)" } else { "$($script:Carte.Nom). La recherche marche seulement avec les cartes AMD et NVIDIA." })
                $logiciel = Get-LogicielCarte
                if ($connue) { New-Rafraichir Pilote $Suivi.Nom Pilote }
                if ($e.Page) { New-Bouton 'Page officielle' $e.Page $page }
                if ($e.Nouveau -and $logiciel) { New-Bouton "Mettre à jour avec $($logiciel.Nom)" $logiciel { param($l) Open-Logiciel $l; Set-Statut "Dans $($l.Nom), clique sur la mise à jour proposée." } }
            }
            'Revo' { New-Rafraichir Revo 'Revo Uninstaller' Revo; Get-ActionRevo $e }
            'Spicetify' { Set-Detail $Ligne (Format-MajSpotify $e); New-Rafraichir Spicetify $Suivi.Nom Spicetify; Get-ActionsSpotify $e -MajSeule }
            'Bios' {
                # Les sites des fabricants refusent la lecture par un programme, la comparaison se fait à l'œil.
                $cm = $script:CarteMere
                Set-Detail $Ligne "$(Get-NomCarteMere $cm). BIOS $($cm.Bios)$(if ($cm.Date) { ' du {0:dd/MM/yyyy}' -f $cm.Date }). Les fabricants bloquent la vérification automatique : ouvre la page et compare le numéro.$(if ($script:Chiffre) { ' Ton disque est chiffré : avant une mise à jour, note ta clé BitLocker.' })"
                if ($script:Chiffre) { New-Bouton 'Voir ma clé' $PageCle $page }
                New-Bouton 'Voir les BIOS' (Get-PageBios $cm) $page
            }
            'Windows' {
                # L'application dit où on en est, elle n'installe rien.
                $etat = $Rangees.MisesAJour.Lu
                $derniere = if ($script:Maj.Windows.Installee) { [datetime]$script:Maj.Windows.Installee }
                $bloquees = $etat -in 'Desactive', 'Partiel'
                $sansService = $Rangees.ServiceMaj.Lu -eq 'Desactive'   # Windows répondrait par une erreur : inutile d'y envoyer
                $sujet = if ($derniere) { 'Elles' } else { 'Les mises à jour' }
                Set-Detail $Ligne "$(Get-VersionWindows)$(if ($derniere) { '. Dernière mise à jour installée le {0:dd/MM/yyyy}' -f $derniere }).$(if ($sansService) { " Le service Windows Update est désactivé, même la recherche à la main ne marche pas : rallume-le de temps en temps pour les correctifs de sécurité." } elseif ($bloquees) { " $sujet sont bloquées sur ce PC : pense à les rouvrir de temps en temps pour les correctifs de sécurité." } elseif ($etat -eq 'Verrouille') { " $sujet sont gérées par ton organisation." })" -Alerte:(($bloquees -or $sansService) -and $derniere -and ([datetime]::Now - $derniere).TotalDays -gt 60)
                if ($sansService) { New-Bouton 'Voir le réglage' $null { Open-Reglage ServiceMaj } }
                elseif ($bloquees) { New-Bouton 'Voir le réglage' $null { Open-Reglage MisesAJour } }
                if (-not $sansService) { New-Bouton 'Ouvrir Windows Update' $null { try { Start-Process -FilePath 'ms-settings:windowsupdate' } catch { Set-Statut 'Windows Update n''a pas été ouvert.' } } }
            }
            'Outil' {
                New-Rafraichir $Suivi.Cle $Suivi.Nom Winget
                if ($e.Nouveau) { New-Bouton 'Télécharger sur le site' $Suivi.Outil.Site $page; New-BoutonWinget $demande }
            }
            'Autre' { New-BoutonWinget $demande }
            'Site' {
                if ($Suivi.Outil.Winget -and (Test-WingetPresent)) { New-Rafraichir $Suivi.Cle $Suivi.Nom Winget }
                if ($e.Nouveau -or -not $e.Derniere) { New-Bouton 'Télécharger sur le site' $Suivi.Outil.Site $page }
            }
        })
}

function Update-LignesMaj {
    $suivis = @(Get-SuivisMaj)
    Update-OngletMaj $suivis
    if (-not $UI.OngletMaj.IsChecked) { return }   # refait en ouvrant l'onglet
    foreach ($s in $suivis) {
        if (-not $LignesMaj.Contains($s.Cle)) { $LignesMaj[$s.Cle] = New-Ligne $s.Nom '' @() -Horizontal }
        Set-LigneMaj $LignesMaj[$s.Cle] $s
    }
    Set-Parties $UI.ListeMaj @(foreach ($nom in $PartiesMaj.Keys) { @{ Nom = $PartiesMaj[$nom]; Groupes = @(@{ Nom = ''; Cles = @($suivis | Where-Object { $_.Section -eq $nom } | ForEach-Object { $_.Cle }) }) } }) $LignesMaj

    $UI.DateRecherche.Text = if ($script:Recherche) { 'Recherche sur les sites officiels...' }
    elseif ($script:Maj.Date) { 'Dernière recherche le {0:dd/MM/yyyy à HH:mm}.' -f [datetime]::Parse($script:Maj.Date, [Globalization.CultureInfo]::InvariantCulture) }
    else { 'Pas encore de recherche.' }
    $w = $script:Maj.Winget
    Set-Texte $UI.TexteMaj $(if (-not (Test-WingetPresent)) { 'winget n''est pas sur ce PC : tes logiciels ne peuvent pas être vérifiés. Il est gratuit dans le Microsoft Store, sous le nom « Programme d''installation d''application ».' }
        elseif ($w.Erreur) { "Tes logiciels n'ont pas pu être vérifiés : $($w.Erreur)." }
        elseif ($w.Index -and ([datetime]::Now - [datetime]$w.Index).TotalDays -gt 30) { "La liste de winget date du $(([datetime]$w.Index).ToString('dd/MM/yyyy'))$(if ($Rangees.MisesAJour.Lu -in 'Desactive', 'Partiel' -or $Rangees.ServiceMaj.Lu -eq 'Desactive') { ' : Windows Update est bloqué sur ce PC, elle ne se rafraîchit plus' }). S'il n'arrive pas à installer un logiciel, passe par son site." })
}

# Deux chemins : si l'un ne marche pas, il reste l'autre.
function Get-ActionRevo($Etat, [switch]$Principal) {
    if ($Etat.Installee -and -not $Etat.Nouveau) { return }
    New-Bouton 'Télécharger sur le site' $PageRevo { param($a) Open-Page $a; Set-Statut 'Prends la version gratuite (Freeware), puis lance le fichier. Tes réglages de Revo sont gardés.' }
    $bouton = New-Bouton $(if ($Etat.Installee) { 'Mettre à jour' } else { 'Installer' }) $Etat.Derniere { param($version) Start-SetupRevo $version } -Principal:$Principal
    $bouton.IsEnabled = -not $script:Reception
    $bouton
}

# ------------------------------------------------------ Revo, onglet Nettoyage ------

function Show-Revo {
    $e = Get-EtatMaj Revo
    $exe = Get-ExeRevo
    $UI.ListeRevo.Children.Clear()
    $boutons = @(
        if ($e.Installee) { New-Rafraichir Revo 'Revo Uninstaller' Revo }
        Get-ActionRevo $e -Principal
        if ($exe) { New-Bouton 'Ouvrir Revo' $exe { param($f) try { Start-Process -FilePath $f } catch { Set-Statut 'Revo Uninstaller n''a pas été ouvert.' } } -Principal:(-not $e.Nouveau) }
    )
    $ligne = New-Ligne 'Revo Uninstaller' (Format-EtatMaj $e) $boutons -Horizontal
    [void]$UI.ListeRevo.Children.Add($ligne.Bloc)
}

# ----------------------------------------------------------------- Onglet ------

function Show-Maj {
    if (-not $script:CarteMere) { $script:CarteMere = Get-CarteMere; $script:Chiffre = if ($script:EtatPc) { $script:EtatPc.Chiffre } else { Test-DisqueChiffre } }
    if (-not $script:Carte) { $script:Carte = Get-CarteGraphique }
    if (-not $script:Maj) { Read-Maj }
    if (-not $UI.ListeOptionsMaj.Children.Count) {
        $bascule = New-Bascule 'Rechercher à l''ouverture' ([bool](Read-Options).RechercheAuto) $null { param($rien, $actif) $o = Read-Options; $o.RechercheAuto = $actif; Save-Options $o }
        [void]$UI.ListeOptionsMaj.Children.Add((New-Ligne 'Rechercher à l''ouverture' 'Une fois par jour, sans rien installer. Un chiffre apparaît sur l''onglet s''il y a du nouveau.' $bascule).Bloc)
    }
    if (([datetime]::Now - $script:DateInventaire).TotalMinutes -gt 5) { Start-Inventaire }   # un logiciel a pu être installé ou enlevé
    Update-LignesMaj
    # Relu à chaque fois : le pilote a pu être mis à jour.
    Read-Apart Get-CarteGraphique { param($lecture)
        $carte = $lecture.Lu[0]
        if ($lecture.Erreur -or -not $carte -or ($carte.Nom -eq $script:Carte.Nom -and $carte.Version -eq $script:Carte.Version)) { return }
        $script:Carte = $carte
        Update-LignesMaj
    }
}

function Update-PiedMaj {
    $UI.BoutonRechercher.IsEnabled = -not $script:Recherche -and -not $script:RechercheUne -and -not $script:FileMaj
    Update-PiedToutMaj
    $UI.BoutonRechercher.Content = if ($script:Recherche) { 'Recherche en cours...' } else { 'Rechercher les mises à jour' }
}

function Connect-Maj {
    $UI.BoutonRechercher.Add_Click({ Start-Inventaire; Start-Recherche $false })
    Connect-ToutMaj
}
