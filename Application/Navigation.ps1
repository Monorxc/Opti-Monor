# Retour et avancer : les deux petites flèches en haut de la page, Alt + ← et Alt + →, ou les boutons de côté de la souris.
# Comme dans un navigateur : ouvrir un onglet après un retour oublie ceux qui suivaient.

$Visites = [Collections.Generic.List[object]]::new()   # les onglets ouverts, dans l'ordre. Mots : ce qui était cherché, pour retrouver les résultats
$MaximumVisites = 50
$script:Visite = -1                                    # celle où on est

function Save-Mots { if ($script:Visite -ge 0 -and $Visites[$script:Visite].Onglet -eq 'OngletRecherche') { $Visites[$script:Visite].Mots = $UI.ChampRecherche.Text.Trim() } }

# Appelé à chaque changement d'onglet, avant que le champ de recherche se vide.
function Add-Visite([string]$Onglet) {
    if ($script:Visite -lt 0 -or $Visites[$script:Visite].Onglet -ne $Onglet) {   # sinon, c'est Move-Visite qui vient de l'ouvrir
        Save-Mots
        if ($script:Visite -gt 0 -and $Visites[$script:Visite].Mots -eq '') { $script:Visite-- }   # une recherche effacée ne compte pas
        $Visites.RemoveRange($script:Visite + 1, $Visites.Count - $script:Visite - 1)
        if ($script:Visite -lt 0 -or $Visites[$script:Visite].Onglet -ne $Onglet) { $Visites.Add(@{ Onglet = $Onglet; Mots = $null }) }
        if ($Visites.Count -gt $MaximumVisites) { $Visites.RemoveAt(0) }
        $script:Visite = $Visites.Count - 1
    }
    Update-Trajet
}

# $Pas : -1 pour revenir, 1 pour avancer.
function Move-Visite([int]$Pas) {
    $rang = $script:Visite + $Pas
    if ($rang -lt 0 -or $rang -ge $Visites.Count -or $UI.Fiche.Visibility -eq 'Visible') { return }
    Save-Mots
    $script:Visite = $rang
    $vers = $Visites[$rang]
    if ($vers.Mots) { $avant = $script:Affichage; $script:Affichage = $true; $UI.ChampRecherche.Text = $vers.Mots; $script:Affichage = $avant }
    $UI[$vers.Onglet].IsChecked = $true
}

# Une flèche qui ne mène nulle part est grisée. Au survol, elle dit où elle va.
function Update-Trajet {
    foreach ($b in @('BoutonRetour', -1, 'Retour', '←'), @('BoutonAvancer', 1, 'Avancer', '→')) {
        $rang = $script:Visite + $b[1]
        $vers = if ($rang -ge 0 -and $rang -lt $Visites.Count) { $Visites[$rang].Onglet }
        $UI[$b[0]].IsEnabled = [bool]$vers
        $UI[$b[0]].ToolTip = if ($vers) { "$($b[2]) : $(Get-NomOnglet $vers) (Alt + $($b[3]))" }
    }
}

function Connect-Navigation {
    $UI.BoutonRetour.Add_Click({ Move-Visite -1 })
    $UI.BoutonAvancer.Add_Click({ Move-Visite 1 })
    $Fenetre.Add_PreviewKeyDown({ param($source, $e)
            if ($e.Key -ne 'System' -or [Windows.Input.Keyboard]::Modifiers -ne 'Alt') { return }
            if ($e.SystemKey -eq 'Left') { $e.Handled = $true; Move-Visite -1 } elseif ($e.SystemKey -eq 'Right') { $e.Handled = $true; Move-Visite 1 }
        })
    $Fenetre.Add_PreviewMouseDown({ param($source, $e)
            if ($e.ChangedButton -eq 'XButton1') { $e.Handled = $true; Move-Visite -1 } elseif ($e.ChangedButton -eq 'XButton2') { $e.Handled = $true; Move-Visite 1 }
        })
}
