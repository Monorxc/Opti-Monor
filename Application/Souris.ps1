# Onglet Souris : choisir la fréquence (polling rate) et les DPI d'une souris Logitech.
# Chargé par Application.ps1. Passe par l'agent G HUB, comme sa propre interface : le préréglage de
# sensibilité du profil G HUB actif est mis à jour. Changer la fréquence ne touche pas aux DPI, et inversement.
# Même méthode que le script indépendant du dossier SOURIS, qui ne règle que la fréquence.

$PortGHub = 9010
$ExeGHub = Join-Path $env:ProgramFiles 'LGHUB\system_tray\lghub_system_tray.exe'
$DpiHabituels = 400, 800, 1200, 1600, 2400, 3200
$script:SocketGHub = $null
$script:NumeroGHub = 0
$script:Souris = $null         # dernière souris lue
$script:EtatSouris = ''        # vide tant qu'elle n'a pas été lue, puis Prete, Ferme (G HUB pas lancé), SansGHub (pas installé), Absente (en veille), Muette (G HUB ne répond pas)

# --------------------------------------------------- Dialogue avec G HUB ------

# Instantané : essayer de se connecter à un port fermé figerait la fenêtre deux secondes.
function Test-GHub {
    [bool]([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq $PortGHub })
}

function Invoke-GHub([string]$Verbe, [string]$Chemin, $Contenu) {
    $jeton = [Threading.CancellationToken]::None
    $script:NumeroGHub++
    $id = "optimonor-$($script:NumeroGHub)"
    $message = @{ msgId = $id; verb = $Verbe; path = $Chemin }
    if ($Contenu) { $message.payload = $Contenu }
    $octets = [Text.Encoding]::UTF8.GetBytes(($message | ConvertTo-Json -Depth 20 -Compress))
    if (-not $script:SocketGHub.SendAsync([ArraySegment[byte]]$octets, 'Text', $true, $jeton).Wait(2000)) { throw 'G HUB ne répond pas.' }

    # G HUB envoie aussi des notifications : on attend la réponse à NOTRE message.
    $limite = [datetime]::Now.AddSeconds(3)
    $tampon = New-Object byte[] 65536
    while ([datetime]::Now -lt $limite) {
        $flux = New-Object IO.MemoryStream
        do {
            $lecture = $script:SocketGHub.ReceiveAsync([ArraySegment[byte]]$tampon, $jeton)
            if (-not $lecture.Wait(3000)) { throw 'G HUB ne répond pas.' }
            $flux.Write($tampon, 0, $lecture.Result.Count)
        } until ($lecture.Result.EndOfMessage)
        $reponse = [Text.Encoding]::UTF8.GetString($flux.ToArray()) | ConvertFrom-Json
        if ($reponse.msgId -ne $id) { continue }
        if ($reponse.result.code -ne 'SUCCESS') { throw "G HUB a refusé la demande ($($reponse.result.code))." }
        return $reponse.payload
    }
    throw 'G HUB ne répond pas.'
}

# Ouvre une connexion le temps de $Action.
function Use-GHub([scriptblock]$Action) {
    $script:SocketGHub = New-Object Net.WebSockets.ClientWebSocket
    try {
        $script:SocketGHub.Options.AddSubProtocol('json')
        $script:SocketGHub.Options.SetRequestHeader('Origin', 'file://')
        $script:SocketGHub.Options.Proxy = $null   # il est sur ce PC : sinon Windows cherche d'abord comment sortir sur Internet
        if (-not $script:SocketGHub.ConnectAsync([Uri]"ws://127.0.0.1:$PortGHub", [Threading.CancellationToken]::None).Wait(2000)) { throw 'G HUB ne répond pas.' }
        & $Action
    }
    finally { $script:SocketGHub.Dispose() }
}

function Get-CarteGHub([string]$Id) { Invoke-GHub GET '/card' @{ '@type' = 'type.googleapis.com/logi.protocol.cards.Card.Id'; id = $Id } }

