# Onglet Écrans : la résolution de chaque écran, et les résolutions sur mesure. Chargé par Application.ps1, après Ecrans.ps1.
# Une résolution s'écrit « 2560x1440 » dans le code et dans les profils. Elle s'essaie 15 secondes comme une fréquence, et avec elle.
# Une résolution sur mesure est créée par le pilote de la carte graphique : Opti Monor le demande à celui d'AMD, et explique où aller pour les autres.

function Format-Resolution([string]$Taille) { $Taille -replace 'x', ' × ' }
function Get-ResolutionEcran($Ecran) { "$($Ecran.Largeur)x$($Ecran.Hauteur)" }
function Format-ModeEcran([string]$Taille, [int]$Frequence) { if ($Taille) { "$(Format-Resolution $Taille), $Frequence Hz" } else { "$Frequence Hz" } }

# Largeur et hauteur ; 0 et 0 : ne pas changer.
function Split-Resolution([string]$Taille) { if ($Taille -match '^(\d{3,5})x(\d{3,5})$') { [int]$matches[1]; [int]$matches[2] } else { 0; 0 } }

# Les fréquences acceptées dans une résolution. Rien : l'écran ne la propose pas.
function Get-FrequencesResolution($Ecran, [string]$Taille) {
    if ($Taille -eq (Get-ResolutionEcran $Ecran)) { return $Ecran.Frequences }
    foreach ($r in $Ecran.Resolutions) { if ($r.Cle -eq $Taille) { return $r.Frequences } }
}

# La fréquence voulue si elle est proposée, sinon la plus proche ; à égalité, la plus haute.
function Get-FrequenceVoisine($Proposees, [int]$Voulue) { $Proposees | Sort-Object { [math]::Abs($_ - $Voulue) }, { -$_ } | Select-Object -First 1 }

# Celle de la dalle d'abord, puis les plus petites. Les plus grandes, que le pilote réduit pour l'écran, à la fin.
function Get-OptionsResolution($Ecran, [string]$Voulue) {
    $ici = Get-ResolutionEcran $Ecran
    $tailles = @($Ecran.Resolutions | ForEach-Object { $_.Cle })
    if ($ici -notin $tailles) { $tailles = @($ici) + $tailles }
    if ($Voulue -and $Voulue -notin $tailles) { $tailles += $Voulue }
    $l, $h = Split-Resolution $Ecran.Native
    $grandes = @($tailles | Where-Object { $a, $b = Split-Resolution $_; $l -and $_ -ne $Ecran.Native -and ($a -gt $l -or $b -gt $h) })
    foreach ($t in @($tailles | Where-Object { $_ -eq $Ecran.Native }) + @($tailles | Where-Object { $_ -ne $Ecran.Native -and $_ -notin $grandes }) + $grandes) {
        @{ Texte = "$(Format-Resolution $t)$(if ($t -eq $Ecran.Native) { ' (native)' } elseif ($t -in $grandes) { ' (réduite)' })"; Valeur = $t }
    }
}

# ------------------------------------------------------------ Dans une carte ------

function New-MenuResolution($Ecran, [string]$Titre) { New-Choix "Résolution, $Titre" @(@{ Texte = '...'; Valeur = '' }) '' $Ecran.Id { param($id, $valeur) Select-Resolution $id $valeur } 218 }

function Update-MenuResolution($c, [string]$Voulue) {
    $options = @(Get-OptionsResolution $c.Ecran $Voulue)
    if (Test-VueActive) { $options += @{ Texte = 'Sur mesure…'; Valeur = '+' } } else { $options = @(@{ Texte = 'Résolution : pas réglée'; Valeur = '' }) + $options }
    Set-Choix $c.Taille $options $Voulue
}

# Un choix dans le menu : « Appliquer les paramètres » le fera, avec la fréquence (Vue.ps1).
function Select-Resolution([string]$Id, [string]$Taille) {
    $c = $Cartes[$Id]
    if ($Taille -ne '+' -and -not $script:Occupe -and -not $script:Essai) {
        Set-EnAttente Resolution $Id (Get-NomPartie $c Resolution) $(if ($Taille) { $Taille }) (Get-ResolutionEcran $c.Ecran) $c.Titre
        Update-FrequenceSuivie $c
    }
    Update-Carte $c
    if ($Taille -eq '+') { Open-SurMesure $c }
}

