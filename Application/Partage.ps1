# Partager un profil : une ligne de texte à envoyer à un ami, qui la copie et clique sur « Importer un profil ». Chargé par Application.ps1.
#   OPTIMONOR1; nom=Fortnite; mode=jeu; souris=8000max; ecran1=240max,hdr0; energie=performances; lanceur=Epic; oui=ModeJeu; non=XboxEnregistrement; FIN
# « max » : c'était le maximum du matériel. Chez l'ami, ça devient son maximum à lui.
# Rien de personnel dedans : ni nom de PC, ni modèle d'écran, ni applis. Et un code reçu vient de quelqu'un d'autre : chaque valeur
# est comparée à ce qu'un profil a le droit de retenir, le reste est ignoré. Il ne peut donc pas toucher aux réglages de sécurité.

$FrequencesConnues = 125, 250, 500, 1000, 2000, 4000, 8000
$MotsEnergie = [ordered]@{ econome = @($ModesPuissance.Keys)[0]; equilibre = @($ModesPuissance.Keys)[1]; performances = @($ModesPuissance.Keys)[2] }
$MotsDuree = [ordered]@{ eteindre = 'Ecran'; veille = 'Veille' }

# Le presse-papiers est parfois tenu un instant par une autre appli. Les tests remplacent ces deux fonctions.
function Read-PressePapiers { foreach ($i in 1..5) { try { return [Windows.Clipboard]::GetText() } catch { Start-Sleep -Milliseconds 60 } }; '' }
function Set-PressePapiers([string]$Texte) { [Windows.Clipboard]::SetText($Texte) }

# Les écrans branchés, le principal d'abord, puis de gauche à droite : le même ordre chez tout le monde.
function Get-EcransOrdonnes { @($Cartes.Values | Where-Object { $_.Ecran.Principal }) + @($script:OrdreEcrans | ForEach-Object { $Cartes[$_] } | Where-Object { $_ -and -not $_.Ecran.Principal }) }
function Get-Maximum($Frequences) { ($Frequences | Measure-Object -Maximum).Maximum }

# ---------------------------------------------------------------- Partager ------

function Format-FrequenceCode([int]$Frequence, $Possibles) { "$Frequence$(if ($Possibles -and $Frequence -ge (Get-Maximum $Possibles)) { 'max' })" }

function ConvertTo-CodeProfil($Profil) {
    $parties = @('OPTIMONOR1', "nom=$(($Profil.Nom -replace '[\p{C};=\s]+', ' ').Trim())", "mode=$(if ($Profil.Mode -eq 'Jeu') { 'jeu' } else { 'bureau' })")
    if ($Profil.Souris.Frequence) { $parties += "souris=$(Format-FrequenceCode $Profil.Souris.Frequence $script:Souris.Frequences)" }
    $numero = 0
    foreach ($c in Get-EcransOrdonnes) {
        $numero++
        $e = $Profil.Ecrans.Liste | Where-Object { $_.Id -eq $c.Ecran.Id } | Select-Object -First 1
        $valeurs = @(if ($e.Frequence) { Format-FrequenceCode $e.Frequence $c.Ecran.Frequences }; if ($null -ne $e.Hdr) { "hdr$([int][bool]$e.Hdr)" })
        if ($valeurs) { $parties += "ecran$numero=$($valeurs -join ',')" }
    }
    foreach ($mot in $MotsDuree.Keys) { if ($d = $Profil.Alimentation[$MotsDuree[$mot]]) { $parties += "$mot=$(($d -split ',')[0])" } }   # sur un portable : la durée sur secteur
    if ($Profil.Alimentation.Mode) {
        $mot = $MotsEnergie.Keys | Where-Object { $MotsEnergie[$_] -eq $Profil.Alimentation.Mode }
        $parties += "energie=$(if ($mot) { $mot } else { 'performances' })"   # « Performances supérieures » n'existe que sur certains PC
    }
    if ($Profil.Lanceur) { $parties += "lanceur=$($Profil.Lanceur)" }
    if ($Profil.Reglages.Inclus) {
        foreach ($mot in @{ Nom = 'oui'; Etat = 'Active' }, @{ Nom = 'non'; Etat = 'Desactive' }) {
            $ids = @($Rangees.Keys | Where-Object { $Profil.Reglages.Etats[$_] -eq $mot.Etat -and (Test-ReglagePartage $Rangees[$_].Reglage) })
            if ($ids) { $parties += "$($mot.Nom)=$($ids -join ',')" }
        }
    }
    ($parties + 'FIN') -join '; '
}

