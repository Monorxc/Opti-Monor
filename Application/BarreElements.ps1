# Onglet Barre des tâches : ce que la barre montre (recherche, vue des tâches, heure...), comme dans les réglages de Windows.
# Seule la valeur choisie est écrite, dans le registre de l'utilisateur. Windows la surveille : l'Explorateur n'est ni prévenu ni relancé.

$CleElements = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
$CleElementRecherche = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Search'
# Origine : la valeur de Windows quand rien n'est écrit. Depuis : la première version de Windows qui connaît ce réglage.
# Session : essayé sur une vraie barre, Windows n'en tient compte qu'à la prochaine ouverture de session. Les autres se voient tout de suite.
$ElementsBarre = @(
    @{ Titre = 'Recherche'; Detail = 'Masquée, elle s''ouvre toujours avec la touche Windows : il suffit de taper.'; Recherche = $true; Valeur = 'SearchboxTaskbarMode'; Origine = 2
        Options = @{ Texte = 'Masquée'; Valeur = 0 }, @{ Texte = 'Icône seule'; Valeur = 1 }, @{ Texte = 'Icône et texte'; Valeur = 3 }, @{ Texte = 'Zone de recherche'; Valeur = 2 } }
    @{ Titre = 'Vue des tâches'; Detail = 'Le bouton des bureaux virtuels. Sans lui, Windows + Tab marche toujours.'; Valeur = 'ShowTaskViewButton'; Origine = 1 }
    @{ Titre = 'Widgets'; Detail = 'La météo et les actualités. Windows ne laisse aucun programme changer ce réglage.'; Valeur = 'TaskbarDa'; Origine = 1; Bouton = $true }
    @{ Titre = 'Heure et date'; Detail = ''; Valeur = 'ShowSystrayDateTimeValueName'; Origine = 1; Depuis = 22621 }
    @{ Titre = 'Secondes de l''heure'; Detail = 'Consomme un peu plus sur un portable.'; Valeur = 'ShowSecondsInSystemClock'; Origine = 0; Depuis = 22621 }
    @{ Titre = 'Cloche des notifications'; Detail = 'Sans elle, les notifications s''ouvrent en cliquant sur l''heure, ou avec Windows + N.'; Valeur = 'ShowNotificationIcon'; Origine = 1; Depuis = 26100; Notifications = $true }
    @{ Titre = 'Afficher le Bureau dans le coin'; Detail = 'Un clic tout au bout de la barre cache les fenêtres.'; Valeur = 'TaskbarSd'; Origine = 1 }
    @{ Titre = 'Place des icônes'; Detail = 'Avec le bouton Démarrer.'; Valeur = 'TaskbarAl'; Origine = 1; Options = @{ Texte = 'Au centre'; Valeur = 1 }, @{ Texte = 'À gauche'; Valeur = 0 } }
    @{ Titre = 'Regrouper les fenêtres'; Detail = 'Jamais : chaque fenêtre a son bouton, avec son nom.'; Valeur = 'TaskbarGlomLevel'; Origine = 0; Depuis = 22631; Session = $true
        Options = @{ Texte = 'Toujours'; Valeur = 0 }, @{ Texte = 'Si la barre est pleine'; Valeur = 1 }, @{ Texte = 'Jamais'; Valeur = 2 } }
    @{ Titre = 'Sur tous les écrans'; Detail = 'Coupé, la barre reste seulement sur l''écran principal.'; Valeur = 'MMTaskbarEnabled'; Origine = 1; Session = $true }
    @{ Titre = 'Badges sur les icônes'; Detail = 'Le nombre de messages non lus, par exemple.'; Valeur = 'TaskbarBadges'; Origine = 1 }
    @{ Titre = 'Clignotement'; Detail = 'Une appli qui te demande quelque chose clignote en orange.'; Valeur = 'TaskbarFlashing'; Origine = 1 }
)

function Get-NumeroWindows { [Environment]::OSVersion.Version.Build }   # les tests la remplacent
# Le centre de notifications coupé sur ce PC : la cloche n'existe plus, son interrupteur ne servirait à rien.
function Test-SansNotifications { [bool]('HKCU:', 'HKLM:' | Where-Object { (Get-ItemProperty -LiteralPath "$_\Software\Policies\Microsoft\Windows\Explorer" -ErrorAction SilentlyContinue).DisableNotificationCenter -eq 1 }) }
function Get-CleElement($Element) { if ($Element.Recherche) { $CleElementRecherche } else { $CleElements } }
function Read-Element($Element) {
    $lu = (Get-ItemProperty -LiteralPath (Get-CleElement $Element) -Name $Element.Valeur -ErrorAction SilentlyContinue).($Element.Valeur)
    if ($lu -is [int]) { $lu } else { $Element.Origine }
}

function Set-Element($Element, [int]$Voulu) {
    try {
        $cle = Get-CleElement $Element
        if (-not (Test-Path -LiteralPath $cle)) { [void](New-Item -Path $cle -Force) }
        Set-ItemProperty -LiteralPath $cle -Name $Element.Valeur -Value $Voulu -Type DWord -ErrorAction Stop
        Set-Statut "$($Element.Titre) : enregistré.$(if ($Element.Session) { ' Ça se verra à ta prochaine ouverture de session.' })"
    }
    catch { Write-Erreur $_; Set-Statut "Windows a refusé ce réglage : $($_.Exception.GetBaseException().Message)"; Update-Elements }
}

function Update-Elements {
    $UI.ListeElements.Children.Clear()
    if (-not (Test-Windows11)) { return Add-LigneBarre ListeElements 'Éléments de la barre' 'Seulement sur Windows 11.' }
    $windows = Get-NumeroWindows
    foreach ($e in $ElementsBarre) {
        if ($e.Depuis -gt $windows -or ($e.Notifications -and (Test-SansNotifications))) { continue }
        $lu = Read-Element $e
        $controle = if ($e.Bouton) { New-Bouton "$(if ($lu) { 'Masquer' } else { 'Afficher' }) dans Windows" $null { Open-PageWindows 'ms-settings:taskbar' } }
        elseif ($e.Options) { New-Choix $e.Titre $e.Options $lu $e { param($element, $valeur) Set-Element $element $valeur } }
        else { New-Bascule $e.Titre ([bool]$lu) $e { param($element, $actif) Set-Element $element ([int][bool]$actif) } }
        Add-LigneBarre ListeElements $e.Titre "$($e.Detail)$(if ($e.Session) { ' Se voit à la prochaine ouverture de session.' })" $controle
    }
}
