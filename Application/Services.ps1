# Onglet Applis, vue « Services » : choisir comment chaque service démarre, ou le désactiver pour de bon. Chargé par Application.ps1.
# Les choix attendent « Appliquer », en bas : Windows ne demande l'autorisation qu'une fois. Le démarrage d'avant est noté, pour pouvoir tout remettre.
# Relancé en administrateur : Services.ps1 -ServicesVoulus "MapsBroker=Desactive|TrkWks=Manuel" -CompteServices <fichier>
param([string]$ServicesVoulus, [string]$CompteServices)

$NomsDepart = [ordered]@{ Automatique = 'Automatique'; Manuel = 'Manuel'; Desactive = 'Désactivé' }   # AutoDiffere : automatique, un peu après les autres
$MotsDepart = @{ Automatique = 'auto'; AutoDiffere = 'delayed-auto'; Manuel = 'demand'; Desactive = 'disabled' }   # pour sc.exe
$FichierDeparts = Join-Path $PSScriptRoot 'Donnees\departs.json'   # nom du service -> son démarrage avant le premier changement

# ------------------------------------------------------------------ Lire ------

function Read-DepartService([string]$Nom) {
    $cle = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey("SYSTEM\CurrentControlSet\Services\$Nom")
    if (-not $cle) { return }
    try { switch ([int]$cle.GetValue('Start')) { 2 { if ($cle.GetValue('DelayedAutostart')) { 'AutoDiffere' } else { 'Automatique' } } 3 { 'Manuel' } 4 { 'Desactive' } } } finally { $cle.Dispose() }
}
function Read-DepartsAvant { ConvertTo-Table (Read-JsonGarde $FichierDeparts) }

# Une ligne peut réunir plusieurs services qui vont ensemble : elle montre le plus actif.
function Get-DepartCommun([string[]]$Departs) { foreach ($d in 'Automatique', 'AutoDiffere', 'Manuel', 'Desactive') { if ($d -in $Departs) { return $(if ($d -eq 'AutoDiffere') { 'Automatique' } else { $d }) } } }

function New-ServiceLu($Id, $Noms, $Nom, $Texte, $Avis, $Genre, $Souci, $Entree, $Avant) {
    $departs = @{}
    foreach ($n in $Noms) { if ($d = Read-DepartService $n) { $departs[$n] = $d } }
    if (-not $departs.Count) { return }
    $etat = Get-DepartCommun $departs.Values
    $origine = Get-DepartCommun @(foreach ($n in $departs.Keys) { if ($Avant[$n]) { $Avant[$n] } else { $departs[$n] } })
    [pscustomobject]@{
        Cle = $Id; Id = $Id; Noms = @($departs.Keys | Sort-Object); Nom = $Nom; Texte = $Texte; Avis = $Avis; Genre = $Genre; Souci = $Souci; Entree = $Entree
        Departs = $departs; Etat = $etat; Origine = $origine
        # Un seul service du groupe a pu changer : la ligne se ressemble alors qu'il reste quelque chose à remettre.
        Change = [bool]@($departs.Keys | Where-Object { $Avant[$_] -and $Avant[$_] -ne $departs[$_] }).Count
        EnMarche = [bool]@($departs.Keys | Where-Object { Test-ServiceEnMarche $_ }).Count
    }
}

# Le seul point de contact en lecture : les tests le remplacent.
function Read-Services {
    $avant = Read-DepartsAvant
    foreach ($s in (Import-PowerShellDataFile -LiteralPath (Join-Path $PSScriptRoot 'Services.psd1')).Windows) {
        $noms = @(foreach ($n in $s.Noms) { if ((Read-DepartService $n) -and -not (Test-ServiceFerme $n)) { $n } })
        if ($noms) { New-ServiceLu $s.Id $noms $s.Nom $s.Texte $s.Avis 'Windows' '' $null $avant }
    }
    $elements = @(foreach ($e in Get-EntreesServices -Tous) { @{ Entree = $e; Fiche = Get-FicheDemarrage $e } })
    Add-NomWindows $elements
    foreach ($s in $elements) { $e = $s.Entree; $f = $s.Fiche; New-ServiceLu $e.Nom @($e.Nom) $f.Nom $f.Texte $f.Avis 'Logiciel' $(if ($f.Absent) { $f.Souci }) $e $avant }
}
function Test-ServiceEnMarche([string]$Nom) { try { (Get-Service -Name $Nom -ErrorAction Stop).Status -eq 'Running' } catch { $false } }

# --------------------------------------------------------------- Changer ------