function Show-Partage([string]$Mode) {
    if (-not $script:Souris) { Update-Souris }
    if (-not $Cartes.Count) { Show-Ecrans }
    $profil = Get-ProfilColonne $Mode
    $code = ConvertTo-CodeProfil $profil
    $lu = ConvertFrom-CodeProfil $code   # relu comme chez l'ami : ce qui s'affiche est ce qui part
    if ($lu.Erreur) { return Set-Statut "Le profil « $($profil.Nom) » ne règle encore rien : il n'y a rien à partager." }
    try { Set-PressePapiers $code } catch { return Set-Statut 'Le code n''a pas pu être copié : une autre appli utilise le presse-papiers. Réessaie.' }
    Set-Statut "Code du profil « $($profil.Nom) » copié."
    Show-Fiche @{
        Titre  = "Code du profil « $($profil.Nom) » copié"
        Texte  = 'Colle-le dans un message à ton ami. Chez lui : il copie ton message, puis « Importer un profil » dans l''onglet Profils d''Opti Monor. Voici ce que le code contient. Les applis à fermer, la résolution des écrans, Windows Update et les accès à distance n''y sont pas : à chacun de choisir.'
        Lignes = @($lu.Lignes | ForEach-Object { @{ Nom = $_.Nom; Controle = $_.Controle } })
    }
}

function New-Valeur([string]$Texte) { [Windows.Controls.TextBlock]@{ Text = $Texte; VerticalAlignment = 'Center'; Margin = '14,0,0,0' } }

# ---------------------------------------------------------------- Importer ------

# La fréquence d'ici qui ressemble le plus à celle du code : le maximum si c'en était un, sinon la même, sinon juste en dessous.
function Get-FrequenceProche([int]$Voulue, [bool]$Max, $Possibles) {
    if ($Max) { return Get-Maximum $Possibles }
    $dessous = @($Possibles | Where-Object { $_ -le $Voulue })
    if ($dessous) { Get-Maximum $dessous } else { ($Possibles | Measure-Object -Minimum).Minimum }
}
function New-LigneFrequence([string]$Nom, [int]$Code, [int]$Ici, [string]$Possible) {
    if ($Code -eq $Ici) { @{ Nom = $Nom; Controle = New-Valeur "$Ici Hz" } } else { @{ Nom = $Nom; Avant = "$Code Hz"; Apres = "$Ici Hz"; Detail = $Possible } }
}