# Préréglage de sensibilité du profil G HUB actif, celui que montre G HUB.
function Get-PrereglageGHub([string]$Prefixe) {
    $actif = (Invoke-GHub GET '/profile/active').id
    $profil = (Invoke-GHub GET '/profiles').profiles | Where-Object { $_.id -eq $actif }
    $emplacement = $profil.assignments | Where-Object { $_.slotId -eq "${Prefixe}_mouse_sensitivity" }
    if (-not $emplacement.cardId) { return }
    $id = (Get-CarteGHub $emplacement.cardId).mouseSensitivity.presetId
    if ($id) { Get-CarteGHub $id }
}

# Les DPI du moment et ceux que la souris accepte : @{ Dpi; Zones = @{ Min; Max; Pas } }. Une partie des souris a des pas plus larges en montant.
function Read-DpiGHub([string]$Id) {
    $actuel = Invoke-GHub GET "/mouse/$Id/dpi"
    $infos = (Invoke-GHub GET "/mouse/$Id/info").dpiInfo
    $zones = @(if ($infos.ranges.rangesX) { $infos.ranges.rangesX.PSObject.Properties | ForEach-Object { $_.Value } } elseif ($infos.range) { $infos.range }
        else { @($infos.values.valuesX) + @($infos.levels.levels) | Where-Object { $_ } | ForEach-Object { [pscustomobject]@{ min = $_; max = $_; steps = 1 } } })
    @{ Dpi = [int]$actuel.dpi; Zones = @($zones | ForEach-Object { @{ Min = [int]$_.min; Max = [int]$_.max; Pas = [math]::Max(1, [int]$_.steps) } } | Sort-Object { $_.Min }) }
}

# Change le niveau de DPI en cours dans un préréglage de G HUB. $true si une case a été trouvée. Un niveau déjà dans la liste est seulement choisi : les autres restent.
function Set-DpiPrereglage($Reglages, [int]$Avant, [int]$Niveau, [int]$Dpi) {
    $table = $Reglages.advancedDpiTable
    if ($table.entries) {
        $cases = @($table.entries.PSObject.Properties | Where-Object { -not $_.Value.disabled })
        $case = @($cases | Where-Object { $_.Name -eq "$Niveau" -and $_.Value.dpi -eq $Avant }) + @($cases | Where-Object { $_.Name -eq "$($table.defaultIndex)" }) | Select-Object -First 1
        if (-not $case) { return $false }
        foreach ($champ in 'dpi', 'dpiX', 'dpiY') { if ($null -ne $case.Value.$champ) { $case.Value.$champ = $Dpi } }
        return $true
    }
    $table = $Reglages.dpiTable   # souris plus anciennes : une simple liste
    if ($Avant -notin $table.levels) { return $false }
    if ($Dpi -notin $table.levels) { $table.levels = @($table.levels | ForEach-Object { if ($_ -eq $Avant) { $Dpi } else { $_ } } | Sort-Object -Unique) }
    foreach ($champ in 'defaultDpi', 'shiftDpi', 'activeDpi') { if ($table.$champ -eq $Avant) { $table.$champ = $Dpi } }
    $true
}

# ------- Les trois seuls points de contact avec la souris : les tests les remplacent ------

# $null si aucune souris Logitech n'est allumée.
function Read-Souris {
    Use-GHub {
        $s = (Invoke-GHub GET '/devices/list').deviceInfos | Where-Object { $_.deviceType -eq 'MOUSE' -and $_.state -eq 'ACTIVE' } | Select-Object -First 1
        if (-not $s) { return }
        $listes = Invoke-GHub GET "/report_rate/$($s.id)/report_rate_list"
        $actuel = Invoke-GHub GET "/report_rate/$($s.id)/report_rate"
        # Souris sans fil : c'est la fréquence sans fil qui se règle, même quand le câble de charge est branché.
        $sansFil = [bool]($s.hasWirelessInterface -and $listes.wirelessRates)
        $dpi = try { Read-DpiGHub $s.id } catch { @{ Dpi = 0; Zones = @() } }   # souris qui ne les donne pas : la fréquence reste réglable
        [pscustomobject]@{
            Id         = $s.id
            Prefixe    = $s.slotPrefix
            Nom        = $s.displayName
            SansFil    = $sansFil
            Branchee   = $sansFil -and $s.connectionType -ne 'WIRELESS'
            Integree   = [bool]$s.onboardMode
            Frequence  = [int]$(if ($sansFil) { $actuel.wirelessRate } else { $actuel.value })
            Frequences = [int[]]@($(if ($sansFil) { $listes.wirelessRates } else { $listes.rates }) | Sort-Object)
            Dpi        = $dpi.Dpi
            ZonesDpi   = $dpi.Zones
        }
    }
}

