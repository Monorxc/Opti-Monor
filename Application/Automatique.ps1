# Changer de profil tout seul : quand un jeu s'ouvre, son profil s'applique ; quand il se ferme, la Bureautique revient. Chargé par Application.ps1.
# Batteries.exe voit les jeux s'ouvrir (Lanceur\Jeux.cs) et laisse une demande. L'application ouverte s'en charge ; sinon, il la lance
# sans fenêtre le temps d'appliquer. Rien qui demande une autorisation : Windows la réclamerait en plein lancement du jeu.

$FichierJeux = Join-Path $Donnees 'jeux.json'              # { Trouves : les jeux, Choix : clé -> profil, Ajoutes : choisis à la main }
$FichierJeuxTrouves = Join-Path $Donnees 'jeux-trouves.json'   # écrit par Jeux.ps1, lu une fois
$FichierVeille = Join-Path $Donnees 'automatique.json'     # ce que Batteries.exe surveille
$FichierDemande = Join-Path $Donnees 'demande.json'
$FichierPartie = Join-Path $Donnees 'partie.json'          # { Nom, Profil, Date, Essais } : appliqué tout seul, à défaire quand le jeu se ferme
$FichierAnnonce = Join-Path $Donnees 'annonce.json'
$FichierRaccourci = Join-Path $Donnees 'raccourci.json'
$script:ChoixJeux = $null
$script:RechercheJeux = $null
$script:DerniereVeille = ''
$EssaisRetour = 3   # tant que partie.json est là, Batteries.exe redemande le retour : au bout d'une minute, puis de deux
$LignesAutomatique = @{}

# -------------------------------------------------------- Quel jeu, quel profil ------

function Get-ChoixJeux {
    if (-not $script:ChoixJeux) {
        $lu = Read-JsonGarde $FichierJeux
        $script:ChoixJeux = @{ Trouves = @($lu.Trouves | Where-Object { $_.Motif }); Choix = ConvertTo-Table $lu.Choix; Ajoutes = @($lu.Ajoutes | Where-Object { $_.Chemin }) }
    }
    $script:ChoixJeux
}
function Save-ChoixJeux { Write-Json $FichierJeux $script:ChoixJeux -Garder; Save-Veille }

# Id d'un profil, 'aucun', ou vide pour « celui choisi pour le mode Jeu ». Sans choix : le premier profil fait pour son lanceur.
function Get-ProfilDuJeu($Jeu) {
    $choix = (Get-ChoixJeux).Choix[$Jeu.Cle]
    if ($null -ne $choix -and ($choix -in 'aucun', '' -or @(Get-ProfilsMode Jeu | Where-Object { $_.Id -eq $choix }))) { return $choix }
    if ($Jeu.Lanceur -eq 'aucun') { return 'aucun' }   # une appli vendue sur Steam, pas un jeu
    Get-ProfilLanceur $Jeu.Lanceur
}
function Get-ProfilLanceur([string]$Lanceur) { if ($Lanceur) { "$(@(Get-ProfilsMode Jeu | Where-Object { $_.Lanceur -eq $Lanceur })[0].Id)" } else { '' } }

# Ce que Batteries.exe doit reconnaître. Écrit seulement si quelque chose a changé.
function Save-Veille {
    if (-not (Read-Barre).Jeux) { return }
    $regles = @(foreach ($j in (Get-ChoixJeux).Trouves) { [ordered]@{ Nom = $j.Nom; Motif = $j.Motif; Profil = Get-ProfilDuJeu $j } })
    # Les bibliothèques Steam entières, en dernier : un jeu installé plus tard est reconnu sans rouvrir l'application.
    $steam = Get-ProfilLanceur Steam
    $regles += @(foreach ($b in Get-BibliothequesSteam) { [ordered]@{ Nom = '*'; Motif = "$b\steamapps\common\*"; Profil = $steam } })
    $texte = ConvertTo-Json -InputObject @{ Jeux = $regles } -Depth 4 -Compress
    if ($texte -eq $script:DerniereVeille -and [IO.File]::Exists($FichierVeille)) { return }
    Write-Json $FichierVeille @{ Jeux = $regles }
    $script:DerniereVeille = $texte
}