# La fréquence choisie n'existe pas toujours dans la résolution choisie : la plus proche la remplace, et ça se voit avant d'appliquer.
function Update-FrequenceSuivie($c) {
    $id = $c.Ecran.Id
    $attente = $ChoixEnAttente["Frequence $id"]
    $voulue = if ($attente -and -not $attente.Suivie) { $attente.Valeur } else { Get-DepartVue Frequence $id $c.Ecran.Frequence }
    $proposees = Get-FrequencesResolution $c.Ecran (Get-ValeurVue Resolution $id (Get-ResolutionEcran $c.Ecran))
    if (-not $voulue -or -not $proposees) { return }
    $f = Get-FrequenceVoisine $proposees $voulue
    if (Test-MemeFrequence $f $voulue) { $f = $voulue }
    Set-EnAttente Frequence $id $c.Titre $f $c.Ecran.Frequence $c.Titre
    if ($f -ne $voulue -and $ChoixEnAttente["Frequence $id"]) { $ChoixEnAttente["Frequence $id"].Suivie = $true }
}

# --------------------------------------------------------------- Sur mesure ------

# Les deux seuls points de contact avec le pilote : les tests les remplacent.
function Read-SurMesure([string]$Edid) { foreach ($ligne in Invoke-Carte "resolutions AMD $Edid") { $v = $ligne -split "`t"; @{ Taille = "$($v[0])x$($v[1])"; Frequence = [int]$v[2] } } }
function Set-SurMesure([string]$Sens, [string]$Edid, [string]$Taille, [int]$Frequence) { [void](Invoke-Carte "$Sens AMD $Edid $((Split-Resolution $Taille) -join ' ') $Frequence") }

# La carte d'identité que l'écran donne à Windows : c'est elle que le pilote reconnaît. $Id : \\?\DISPLAY#modèle#prise#{...}
function Get-Edid([string]$Id) {
    if ($Id -notmatch '^\\\\\?\\DISPLAY#([^#\\]+)#([^#\\]+)#') { return '' }
    $octets = (Get-ItemProperty -LiteralPath "HKLM:\SYSTEM\CurrentControlSet\Enum\DISPLAY\$($matches[1])\$($matches[2])\Device Parameters" -ErrorAction SilentlyContinue).EDID
    if ($octets) { ($octets | ForEach-Object { $_.ToString('X2') }) -join '' } else { '' }
}

# Lancées à part (Read-Apart) : le pilote et Windows mettent une à plusieurs secondes. Renvoient si la liste de Windows a suivi.
function Add-SurMesure([string]$Id, [string]$Edid, [string]$Taille, [int]$Frequence) { Set-SurMesure creer $Edid $Taille $Frequence; Wait-SurMesure $Id $Taille $Frequence $true }
function Remove-SurMesure([string]$Id, [string]$Edid, [string]$Taille, [int]$Frequence) { Set-SurMesure enlever $Edid $Taille $Frequence; Wait-SurMesure $Id $Taille $Frequence $false }
function Wait-SurMesure([string]$Id, [string]$Taille, [int]$Frequence, [bool]$Presente) {
    Initialize-Affichage
    for ($i = 0; $i -lt 20; $i++) {
        $ecran = Read-Ecrans | Where-Object { $_.Id -eq $Id } | Select-Object -First 1
        if ([bool]@(Get-FrequencesResolution $ecran $Taille | Where-Object { [math]::Abs($_ - $Frequence) -le 1 }) -eq $Presente) { return $true }
        Start-Sleep -Milliseconds 250
    }
    $false
}

function Open-SurMesure($c) {
    if ($c.Ecran.Marque -ne 'AMD') { return Show-SurMesureAilleurs $c }
    $edid = Get-Edid $c.Ecran.Id
    if (-not $edid) { return Set-Statut "$($c.Titre) ne donne pas son identité à Windows : le pilote AMD ne peut pas lui ajouter de résolution." }
    $script:SurMesure = @{ Id = $c.Ecran.Id; Titre = $c.Titre; Edid = $edid; Liste = @() }
    Set-Statut "$($c.Titre) : lecture des résolutions sur mesure..."
    Read-Apart Read-SurMesure { param($lecture)
        if ($lecture.Erreur) { return Set-Statut "$($script:SurMesure.Titre) : $($lecture.Erreur)" }
        Set-Statut ''
        $script:SurMesure.Liste = @($lecture.Lu)
        Show-SurMesure
    } @($edid)
}