# Change les DPI du niveau en cours, ou lève une erreur. Rien ne reste à moitié : sans réponse de la souris, G HUB retrouve l'ancienne valeur.
function Set-DpiSouris($Souris, [int]$Dpi) {
    Use-GHub {
        $chemin = "/mouse/$($Souris.Id)/dpi"
        $avant = Invoke-GHub GET $chemin
        if ($avant.dpi -eq $Dpi) { return }
        $prereglage = Get-PrereglageGHub $Souris.Prefixe
        if (-not $prereglage.mouseSettings -or $prereglage.readOnly) { throw 'Ton préréglage G HUB n''est pas modifiable : change les DPI dans G HUB.' }
        $intact = Get-CarteGHub $prereglage.id
        if (-not (Set-DpiPrereglage $prereglage.mouseSettings $avant.dpi $avant.dpiIndex $Dpi)) { throw 'G HUB n''a pas donné les DPI de cette souris : change-les dans G HUB.' }
        [void](Invoke-GHub SET '/card' $prereglage)
        for ($i = 0; $i -lt 15 -and (Invoke-GHub GET $chemin).dpi -ne $Dpi; $i++) { Start-Sleep -Milliseconds 80 }
        $obtenus = (Invoke-GHub GET $chemin).dpi
        if ($obtenus -eq $Dpi) { return }
        [void](Invoke-GHub SET '/card' $intact)
        throw "La souris est restée à $obtenus DPI."
    }
}

# Renvoie une remarque éventuelle, ou lève une erreur.
function Set-FrequenceSouris($Souris, [int]$Frequence) {
    Use-GHub {
        $champ = if ($Souris.SansFil) { 'wirelessRate' } else { 'value' }
        $chemin = "/report_rate/$($Souris.Id)/report_rate"
        $prereglage = Get-PrereglageGHub $Souris.Prefixe
        $modifiable = $prereglage.mouseSettings.reportRate -and -not $prereglage.readOnly
        if ($modifiable -and $prereglage.mouseSettings.reportRate.$champ -ne $Frequence) {
            $prereglage.mouseSettings.reportRate.$champ = $Frequence
            [void](Invoke-GHub SET '/card' $prereglage)
        }
        for ($i = 0; $i -lt 8 -and (Invoke-GHub GET $chemin).$champ -ne $Frequence; $i++) { Start-Sleep -Milliseconds 80 }

        # G HUB n'a pas suivi le préréglage : on demande directement à la souris.
        $actuel = Invoke-GHub GET $chemin
        if ($actuel.$champ -ne $Frequence) {
            $actuel.deviceId = $Souris.Id
            $actuel.$champ = $Frequence
            [void](Invoke-GHub SET $chemin $actuel)
            for ($i = 0; $i -lt 8 -and (Invoke-GHub GET $chemin).$champ -ne $Frequence; $i++) { Start-Sleep -Milliseconds 80 }
        }
        $obtenue = (Invoke-GHub GET $chemin).$champ
        if ($obtenue -ne $Frequence) { throw "La souris est restée à $obtenue Hz." }
        if (-not $modifiable) { 'ton préréglage G HUB n''est pas modifiable, la fréquence reviendra à la reconnexion de la souris' }
    }
}

# ----------------------------------------------------------------- Onglet ------