# Arrêter un service protégé par Windows est permis à tout le monde ; changer son démarrage, à personne. Renvoie $false s'il s'est relancé aussitôt.
function Stop-ServiceUnMoment([string]$Nom) {
    Add-Type -AssemblyName System.ServiceProcess
    $service = [ServiceProcess.ServiceController]::new($Nom)
    if ($service.Status -ne 'Stopped') { $service.Stop(); $service.WaitForStatus('Stopped', [timespan]::FromSeconds(10)) }
    Start-Sleep -Milliseconds 800
    $service.Refresh(); $service.Status -eq 'Stopped'
}

# En administrateur. Une ligne par service : nom, OK ou KO, remarque.
function Invoke-Services([string]$Voulus) {
    foreach ($v in $Voulus -split '\|' -ne '') {
        $nom, $depart = $v -split '=', 2
        try {
            if ($nom -notmatch '^[^"|=\\/]+$' -or -not $MotsDepart[$depart]) { throw 'demande inconnue' }
            [void](& "$env:SystemRoot\System32\sc.exe" config $nom start= $MotsDepart[$depart])
            if ($LASTEXITCODE) { throw $(if ($LASTEXITCODE -eq 5) { 'Windows interdit de changer ce service' } else { "Windows a refusé (code $LASTEXITCODE)" }) }
            $note = ''
            if ($depart -eq 'Desactive') { try { Stop-Service -Name $nom -Force -ErrorAction Stop -WarningAction SilentlyContinue } catch { $note = 'S''arrêtera au prochain redémarrage du PC.' } }
            elseif ($depart -ne 'Manuel') { try { Start-Service -Name $nom -ErrorAction Stop -WarningAction SilentlyContinue } catch { $note = 'Partira au prochain redémarrage du PC.' } }
            "$nom`tOK`t$note"
        }
        catch { "$nom`tKO`t$($_.Exception.GetBaseException().Message)" }
    }
}

if ($MyInvocation.InvocationName -ne '.') {
    $ErrorActionPreference = 'Stop'
    [IO.File]::WriteAllLines($CompteServices, [string[]]@(Invoke-Services $ServicesVoulus), [Text.UTF8Encoding]::new($false))
    exit 0
}

# ----------------------------------------------------------------- Onglet ------

$FichierCompteServices = if ($Donnees) { Join-Path $Donnees 'services.tsv' }
$LignesReglables = [ordered]@{}   # Id -> ligne de l'onglet
$RangeesServices = @{ Windows = [ordered]@{}; Logiciel = [ordered]@{} }
$AvisServices = @{ Inutile = 'Conseillé : désactiver.'; Garder = 'Conseillé : garder.'; Usage = 'Selon ton usage.' }

# Changé en partie : l'état commun est celui d'avant, mais un des services du groupe est resté différent.
function Test-ServicePartiel($Service) { $Service.Change -and $Service.Etat -eq $Service.Origine }
function Get-NomDepart($Service) { "$($NomsDepart[$Service.Etat])$(if (Test-ServicePartiel $Service) { ', en partie' })" }

# Windows n'a jamais lancé un service « Manuel » tout seul : « Automatique » n'est proposé que s'il l'était.
function Get-OptionsService($Service) {
    foreach ($d in $NomsDepart.Keys) { if ($d -ne 'Automatique' -or $Service.Genre -eq 'Logiciel' -or 'Automatique' -in $Service.Etat, $Service.Origine) { @{ Texte = $NomsDepart[$d]; Valeur = $d } } }
}

function New-LigneService($Service) {
    $menu = New-Choix "Démarrage de $($Service.Nom)" @(Get-OptionsService $Service) $Service.Etat $Service.Id { param($id, $valeur) Set-ServiceVoulu $id $valeur } 150
    $pourquoi = New-Bouton 'Pourquoi ?' $Service.Id { param($id) $s = $LignesReglables[$id].Service; Show-Protege @{ Entree = $s.Entree; Fiche = @{ Nom = $s.Nom; Texte = $s.Texte } } }
    $c = New-Ligne $Service.Nom '' @($menu, $pourquoi)
    $c.Menu = $menu; $c.Pourquoi = $pourquoi; $c.Voulu = $null
    $c
}
function Update-LigneService($c, $Service) {
    $c.Service = $Service
    if ($c.Voulu -eq $Service.Etat -and -not (Test-ServicePartiel $Service)) { $c.Voulu = $null }
    $verrou = [bool]$Service.Entree.Verrou
    Set-Choix $c.Menu @(Get-OptionsService $Service) $(if ($c.Voulu) { $c.Voulu } else { $Service.Etat })
    $c.Menu.Visibility = if ($verrou) { 'Collapsed' } else { 'Visible' }
    $c.Pourquoi.Visibility = if ($verrou) { 'Visible' } else { 'Collapsed' }
    $etat = @(
        if ($Service.EnMarche) { 'En marche.' }
        if ($Service.Etat -ne $Service.Origine) { "Avant : $($NomsDepart[$Service.Origine].ToLower())." } elseif ($Service.Change) { 'Changé en partie seulement.' }
        if ($verrou) { "$($Service.Entree.Verrou)." } elseif (-not $Service.Souci) { $AvisServices["$($Service.Avis)"] }
    ) -join ' '
    Set-Detail $c "$($Service.Texte)$(if ($Service.Souci) { "`n$($Service.Souci)" })$(if ($etat) { "`n$etat" })" -Alerte:([bool]$Service.Souci)
}