# NVIDIA et Intel ont leur propre fenêtre pour ça. Une fois créée là-bas, la résolution apparaît d'elle-même dans le menu.
function Show-SurMesureAilleurs($c) {
    $marque = $c.Ecran.Marque
    $logiciel = if ($marque -and $marque -eq $script:Carte.Marque) { Get-LogicielCarte }
    $chemin = @{
        NVIDIA = 'Dans le Panneau de configuration NVIDIA : Affichage, puis « Modifier la résolution », puis « Personnaliser ».'
        Intel  = 'Dans le logiciel graphique d''Intel : Affichage, puis « Résolutions personnalisées ».'
    }[$marque]
    Show-Fiche @{
        Titre = "Résolution sur mesure, $($c.Titre)"
        Texte = "Opti Monor sait en créer avec les cartes AMD. $(if ($chemin) { "Cet écran est branché sur une carte $marque, qui a sa propre fenêtre pour ça. $chemin Reviens ensuite ici : ta résolution sera dans le menu." } else { 'Windows ne dit pas sur quelle carte graphique cet écran est branché : crée la résolution dans le logiciel de ta carte, puis reviens ici.' })"
        Valider = if ($logiciel) { "Ouvrir $($logiciel.Nom)" }; Action = { Open-Logiciel (Get-LogicielCarte) }
    }
}

function New-SaisieNombre([string]$Nom, $Valeur) {
    $saisie = [Windows.Controls.TextBox]@{ Width = 112; MaxLength = 5; Text = "$Valeur" }
    [Windows.Automation.AutomationProperties]::SetName($saisie, $Nom)
    $saisie.Add_KeyDown({ param($source, $e) if ($e.Key -eq 'Return') { $e.Handled = $true; Close-Fiche Valider } })
    $saisie
}

# $Souci : pourquoi la demande d'avant n'a pas marché. Ce qui avait été écrit est gardé.
function Show-SurMesure([string]$Souci) {
    $s = $script:SurMesure
    $c = $Cartes[$s.Id]
    if (-not $c) { return }   # débranché entre-temps
    $s.Max = if ($c.Ecran.Native) { $c.Ecran.Native } else { Get-ResolutionEcran $c.Ecran }
    $s.MaxHz = ($c.Ecran.Resolutions | ForEach-Object { $_.Frequences } | Measure-Object -Maximum).Maximum
    if (-not $s.Voulue) { $l, $h = Split-Resolution $s.Max; $s.Voulue = @($l, $h, [math]::Min(200, $c.Ecran.Frequence)) }
    $s.Saisies = @((New-SaisieNombre 'Largeur' $s.Voulue[0]), (New-SaisieNombre 'Hauteur' $s.Voulue[1]), (New-SaisieNombre 'Fréquence en Hz' $s.Voulue[2]))
    $lignes = @(
        @{ Nom = 'Largeur'; Controle = $s.Saisies[0] }
        @{ Nom = 'Hauteur'; Controle = $s.Saisies[1] }
        @{ Nom = 'Fréquence'; Detail = 'En Hz.'; Controle = $s.Saisies[2]; Souci = $Souci }
        if ($s.Liste) { @{ Groupe = 'Déjà ajoutées' } }
        foreach ($r in $s.Liste) {
            $enCours = $r.Taille -eq (Get-ResolutionEcran $c.Ecran)
            @{
                Nom = Format-ModeEcran $r.Taille $r.Frequence
                Detail = if ($enCours) { 'Utilisée en ce moment : choisis-en une autre avant de l''enlever.' } else { '' }
                Controle = if (-not $enCours) { New-Bouton 'Enlever' $r { param($r) Close-Fiche; Invoke-SurMesure Remove-SurMesure $r.Taille $r.Frequence } }
            }
        }
    )
    Show-Fiche @{
        Titre = "Résolution sur mesure, $($s.Titre)"
        Texte = "Jusqu'à $(Format-Resolution $s.Max) et $($s.MaxHz) Hz. Le pilote AMD l'ajoute à la liste de Windows, ton image ne change pas encore : tu l'essaieras ensuite 15 secondes."
        Lignes = $lignes
        Valider = 'Ajouter'; Action = { Confirm-SurMesure }; Fermer = 'Annuler'
    }
    [void]$s.Saisies[0].Focus(); $s.Saisies[0].SelectAll()
}