# La valeur acceptée par la souris la plus proche.
function Get-DpiProche($Souris, [int]$Dpi) {
    $zones = @($Souris.ZonesDpi)
    if (-not $zones) { return $Dpi }
    $zone = @($zones | Where-Object { $Dpi -ge $_.Min -and $Dpi -le $_.Max })[0]
    if (-not $zone) { $zone = $zones | Sort-Object { [math]::Min([math]::Abs($Dpi - $_.Min), [math]::Abs($Dpi - $_.Max)) } | Select-Object -First 1 }
    $v = [math]::Min($zone.Max, [math]::Max($zone.Min, $Dpi))
    [int][math]::Min($zone.Max, $zone.Min + [math]::Round(($v - $zone.Min) / $zone.Pas) * $zone.Pas)
}

# Les DPI proposés : les habituels que la souris accepte, et ceux de $Autres (la valeur du moment, celle du profil...).
function Get-ChoixDpi($Autres) {
    $s = $script:Souris
    $habituels = @($DpiHabituels | Where-Object { -not $s.ZonesDpi -or (Get-DpiProche $s $_) -eq $_ })
    @($habituels) + @($Autres) | Where-Object { $_ } | ForEach-Object { [int]$_ } | Sort-Object -Unique
}

function Read-EtatSouris {
    $lu = @{ Souris = $null; Etat = ''; Erreur = '' }
    if (-not (Test-GHub)) { $lu.Etat = if (Test-Path -LiteralPath $ExeGHub) { 'Ferme' } else { 'SansGHub' } }
    else {
        try { $lu.Souris = Read-Souris } catch { $lu.Erreur = $_.Exception.GetBaseException().Message }
        $lu.Etat = if ($lu.Souris) { 'Prete' } elseif ($lu.Erreur) { 'Muette' } else { 'Absente' }   # une souris « Absente » est redemandée toutes les 4 s, pas un G HUB bloqué
    }
    $lu
}

function Update-Souris { Stop-Lectures Read-EtatSouris; Show-Souris (Read-EtatSouris) }

# Pareil, sans attendre G HUB. $Ensuite : ce qui dépend de la souris.
function Open-Souris([scriptblock]$Ensuite) {
    $script:SuiteSouris = $Ensuite
    Read-Apart Read-EtatSouris { param($lecture)
        if ($lecture.Erreur) { throw $lecture.Erreur }
        Show-Souris $lecture.Lu[0]
        if ($script:SuiteSouris) { & $script:SuiteSouris }
    }
}

function Show-Souris($Lu) {
    $script:Souris = $Lu.Souris
    $script:EtatSouris = $Lu.Etat
    $erreur = $Lu.Erreur
    $prete = $script:EtatSouris -eq 'Prete'
    $UI.CarteSouris.Visibility = if ($prete) { 'Visible' } else { 'Collapsed' }
    $UI.SansSouris.Visibility = if ($prete) { 'Collapsed' } else { 'Visible' }
    $UI.BoutonGHub.Visibility = if ($script:EtatSouris -eq 'Ferme') { 'Visible' } else { 'Collapsed' }
    $UI.TexteSansSouris.Text = switch ($script:EtatSouris) {
        'Ferme' { 'G HUB est fermé. C''est lui qui parle à la souris : démarre-le pour la régler ici.' }
        'SansGHub' { 'Logitech G HUB n''est pas installé. Ce réglage ne marche qu''avec une souris Logitech et G HUB.' }
        'Absente' { 'Aucune souris Logitech détectée. Bouge-la pour la réveiller : elle apparaîtra ici toute seule.' }
        'Muette' { "Souris illisible : $erreur" }
        default { '' }
    }
    if (-not $prete -and -not (Test-VueActive)) {
        $voulus = @(foreach ($partie in 'Souris', 'Dpi') { if ($v = Get-ValeurProfil (Get-ProfilVu) $partie) { Format-ValeurProfil $partie '' $v } })
        if ($voulus) { $UI.TexteSansSouris.Text += " Le profil « $((Get-ProfilVu).Nom) » la règle à $($voulus -join ' et ')." }
    }
    if ($prete) { Update-CarteSouris }
    Update-Pied
}