function Set-ServiceVoulu([string]$Id, [string]$Valeur) {
    $c = $LignesReglables[$Id]
    if (-not $c) { return }
    $c.Voulu = if (-not $script:Occupe -and $Valeur -ne $c.Service.Etat) { $Valeur }
    if ($script:Occupe) { Set-Choix $c.Menu @(Get-OptionsService $c.Service) $c.Service.Etat }
    Set-Statut ''
    Update-Pied
}

function Update-Services([scriptblock]$Ensuite) {
    $script:SuiteServices = $Ensuite
    if (-not $LignesReglables.Count) { $UI.TexteReglables.Text = 'Lecture des services de ce PC…' }
    Read-Apart Read-Services { param($lecture)
        if ($lecture.Erreur) { return Set-Statut "Les services n'ont pas pu être lus : $($lecture.Erreur)" }
        Show-Services $lecture.Lu
        if ($script:SuiteServices) { $suite = $script:SuiteServices; $script:SuiteServices = $null; & $suite }
        Update-Pied
    }
}

function Show-Services($Services) {
    $rang = @{ Inutile = 0; Usage = 1 }
    foreach ($genre in 'Windows', 'Logiciel') {
        $liste = @($Services | Where-Object { $_.Genre -eq $genre } | Sort-Object { $rang["$($_.Avis)"] }, Nom)
        if ($genre -eq 'Logiciel') { $liste = @($liste | Sort-Object @{ Expression = { $_.Etat -eq 'Desactive' } }, @{ Expression = { $_.Etat -ne 'Automatique' } }, Nom) }   # d'abord ceux qui partent avec Windows
        Sync-Lignes $UI["ListeServices$genre"] $RangeesServices[$genre] $liste ${function:New-LigneService} ${function:Update-LigneService}
        $UI["TitreServices$genre"].Visibility = if ($liste) { 'Visible' } else { 'Collapsed' }
    }
    $LignesReglables.Clear()
    foreach ($genre in 'Windows', 'Logiciel') { foreach ($id in $RangeesServices[$genre].Keys) { $LignesReglables[$id] = $RangeesServices[$genre][$id] } }
    $auto = @($Services | Where-Object { $_.Genre -eq 'Logiciel' -and $_.Etat -eq 'Automatique' }).Count
    $inutiles = @($Services | Where-Object { $_.Genre -eq 'Windows' -and $_.Avis -eq 'Inutile' -and $_.Etat -ne 'Desactive' }).Count
    $UI.TexteReglables.Text = "$(if ($auto) { "$auto service$(if ($auto -gt 1) { 's' }) de tes logiciels part$(if ($auto -gt 1) { 'ent' }) avec Windows. " })$(if ($inutiles) { "$inutiles service$(if ($inutiles -gt 1) { 's' }) de Windows ne te ser$(if ($inutiles -gt 1) { 'vent' } else { 't' }) sûrement à rien." } else { 'Les services inutiles de Windows sont déjà désactivés.' })"
}

function Test-VueServices { [bool]($UI.OngletApplis.IsChecked -and $UI.VueServices.IsChecked) }
function Get-ServicesVoulus { @($LignesReglables.Values | Where-Object { $_.Voulu }) }
function Clear-ServicesVoulus { foreach ($c in Get-ServicesVoulus) { $c.Voulu = $null; Update-LigneService $c $c.Service }; Update-Pied }