# Le profil contenu dans un texte, adapté à ce PC : @{ Profil; Lignes; Ignores } ou @{ Erreur }.
function ConvertFrom-CodeProfil([string]$Texte) {
    $plat = $Texte.Substring(0, [math]::Min(20000, $Texte.Length)) -replace '\s+', ' '   # une messagerie peut couper la ligne en plusieurs
    if ($plat -notmatch 'OPTIMONOR(\d{1,3}) ?;(.*?); ?FIN\b') {
        return @{ Erreur = $(if ($plat -match 'OPTIMONOR\d') { 'Ce code est incomplet. Copie-le en entier, jusqu''à « FIN », puis recommence.' } else { 'Copie d''abord le code reçu (ou tout le message), puis reclique sur « Importer un profil ».' }) }
    }
    $version, $corps = [int]$matches[1], $matches[2]
    if ($version -gt 1) { return @{ Erreur = 'Ce code vient d''une version plus récente d''Opti Monor. Mets l''application à jour, puis recommence.' } }
    $code = @{}
    foreach ($p in $corps -split ';') { if ($p -match '^[\s>]*([a-z]+\d?)\s*=\s*(.*?)\s*$') { $code[$matches[1]] = $matches[2] } }
    $mode = switch ($code.mode) { 'jeu' { 'Jeu' } 'bureau' { 'Bureau' } }
    if (-not $mode) { return @{ Erreur = 'Ce code est abîmé : il ne dit pas s''il est pour le mode Jeu ou Bureautique.' } }

    $nom = ("$($code.nom)" -replace '[\p{C}]+', '').Trim()
    if ($nom.Length -gt 30) { $nom = $nom.Substring(0, 30).Trim() }
    if (-not $nom) { $nom = 'Profil reçu' }
    $profil = New-Profil $nom $mode
    $profil.Souris.Frequence = $NePasChanger
    $lignes = @(); $ignores = @()

    if ($code.souris -match '^(\d{3,4})(max)?$' -and [int]$matches[1] -in $FrequencesConnues) {
        $voulue, $max = [int]$matches[1], [bool]$matches[2]
        $ici = if ($script:Souris) { Get-FrequenceProche $voulue $max $script:Souris.Frequences } else { $voulue }
        $profil.Souris.Frequence = [int]$ici
        $lignes += New-LigneFrequence 'Souris' $voulue $ici $(if ($max) { 'Le maximum de ta souris.' } else { 'Le plus proche sur ta souris.' })
        if (-not $script:Souris) { $lignes[-1].Detail = 'Ta souris Logitech n''est pas détectée pour l''instant.' }
    }
    $ecrans = @(Get-EcransOrdonnes)
    foreach ($numero in 1..9) {
        if ("$($code["ecran$numero"])" -notmatch '^(?:(\d{2,3})(max)?)?,?(?:hdr([01]))?$' -or -not $matches[0]) { continue }
        $voulue, $max, $hdr = [int]$matches[1], [bool]$matches[2], $matches[3]
        $c = $ecrans[$numero - 1]
        if (-not $c) { $ignores += "un écran de plus que toi"; continue }
        $e = [pscustomobject]@{ Id = $c.Ecran.Id; Titre = $c.Titre; Resolution = $null; Frequence = $NePasChanger; Hdr = $null }
        if ($voulue) {
            $e.Frequence = [int](Get-FrequenceProche $voulue $max $c.Ecran.Frequences)
            $lignes += New-LigneFrequence $c.Titre $voulue $e.Frequence $(if ($max) { 'Le maximum de ton écran.' } else { 'Le plus proche sur ton écran.' })
        }
        if ($hdr -and $c.Ecran.HdrPossible) { $e.Hdr = $hdr -eq '1'; $lignes += @{ Nom = "$($c.Titre), HDR"; Controle = New-Valeur (Format-Hdr $e.Hdr) } }
        elseif ($hdr -eq '1') { $ignores += 'le HDR, que ton écran n''a pas' }
        $profil.Ecrans.Liste = @($profil.Ecrans.Liste) + $e
    }
    $ici = Get-Alimentation
    foreach ($mot in $MotsDuree.Keys) {
        if ("$($code[$mot])" -notmatch '^\d{1,5}$' -or [int]$code[$mot] -notin $DureesVeille) { continue }
        $cle = $MotsDuree[$mot]
        $profil.Alimentation[$cle] = if ($ici.Portable) { "$($code[$mot]),$(($ici[$cle] -split ',')[1])" } else { $code[$mot] }   # un portable garde sa durée sur batterie
        $lignes += @{ Nom = $NomsAlimentation[$cle]; Controle = New-Valeur (Format-Alimentation $cle $profil.Alimentation[$cle]) }
    }
    if ($code.energie -and $MotsEnergie.Contains($code.energie)) {
        $profil.Alimentation.Mode = $MotsEnergie[$code.energie]
        $lignes += @{ Nom = $NomsAlimentation.Mode; Controle = New-Valeur (Format-Alimentation Mode $profil.Alimentation.Mode) }
    }
    if ($code.lanceur -and $mode -eq 'Jeu') {
        $lanceur = Get-Lanceurs | Where-Object { $_.Id -eq $code.lanceur } | Select-Object -First 1
        if ($lanceur) { $profil.Lanceur = $lanceur.Id; $lignes += @{ Nom = 'Lanceur de jeux'; Controle = New-Valeur $lanceur.Nom } } else { $ignores += 'un lanceur de jeux inconnu' }
    }
    $absents = 0
    foreach ($mot in @{ Nom = 'oui'; Etat = 'Active'; Alerte = 'AlerteActiver' }, @{ Nom = 'non'; Etat = 'Desactive'; Alerte = 'AlerteDesactiver' }) {
        foreach ($id in @("$($code[$mot.Nom])" -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ } | Select-Object -Unique)) {
            $c = $Rangees[$id]
            if ($c.Reglage.HorsPartage) { $ignores += "« $($c.Reglage.Nom) », qu'un code ne peut pas changer"; continue }
            if (-not $c -or -not (Test-ReglageProfil $c.Reglage) -or $c.Lu -in 'Absent', 'Verrouille' -or $profil.Reglages.Etats[$id]) { $absents++; continue }
            $profil.Reglages.Etats[$c.Reglage.Id] = $mot.Etat
            $lignes += @{ Nom = $c.Reglage.Nom; Controle = New-Valeur (Format-EtatReglage $mot.Etat); Souci = $c.Reglage.($mot.Alerte) }
        }
    }
    if ($absents) { $ignores += $(if ($absents -gt 1) { "$absents réglages qui n'existent pas ici" } else { 'un réglage qui n''existe pas ici' }) }
    if (-not $lignes) { return @{ Erreur = 'Ce code ne contient rien que ton PC puisse utiliser.' } }
    @{ Profil = $profil; Lignes = $lignes; Ignores = @($ignores | Select-Object -Unique) }
}