# Montre la fréquence de la souris, ou celle du profil affiché s'il n'est pas actif (Vue.ps1).
function Update-CarteSouris {
    $s = $script:Souris
    $frequence = Get-ValeurVue Souris '' $s.Frequence
    $actif = Test-VueActive
    if ("$($UI.FrequencesSouris.Children | ForEach-Object { $_.Tag })" -ne "$($s.Frequences)") {
        $UI.FrequencesSouris.Children.Clear()
        foreach ($f in $s.Frequences) {
            $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = "$f Hz"; Tag = $f; MinWidth = 78; Style = $Fenetre.FindResource('Frequence') }
            $bouton.Add_Checked({ param($source) if (-not $script:Affichage) { Select-FrequenceSouris $source.Tag } })
            $bouton.Add_Unchecked({ param($source) if (-not $script:Affichage) { Select-FrequenceSouris $source.Tag } })
            [void]$UI.FrequencesSouris.Children.Add($bouton)
        }
    }
    $script:Affichage = $true   # changement fait par le programme, pas par un clic
    foreach ($bouton in $UI.FrequencesSouris.Children) { $bouton.IsChecked = $bouton.Tag -eq $frequence }
    $script:Affichage = $false

    $nombre = if ($frequence) { "$frequence" } else { '–' }
    if ($UI.NombreSouris.Text -and $UI.NombreSouris.Text -ne $nombre -and [Windows.SystemParameters]::ClientAreaAnimation) {
        $UI.ImageSouris.BeginAnimation([Windows.UIElement]::OpacityProperty, [Windows.Media.Animation.DoubleAnimation]::new(0, 1, [Windows.Duration]::new([timespan]::FromMilliseconds(350))))
    }
    $UI.NombreSouris.Text = $nombre
    $UI.NomSouris.Text = $s.Nom
    $UI.RetirerSouris.Visibility = if (-not $actif -and $frequence) { 'Visible' } else { 'Collapsed' }
    $UI.DetailSouris.Text = if (-not $actif) { if ($frequence) { "Dans le profil « $((Get-ProfilVu).Nom) »" } else { "Le profil « $((Get-ProfilVu).Nom) » n'y touche pas." } }
    elseif ($frequence -ne $s.Frequence) { "Encore à $($s.Frequence) Hz pour l'instant." }
    elseif ($s.Integree) { 'Mode mémoire intégrée : désactive-le dans G HUB pour changer la fréquence.' }
    elseif ($s.Branchee) { 'Câble branché : la fréquence s''appliquera une fois la souris débranchée.' }
    elseif ($s.SansFil) { 'Sans fil' } else { 'Filaire' }
    Update-CarteDpi
}

# Les DPI, sous la fréquence. Pareil : ceux de la souris, ou ceux du profil affiché.
function Update-CarteDpi {
    $s = $script:Souris
    foreach ($nom in 'PartieDpi', 'NombreDpi') { $UI[$nom].Visibility = if ($s.Dpi) { 'Visible' } else { 'Collapsed' } }
    if (-not $s.Dpi) { return }
    $dpi = Get-ValeurVue Dpi '' $s.Dpi
    $actif = Test-VueActive
    $choix = @(Get-ChoixDpi @($dpi, $(if ($actif) { $s.Dpi })))
    if ("$($UI.DpiSouris.Children | ForEach-Object { $_.Tag })" -ne "$choix") {
        $UI.DpiSouris.Children.Clear()
        foreach ($d in $choix) {
            $bouton = [Windows.Controls.Primitives.ToggleButton]@{ Content = "$d"; Tag = $d; MinWidth = 78; Style = $Fenetre.FindResource('Frequence') }
            [Windows.Automation.AutomationProperties]::SetName($bouton, "$d DPI")
            $bouton.Add_Checked({ param($source) if (-not $script:Affichage) { Select-DpiSouris $source.Tag } })
            $bouton.Add_Unchecked({ param($source) if (-not $script:Affichage) { Select-DpiSouris $source.Tag } })
            [void]$UI.DpiSouris.Children.Add($bouton)
        }
    }
    $script:Affichage = $true
    foreach ($bouton in $UI.DpiSouris.Children) { $bouton.IsChecked = $bouton.Tag -eq $dpi }
    $script:Affichage = $false
    $UI.NombreDpi.Text = if ($dpi) { "$dpi DPI" } else { '– DPI' }
    $UI.RetirerDpi.Visibility = if (-not $actif -and $dpi) { 'Visible' } else { 'Collapsed' }
    Set-Texte $UI.DetailDpi $(if (-not $actif) { if (-not $dpi) { "Le profil « $((Get-ProfilVu).Nom) » n'y touche pas." } } elseif ($dpi -ne $s.Dpi) { "Encore à $($s.Dpi) DPI pour l'instant." })
}