function Confirm-SurMesure {
    $s = $script:SurMesure
    $s.Voulue = @($s.Saisies | ForEach-Object { $_.Text.Trim() })
    $l, $h, $hz = $s.Voulue | ForEach-Object { if ($_ -match '^\d{2,5}$') { [int]$_ } else { 0 } }
    $lMax, $hMax = Split-Resolution $s.Max
    $souci = if (-not $l -or -not $h -or -not $hz) { 'Écris trois nombres, par exemple 1720, 1080 et 144.' }
    elseif ($l -gt $lMax -or $h -gt $hMax) { "Ton écran a $(Format-Resolution $s.Max) points : pas plus." }
    elseif ($l -lt 800 -or $h -lt 600) { 'Au moins 800 × 600, sinon Windows devient inutilisable.' }
    elseif ($l % 2 -or $h % 2) { 'La largeur et la hauteur doivent être des nombres pairs.' }
    elseif ($hz -lt 24 -or $hz -gt $s.MaxHz) { "La fréquence va de 24 à $($s.MaxHz) Hz sur cet écran." }
    if ($souci) { return Show-SurMesure $souci }
    $taille = "${l}x$h"
    # Déjà dans la liste de Windows : rien à demander au pilote.
    if (@(Get-FrequencesResolution $Cartes[$s.Id].Ecran $taille | Where-Object { Test-MemeFrequence $_ $hz })) { return Select-SurMesure $taille $hz 'existe déjà' }
    Invoke-SurMesure Add-SurMesure $taille $hz
}

# $Fonction : Add-SurMesure ou Remove-SurMesure.
function Invoke-SurMesure([string]$Fonction, [string]$Taille, [int]$Frequence) {
    if ($script:Occupe -or $script:Essai) { return }
    $s = $script:SurMesure
    $s.Demande = @{ Ajout = $Fonction -eq 'Add-SurMesure'; Taille = $Taille; Frequence = $Frequence }
    Set-Statut "$($s.Titre) : le pilote AMD $(if ($s.Demande.Ajout) { 'ajoute' } else { 'enlève' }) $(Format-ModeEcran $Taille $Frequence)..."
    Read-Apart $Fonction { param($lecture)
        $s = $script:SurMesure; $d = $s.Demande
        $nom = Format-ModeEcran $d.Taille $d.Frequence
        if ($lecture.Erreur) {
            Set-Statut "$($s.Titre) : $($lecture.Erreur)"
            if ($d.Ajout) { Show-SurMesure "$($lecture.Erreur)$(if ($d.Frequence -gt 60) { ' Essaie une fréquence plus basse : le pilote AMD s''arrête parfois à 200 Hz.' })" }
            return
        }
        $s.Voulue = $null
        Update-Ecrans
        if (-not $d.Ajout) { return Set-Statut "$($s.Titre) : $nom est enlevée." }
        if (-not $lecture.Lu[-1]) { return Set-Statut "$nom est dans le pilote, mais Windows ne la propose pas encore. Redémarre le PC si elle n'apparaît pas dans le menu." }
        Select-SurMesure $d.Taille $d.Frequence 'est ajoutée'
    } @($s.Id, $s.Edid, $Taille, $Frequence)
}

# La résolution est là : elle attend « Appliquer les paramètres », comme n'importe quel choix.
function Select-SurMesure([string]$Taille, [int]$Frequence, [string]$Quoi) {
    $c = $Cartes[$script:SurMesure.Id]
    if (-not $c -or -not (Test-VueActive)) { return }
    Select-Resolution $c.Ecran.Id $Taille
    $hz = Get-FrequencesResolution $c.Ecran $Taille | Where-Object { Test-MemeFrequence $_ $Frequence } | Select-Object -First 1
    if ($hz) { Set-EnAttente Frequence $c.Ecran.Id $c.Titre $hz $c.Ecran.Frequence $c.Titre; Update-Carte $c }
    Set-Statut "$(Format-ModeEcran $Taille $Frequence) $Quoi. « Appliquer les paramètres » l'essaie 15 secondes."
}