function Import-Profil {
    if ($script:Occupe -or $script:Essai) { return }
    if (-not $script:Souris) { Update-Souris }
    if (-not $Cartes.Count) { Show-Ecrans }
    $lu = ConvertFrom-CodeProfil (Read-PressePapiers)
    if ($lu.Erreur) { return Set-Statut $lu.Erreur }
    $nom = $lu.Profil.Nom
    for ($i = 2; Get-ErreurNom $lu.Profil.Nom $lu.Profil.Mode; $i++) { $lu.Profil.Nom = "$nom ($i)" }   # le tien reste comme il est
    $script:ProfilRecu = $lu.Profil
    Set-Statut ''
    Show-Fiche @{
        Titre   = "Ajouter le profil « $($lu.Profil.Nom) »"
        Texte   = "Pour le mode $($NomsModes[$lu.Profil.Mode]). $(if (-not (Read-Barre).Jeux) { 'Rien ne change sur ton PC tant que tu ne l''appliques pas.' } else { "Rien ne change tout de suite. Comme « Changer de profil tout seul » est activé, il s'appliquera $(if ($lu.Profil.Mode -eq 'Jeu') { 'au prochain jeu que tu ouvriras' } else { 'quand ton jeu se fermera' })." })$(if ($lu.Ignores) { " Laissé de côté : $($lu.Ignores -join ', ')." })"
        Lignes  = $lu.Lignes
        Valider = 'Ajouter ce profil'
        Action  = { Add-ProfilRecu }
        Fermer  = 'Annuler'
    }
}

function Add-ProfilRecu {
    $profil = $script:ProfilRecu
    $profil.Date = (Get-Date).ToString('s')
    $script:Profils.Liste += $profil
    $script:Profils.Choix[$profil.Mode] = $profil.Id
    Save-Profils
    Update-Profils
    Set-Statut "Profil « $($profil.Nom) » ajouté et choisi : $(if ($profil.Mode -eq (Get-ModeActuel)) { 'clique sur « Appliquer maintenant » pour l''utiliser.' } else { "il s'appliquera en passant en mode $($NomsModes[$profil.Mode])." })"
}

function Connect-Partage { $UI.BoutonImporter.Add_Click({ Import-Profil }) }
