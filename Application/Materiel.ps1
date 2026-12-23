# Onglet Carte graphique : les réglages du pilote AMD ou NVIDIA (CarteGraphique.ps1). Chargé par Application.ps1.
# Les mises à jour du pilote sont dans OngletMaj.ps1.

$script:Carte = $null            # carte graphique et version du pilote
$LignesCarte = [ordered]@{}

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

# ------------------------------------------------------ Réglages de la carte ------

function Update-ReglagesCarte {
    Stop-Lectures Read-CarteReglee
    $options = @(); $erreur = ''
    if ($script:Carte.Marque -in 'AMD', 'NVIDIA') { try { $options = @(Read-OptionsCarte $script:Carte.Marque) } catch { $erreur = $_.Exception.GetBaseException().Message } }
    Show-ReglagesCarte $options $erreur
}

function Show-ReglagesCarte($Options, [string]$Erreur) {
    $marque = $script:Carte.Marque
    $UI.TitreCarte.Text = if ($marque -in 'AMD', 'NVIDIA') { "Réglages $marque" } else { 'Réglages de la carte graphique' }
    $logiciel = Get-LogicielCarte
    $UI.BoutonPilote.Visibility = if ($logiciel) { 'Visible' } else { 'Collapsed' }
    if ($logiciel) { $UI.BoutonPilote.Content = "Ouvrir $($logiciel.Nom)" }
    if ($marque -notin 'AMD', 'NVIDIA') { $UI.ListeCarte.Children.Clear(); $UI.TexteCarte.Text = 'Disponible seulement avec une carte AMD ou NVIDIA.'; return }

    $script:Options = $Options
    if ($Erreur) { $UI.ListeCarte.Children.Clear(); $LignesCarte.Clear(); $UI.TexteCarte.Text = $Erreur; return }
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
    if (-not $LignesCarte.Count) { $UI.TexteCarte.Text = 'Lecture des réglages de ta carte graphique...' }
    Read-Apart Read-CarteReglee { param($lecture)
        if ($lecture.Erreur) { throw $lecture.Erreur }
        $script:Carte = $lecture.Lu[0].Carte
        Show-ReglagesCarte $lecture.Lu[0].Options $lecture.Lu[0].Erreur
    }
}

function Connect-Materiel { $UI.BoutonPilote.Add_Click({ $l = Get-LogicielCarte; if ($l) { Open-Logiciel $l } }) }