# « Appliquer » : la liste de ce qui va changer, puis une seule demande d'autorisation.
function Invoke-AppliquerServices {
    $lignes = @(Get-ServicesVoulus)
    if (-not $lignes -or $script:Occupe) { return }
    Show-Fiche @{
        Titre  = if ($lignes.Count -gt 1) { "Changer $($lignes.Count) services ?" } else { "Changer « $($lignes[0].Service.Nom) » ?" }
        Texte  = 'Rien n''est supprimé : « Remettre comme avant » rend à chaque service son démarrage d''origine. Windows va te demander l''autorisation.'
        Lignes = @(foreach ($c in $lignes) {
                $s = $c.Service
                @{ Nom = $s.Nom; Avant = Get-NomDepart $s; Apres = $NomsDepart[$c.Voulu]; Souci = $(if ($s.Avis -eq 'Garder' -and $c.Voulu -eq 'Desactive') { "Il est conseillé de le garder. $($s.Texte)" } elseif ($s.Genre -eq 'Logiciel' -and $c.Voulu -eq 'Desactive') { 'Son logiciel ne pourra plus l''ouvrir : il peut refuser de marcher.' }) }
            })
        Valider = 'Appliquer'; Action = { Start-ServicesVoulus }; Fermer = 'Annuler'
    }
}

# « Désactiver les conseillés » : la liste avec des interrupteurs, puis une seule demande d'autorisation.
function Get-ServicesConseilles { @($LignesReglables.Values | Where-Object { $_.Service.Genre -eq 'Windows' -and $_.Service.Avis -eq 'Inutile' -and $_.Service.Etat -ne 'Desactive' }) }
function Show-ServicesConseilles {
    if ($script:Occupe -or $script:Essai) { return }
    # Celui qui sert à certains (carte à puce, carte SIM...) attend qu'on le coche.
    $script:ChoixServices = @(foreach ($c in Get-ServicesConseilles) { @{ Ligne = $c; Coche = $c.Service.Texte -notlike '*À garder si*' } })
    if (-not $script:ChoixServices) { return }
    Show-Fiche @{
        Titre   = 'Désactiver les services conseillés ?'
        Texte   = 'Décoche ceux que tu veux garder. Un service « Manuel » ne tourne que si un programme le demande : le désactiver ne rend pas le PC plus rapide, il ne peut juste plus être ouvert. « Remettre comme avant » annule tout.'
        Lignes  = @(foreach ($c in $script:ChoixServices) {
                $s = $c.Ligne.Service
                @{ Nom = $s.Nom; Detail = $s.Texte; Avant = $NomsDepart[$s.Etat]; Apres = $NomsDepart['Desactive']; Controle = New-Bascule "Désactiver $($s.Nom)" $c.Coche $c { param($c, $actif) $c.Coche = $actif; $UI.ValiderFiche.IsEnabled = [bool]@($script:ChoixServices | Where-Object { $_.Coche }).Count } }
            })
        Valider = 'Désactiver'; Fermer = 'Annuler'
        Action  = { $choisis = @($script:ChoixServices | Where-Object { $_.Coche } | ForEach-Object { $_.Ligne }); foreach ($c in $choisis) { $c.Voulu = 'Desactive' }; Start-ServicesVoulus $choisis }
    }
    $UI.ValiderFiche.IsEnabled = [bool]@($script:ChoixServices | Where-Object { $_.Coche }).Count
}

function Start-ServicesVoulus($Choisis = @(Get-ServicesVoulus)) {
    $script:DemandesServices = @(foreach ($c in $Choisis) { @{ Id = $c.Service.Id; Nom = $c.Service.Nom; Noms = $c.Service.Noms; Avant = $c.Service.Etat; Lu = $c.Service; Voulu = $c.Voulu; Genre = $c.Service.Genre } })
    if (-not $script:DemandesServices) { return }
    $origines = Read-DepartsAvant
    $voulus = @(foreach ($d in $script:DemandesServices) {
            foreach ($n in $d.Noms) {
                $actuel = $LignesReglables[$d.Id].Service.Departs[$n]
                if (-not $origines[$n]) { $origines[$n] = $actuel }
                # Remis à sa place d'avant, il retrouve son démarrage exact : différé, ou resté désactivé quand les autres de la ligne ne l'étaient pas.
                $depart = if ((Get-DepartCommun $origines[$n]) -eq $d.Voulu -or $LignesReglables[$d.Id].Service.Origine -eq $d.Voulu) { $origines[$n] } else { $d.Voulu }
                if ($depart -ne $actuel) { "$n=$depart" }
            }
            # Un service de logiciel qui ne part plus avec Windows reste ainsi dans la vue « Au démarrage ».
            if ($d.Genre -eq 'Logiciel' -and $d.Avant -eq 'Automatique') { Save-ServiceCoupe $d.Noms[0] }
        })
    New-DossierDonnees
    Write-Json $FichierDeparts $origines -Garder
    [IO.File]::Delete($FichierCompteServices)
    [void](Start-Tache -Admin 'Changement des services...' "-File `"$(Join-Path $PSScriptRoot 'Services.ps1')`" -ServicesVoulus `"$($voulus -join '|')`" -CompteServices `"$FichierCompteServices`"" { param($p) Complete-Services })
}