# Cherche les jeux installés sans figer la fenêtre : lire les disques peut prendre quelques secondes.
function Update-Jeux([scriptblock]$Ensuite) {
    $script:SuiteJeux = $Ensuite
    if ($script:RechercheJeux) { return }
    try {
        $script:RechercheJeux = Start-Fond 'Jeux.ps1' "-Chercher -Vers `"$FichierJeuxTrouves`"" {
            param($ok)
            $script:RechercheJeux = $null
            $lus = Read-Json $FichierJeuxTrouves
            [IO.File]::Delete($FichierJeuxTrouves)
            if ($ok -and $lus) { (Get-ChoixJeux).Trouves = @($lus.Jeux | Where-Object { $_.Motif }); Save-ChoixJeux }
            Update-LignesAutomatique
            if ($script:SuiteJeux) { & $script:SuiteJeux }
        } 40
    }
    catch { Write-Erreur $_ }
}

# ----------------------------------------------------------------- Demandes ------

# Abîmée par un arrêt brusque du PC : il reste quand même la Bureautique à remettre, une fois.
function Read-Partie {
    if (-not [IO.File]::Exists($FichierPartie)) { return }
    $partie = Read-Json $FichierPartie
    if ($partie.Nom) { $partie } else { [pscustomobject]@{ Nom = 'Le jeu'; Profil = 'Jeu'; Date = [IO.File]::GetLastWriteTime($FichierPartie).ToString('s'); Essais = $EssaisRetour - 1 } }
}
function Clear-Partie { if ([IO.File]::Exists($FichierPartie)) { [IO.File]::Delete($FichierPartie) } }

# Prend la demande laissée par Batteries.exe, s'il y en a une.
function Invoke-Demande {
    if ($script:Occupe -or $script:Essai -or ($script:Passage -and ([datetime]::Now - $script:Passage.Heure).TotalSeconds -lt 60)) { return }   # elle attend
    $d = Read-Json $FichierDemande
    [IO.File]::Delete($FichierDemande)
    if (-not $d.Nom) { return }
    Update-Mode
    if ($script:EnJeu) { if ($d.Sens -eq 'Fin') { Clear-Partie }; return }   # le mode Jeu a été choisi à la main : son profil reste
    if ($d.Sens -eq 'Jeu') {
        $profil = Get-ProfilsMode Jeu | Where-Object { $_.Id -eq $d.Profil } | Select-Object -First 1
        if (-not $profil) { $profil = Get-ProfilChoisi Jeu }
        Write-Json $FichierPartie @{ Nom = "$($d.Nom)"; Profil = $profil.Nom; Date = (Get-Date).ToString('s') }
        Start-Profil $profil "$($d.Nom) est ouvert." -Jeu $d.Nom
    }
    elseif ($partie = Read-Partie) {
        # L'essai est compté avant, et la partie effacée seulement une fois tout remis : juste après un redémarrage, G HUB n'est pas encore prêt.
        $essais = 1 + $partie.Essais
        if ($essais -gt $EssaisRetour) { return Clear-Partie }
        Write-Json $FichierPartie @{ Nom = $partie.Nom; Profil = $partie.Profil; Date = $partie.Date; Essais = $essais }
        Start-Profil (Get-ProfilChoisi Bureau) "$($d.Nom) est fermé." -Jeu $d.Nom
    }
}

function Format-Partie($Partie) {
    if ($Partie.Essais) { "$($Partie.Nom) est fermé, mais tout n'est pas encore remis : nouvel essai dans une minute ou deux." }
    else { "$($Partie.Nom) est ouvert : le profil « $($Partie.Profil) » s'est appliqué tout seul." }
}

# Ce qui demande une autorisation est retiré du changement, et rendu : @{ Id; Voulu } par réglage qui aurait changé.
function Remove-ReglagesAdmin($Cible) {
    Get-DemandesReglages $Cible.Reglages | Where-Object { $Rangees[$_.Id].Reglage.Admin }
    foreach ($id in @($Cible.Reglages.Keys)) { if ($Rangees[$id].Reglage.Admin) { $Cible.Reglages.Remove($id) } }
}

# Le bilan d'un changement fait tout seul : « Voir le dernier changement » sur l'accueil, et une notification s'il a vraiment changé quelque chose.
function Complete-Automatique($Passage, $Faits, $Rates) {
    $partie = if ($Passage.Profil.Mode -eq 'Bureau') { Read-Partie }
    $encore = $partie -and $partie.Essais -and $partie.Essais -lt $EssaisRetour -and $Rates -and $Passage.ARefaire
    if ($partie -and -not $encore) { Clear-Partie }
    $laisses = @($Passage.Laisses | ForEach-Object { $Rangees[$_.Id].Reglage.Nom })
    $texte = "$($Passage.Debut)$(if ($laisses) { " Pas changé, car Windows aurait demandé ton autorisation : $($laisses -join ', ')." })"
    if ($Passage.Lignes -or $laisses) { Save-Dernier @{ Titre = "Profil « $($Passage.Profil.Nom) » appliqué"; Texte = $texte; Onglets = @(@{ Nom = 'Réglages'; Icone = $IconesParties.Reglages; Lignes = $Passage.Lignes; Vide = 'Rien à changer : tout était déjà en place.' }) } }
    $manques = @(if (-not $encore) { $Rates | ForEach-Object { $_.Nom } | Select-Object -Unique })
    $phrases = @(
        if ($Faits) { "$(@($Faits | Select-Object -First 3 | ForEach-Object { "$($_.Nom) : $($_.Apres)" }) -join ', ')$(if ($Faits.Count -gt 3) { "... ($($Faits.Count) changements)" })." }
        if ($manques) { "Pas changé : $($manques -join ', ')." }
        Get-TexteAbimes
    )
    if (-not $phrases) { return }
    try {
        if ($Passage.Profil.Mode -eq 'Jeu') { Write-Json $FichierAnnonce @{ Titre = "$($Passage.Jeu) : profil « $($Passage.Profil.Nom) »"; Texte = $phrases -join ' ' } }
        else { Write-Json $FichierAnnonce @{ Titre = "$($Passage.Jeu) est fermé"; Texte = "Profil « $($Passage.Profil.Nom) » : $($phrases -join ' ')" } }
    }
    catch { Write-Erreur $_ }
}

# Ce qui a été choisi dans le menu de l'icône d'Opti Monor (Lanceur\Raccourcis.cs). Oublié au bout de deux minutes : personne ne s'y attend plus.
function Invoke-Raccourci {
    if (([datetime]::UtcNow - [IO.File]::GetLastWriteTimeUtc($FichierRaccourci)).TotalMinutes -gt 2) { return [IO.File]::Delete($FichierRaccourci) }
    if ($script:Occupe -or $script:Essai) { return }   # il attend
    $action = (Read-Json $FichierRaccourci).Action
    [IO.File]::Delete($FichierRaccourci)
    switch ($action) {
        { $_ -in 'Jeu', 'Bureau' } { Update-Mode; $UI.OngletAccueil.IsChecked = $true; Show-Passage $action }
        'MisesAJour' { $UI.OngletMateriel.IsChecked = $true; Start-Recherche $false }
        'Icone' { $UI.OngletBarreTaches.IsChecked = $true }
    }
}

# Lancée par Batteries.exe avec « Opti Monor.exe automatique » : aucune fenêtre, et elle se ferme dès que c'est fait.
function Start-SansFenetre {
    $cadre = [Windows.Threading.DispatcherFrame]::new()
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(100); Tag = @{ Cadre = $cadre; Fin = [datetime]::Now.AddSeconds(40) } }
    $minuteur.Add_Tick({ param($source)
            $fini = [datetime]::Now -gt $source.Tag.Fin
            if (-not $fini -and ($script:Occupe -or $script:Passage)) { return }
            if (-not $fini -and [IO.File]::Exists($FichierDemande)) { return Invoke-Demande }
            $source.Stop()
            $source.Tag.Cadre.Continue = $false
        })
    $minuteur.Start()
    [Windows.Threading.Dispatcher]::PushFrame($cadre)
}

# ------------------------------------------------------------------ Onglet ------

function Set-Automatique([bool]$Actif) {
    $b = Read-Barre
    $b.Jeux = $Actif
    try {
        Save-Barre $b
        Set-Demarrage (Test-DemarrageVoulu $b)
        if ($Actif) { Save-Veille; Start-Logos; Update-Jeux }
        elseif (Read-Partie) { Clear-Partie; Start-Profil (Get-ProfilChoisi Bureau) 'Changement automatique coupé.' }
        Set-Statut $(if ($Actif) { 'Le profil d''un jeu s''appliquera à son ouverture, même quand Opti Monor est fermé.' } else { 'Les profils ne changent plus tout seuls.' })
    }
    catch { Set-Statut "Ce choix n'a pas pu être enregistré : $($_.Exception.Message)" }
    Update-LignesAutomatique
}

function Get-OptionsJeu {
    @{ Texte = 'Profil Jeu choisi'; Valeur = '' }
    foreach ($p in Get-ProfilsMode Jeu) { @{ Texte = "Profil « $($p.Nom) »"; Valeur = $p.Id } }
    @{ Texte = 'Ne rien changer'; Valeur = 'aucun' }
}

function Set-ProfilDuJeu($Jeu, [string]$Profil) { (Get-ChoixJeux).Choix[$Jeu.Cle] = $Profil; Save-ChoixJeux; Update-LignesAutomatique }

function Show-ChoixJeux {
    $options = @(Get-OptionsJeu)
    $jeux = @((Get-ChoixJeux).Trouves | Sort-Object @{ Expression = { $_.Lanceur -eq 'aucun' } }, Nom)
    Show-Fiche @{
        Titre       = 'Le profil de chaque jeu'
        Texte       = 'Jeux trouvés avec Steam, Epic Games, Riot Games et Windows. « Profil Jeu choisi » : celui qui est sélectionné dans l''onglet Profils au moment où le jeu s''ouvre.'
        Lignes      = @(foreach ($j in $jeux) { @{ Nom = $j.Nom; Controle = New-Choix "Profil pour $($j.Nom)" $options (Get-ProfilDuJeu $j) $j { param($jeu, $valeur) Set-ProfilDuJeu $jeu $valeur } 230 } })
        Vide        = 'Aucun jeu trouvé pour l''instant. Ouvre un jeu une fois : Windows le reconnaîtra. Tu peux aussi l''ajouter toi-même.'
        Autre       = 'Ajouter un jeu'
        ActionAutre = { Add-JeuAjoute }
    }
}

# Les tests remplacent cette fenêtre de Windows.
function Select-Programme {
    $choix = [Microsoft.Win32.OpenFileDialog]@{ Title = 'Choisis le programme du jeu'; Filter = 'Programmes (*.exe)|*.exe'; CheckFileExists = $true }
    if ($choix.ShowDialog($Fenetre)) { $choix.FileName }
}
function Add-JeuAjoute {
    $exe = Select-Programme
    if (-not $exe) { return Show-ChoixJeux }
    $c = Get-ChoixJeux
    $deja = $c.Trouves | Where-Object { Test-MotifJeu $exe $_.Motif } | Select-Object -First 1
    if ($deja) { Show-ChoixJeux; return Set-Statut "$($deja.Nom) est déjà dans la liste." }
    $c.Ajoutes = @($c.Ajoutes) + [pscustomobject]@{ Nom = Get-NomJeu $exe; Chemin = $exe }
    $c.Trouves = @($c.Trouves) + (New-Jeu "exe:$((ConvertTo-Motif $exe).ToLower())" $c.Ajoutes[-1].Nom '' (ConvertTo-Motif $exe))
    Save-ChoixJeux
    Update-LignesAutomatique
    Show-ChoixJeux
    Set-Statut "$($c.Ajoutes[-1].Nom) ajouté."
}

function Update-LignesAutomatique {
    if (-not $LignesAutomatique.Count) { return }
    $actif = [bool](Read-Barre).Jeux
    $avant = $script:Affichage; $script:Affichage = $true; $LignesAutomatique.Actif.Bascule.IsChecked = $actif; $script:Affichage = $avant
    $trouves = @((Get-ChoixJeux).Trouves | Where-Object { $_.Lanceur -ne 'aucun' })
    Set-Detail $LignesAutomatique.Jeux $(if (-not $trouves -and $script:RechercheJeux) { 'Recherche des jeux installés...' }
        elseif ($trouves) { "$($trouves.Count) jeux trouvés. Fortnite, Steam et Riot Games appellent le profil fait pour eux ; les autres, le profil Jeu choisi." }
        else { 'Aucun jeu trouvé pour l''instant.' })
    $partie = Read-Partie
    $LignesAutomatique.Partie.Bloc.Visibility = if ($partie) { 'Visible' } else { 'Collapsed' }
    if ($partie) { Set-Detail $LignesAutomatique.Partie $(if ($partie.Essais) { Format-Partie $partie } else { "$($partie.Nom) est ouvert : profil « $($partie.Profil) » en place depuis $('{0:HH:mm}' -f [datetime]$partie.Date)." }) }
}

function Show-Automatique { Update-LignesAutomatique; if ((Get-Date) -gt $script:ProchaineRecherche) { $script:ProchaineRecherche = (Get-Date).AddMinutes(10); Update-Jeux } }

function Connect-Automatique {
    $script:ProchaineRecherche = [datetime]::MinValue
    $bascule = New-Bascule 'Changer de profil tout seul au lancement d''un jeu' $false $null { param($rien, $actif) Set-Automatique $actif }
    $LignesAutomatique.Actif = New-Ligne 'Changer de profil tout seul' 'Quand un jeu s''ouvre, son profil s''applique : souris, écrans, alimentation et réglages Windows. Quand il se ferme, ton profil Bureautique revient. Les applis et les services ne bougent pas : pour ça, passe en mode Jeu.' $bascule
    $LignesAutomatique.Actif.Bascule = $bascule
    $LignesAutomatique.Jeux = New-Ligne 'Le profil de chaque jeu' '' (New-Bouton 'Choisir' $null { Show-ChoixJeux })
    $LignesAutomatique.Partie = New-Ligne 'En ce moment' ''
    foreach ($nom in 'Actif', 'Jeux', 'Partie') { [void]$UI.ListeAutomatique.Children.Add($LignesAutomatique[$nom].Bloc) }
}

# Tant que la fenêtre est ouverte, c'est elle qui répond à Batteries.exe.
function Start-Ecoute {
    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(1) }
    $minuteur.Add_Tick({
            if ([IO.File]::Exists($FichierRaccourci)) { Invoke-Raccourci }
            if ([IO.File]::Exists($FichierDemande)) { Invoke-Demande; Update-LignesAutomatique }
        })
    $minuteur.Start()
    if ([IO.File]::Exists($FichierRaccourci)) { Invoke-Raccourci }   # l'icône vient de l'ouvrir
    if ((Read-Barre).Jeux) { Update-Jeux }
}