# Prépare le changement : « Appliquer les paramètres » le fera (Vue.ps1).
function Select-FrequenceSouris([int]$Frequence) {
    if ($script:Occupe -or $script:Essai) { return Update-CarteSouris }
    if ($script:Souris.Integree -and (Test-VueActive)) { Update-CarteSouris; return Set-Statut 'La souris est en mode mémoire intégrée : désactive-le dans G HUB.' }
    Switch-EnAttente Souris '' 'Souris' $Frequence $script:Souris.Frequence
    Update-CarteSouris
}

function Select-DpiSouris([int]$Dpi) {
    if ($script:Occupe -or $script:Essai) { return Update-CarteDpi }
    if ($script:Souris.Integree -and (Test-VueActive)) { Update-CarteDpi; return Set-Statut 'La souris est en mode mémoire intégrée : désactive-le dans G HUB.' }
    Switch-EnAttente Dpi '' 'DPI de la souris' $Dpi $script:Souris.Dpi
    Update-CarteDpi
}

# Une valeur à soi, arrondie à ce que la souris accepte.
function Select-DpiSaisi {
    $lu = 0
    if (-not [int]::TryParse(($UI.SaisieDpi.Text -replace '\D'), [ref]$lu) -or -not $lu) { return Set-Statut 'Écris un nombre de DPI, par exemple 1600.' }
    $dpi = Get-DpiProche $script:Souris $lu
    $UI.SaisieDpi.Text = ''
    if ((Get-ValeurVue Dpi '' $script:Souris.Dpi) -ne $dpi) { Select-DpiSouris $dpi }
    if ($dpi -ne $lu) { Set-Statut "$lu DPI n'existe pas sur cette souris : $dpi est le plus proche." }
}

function Start-GHub {
    try { Start-Process -FilePath $ExeGHub -ArgumentList '--minimized' } catch { return Set-Statut "Impossible de démarrer G HUB : $($_.Exception.Message)" }
    Set-Statut 'Démarrage de G HUB...'
    $UI.BoutonGHub.IsEnabled = $false
    $script:AttenteGHub = 40
    $MinuteurGHub.Start()
}

$MinuteurGHub = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromSeconds(1) }
$MinuteurGHub.Add_Tick({
        $script:AttenteGHub--
        if ((Test-GHub) -and -not $script:Occupe) { Update-Souris }
        if ($script:EtatSouris -ne 'Prete' -and $script:AttenteGHub -gt 0) { return }
        $MinuteurGHub.Stop()
        $UI.BoutonGHub.IsEnabled = $true
        Set-Statut $(if ($script:EtatSouris -eq 'Prete') { '' } else { 'G HUB est lancé, mais aucune souris ne répond.' })
    })

function Update-PiedSouris { foreach ($nom in 'FrequencesSouris', 'RetirerSouris', 'DpiSouris', 'SaisieDpi', 'BoutonDpi', 'RetirerDpi') { $UI[$nom].IsEnabled = -not $script:Occupe -and -not $script:Essai } }

function Connect-Souris {
    $UI.BoutonGHub.Add_Click({ Start-GHub })
    $UI.BoutonDpi.Add_Click({ Select-DpiSaisi })
    $UI.SaisieDpi.Add_KeyDown({ param($source, $e) if ($e.Key -eq 'Return') { $e.Handled = $true; Select-DpiSaisi } })
}