function Complete-Services {
    $script:CompteServicesLu = @{}
    if ([IO.File]::Exists($FichierCompteServices)) { foreach ($l in [IO.File]::ReadAllLines($FichierCompteServices)) { $nom, $ok, $note = $l -split "`t"; $script:CompteServicesLu[$nom] = @{ Ok = $ok -eq 'OK'; Note = [Langue]::Lire($note) } } }
    foreach ($d in $script:DemandesServices) { $LignesReglables[$d.Id].Voulu = $null }   # les autres choix en attente restent
    Update-Services {
        $lignes = @(foreach ($d in $script:DemandesServices) {
                $s = $LignesReglables[$d.Id].Service
                $notes = @(foreach ($n in $d.Noms) { $r = $script:CompteServicesLu[$n]; if ($r.Note) { $r.Note } }) | Select-Object -Unique
                $reste = $s.Etat -ne $d.Voulu -or ($d.Voulu -eq $s.Origine -and (Test-ServicePartiel $s))
                if (-not $reste) { @{ Nom = $d.Nom; Avant = Get-NomDepart $d.Lu; Apres = $NomsDepart[$d.Voulu]; Souci = ($notes -join ' ') } }
                else {
                    $partie = @($d.Noms | Where-Object { $s.Departs[$_] -ne $d.Lu.Departs[$_] }).Count
                    @{ Nom = $d.Nom; Partie = [bool]$partie; Souci = "$(if ($partie) { "Changé en partie : $partie service$(if ($partie -gt 1) { 's' }) sur $(@($d.Noms).Count). " })$(if ($notes) { "$($notes -join ' ')" } else { 'Windows n''a pas gardé ce changement.' })" }
                }
            })
        # Revenu à son démarrage d'avant : plus rien à retenir pour lui.
        $origines = Read-DepartsAvant
        foreach ($n in @($origines.Keys)) { if ((Read-DepartService $n) -eq $origines[$n]) { $origines.Remove($n) } }
        Write-Json $FichierDeparts $origines -Garder
        $reussis = @($lignes | Where-Object { $_.Apres }); $faits = $reussis.Count; $entames = @($lignes | Where-Object { $_.Partie }).Count
        Set-Statut $(if ($faits -gt 1) { "$faits services changés." } elseif ($faits) { "$($reussis[0].Nom) : $($reussis[0].Avant) → $($reussis[0].Apres)." } elseif ($entames) { 'Une partie des services a changé.' } else { 'Aucun service n''a été changé.' })
        if ($lignes.Count -gt 1 -or @($lignes | Where-Object { $_.Souci })) { Show-Fiche @{ Titre = if ($faits -eq $lignes.Count) { 'Services changés' } elseif ($faits -or $entames) { 'Une partie des services a changé' } else { 'Rien n''a été changé' }; Lignes = $lignes } }
    }
}

# Ce qui n'est plus comme avant le premier changement fait ici.
function Get-RetoursServices { @($LignesReglables.Values | Where-Object { ($_.Service.Change -or $_.Service.Etat -ne $_.Service.Origine) -and -not $_.Service.Entree.Verrou }) }
function Reset-Services {
    foreach ($c in Get-RetoursServices) { $c.Voulu = $c.Service.Origine; Update-LigneService $c $c.Service }
    Update-Pied
    Invoke-AppliquerServices
}

function Update-PiedServices {
    $libre = -not $script:Occupe -and -not $script:Essai
    foreach ($n in 'ListeServicesWindows', 'ListeServicesLogiciel', 'BoutonOrigineServices', 'BoutonConseilles') { $UI[$n].IsEnabled = $libre }
    $UI.BoutonConseilles.Visibility = if (@(Get-ServicesConseilles).Count -gt 1) { 'Visible' } else { 'Collapsed' }
    $UI.BoutonOrigineServices.Visibility = if (Get-RetoursServices) { 'Visible' } else { 'Collapsed' }
}
function Connect-Services { $UI.BoutonOrigineServices.Add_Click({ Reset-Services }); $UI.BoutonConseilles.Add_Click({ Show-ServicesConseilles }) }
