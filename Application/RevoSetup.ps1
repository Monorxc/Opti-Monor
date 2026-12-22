# Bouton « Mettre à jour » de Revo Uninstaller : récupère son programme d'installation officiel, vérifie qu'il est bien
# signé par Revo, puis l'ouvre. C'est la même chose que la mise à jour proposée dans Revo. Chargé par Application.ps1.
# L'installation reste visible : Windows demande l'autorisation, et c'est l'utilisateur qui clique dans l'assistant.

$PageRevo = 'https://www.revouninstaller.com/revo-uninstaller-free-download/'
$LienRevo = 'https://download.revouninstaller.com/download/revosetup.exe'   # le fichier du bouton « Free Download » de cette page
$EditeurRevo = 'VS REVO GROUP OOD'
$AttenteReception = 30         # secondes sans rien recevoir avant d'abandonner
$script:Reception = $null      # téléchargement en cours : @{ Client; Tache; Fichier; Version; Recu; Vu; Minuteur }

function Get-DossierTelechargements { (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path }

# Un fichier modifié, ou signé par quelqu'un d'autre, n'est jamais ouvert.
function Test-Editeur([string]$Fichier, [string]$Editeur) {
    $s = Get-AuthenticodeSignature -LiteralPath $Fichier
    $s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match "(^|, )O=`"?$([regex]::Escape($Editeur))`"?(,|$)"
}

function Open-Setup([string]$Fichier) { Start-Process -FilePath $Fichier }

function Start-SetupRevo([string]$Version) {
    if ($script:Reception) { return }
    try {
        $fichier = Join-Path (Get-DossierTelechargements) "revosetup-$(if ($Version) { $Version } else { 'derniere' }).exe"
        if ($Version -and (Test-Path -LiteralPath $fichier) -and (Test-Editeur $fichier $EditeurRevo)) { return Complete-SetupRevo $fichier }   # déjà reçu
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $client = [Net.WebClient]::new()
        $client.Headers['User-Agent'] = 'OptiMonor/1.0'
        $tache = $client.DownloadFileTaskAsync([uri]$LienRevo, "$fichier.partiel")
    }
    catch { return Set-Statut "Téléchargement impossible : $($_.Exception.GetBaseException().Message) Essaie « Télécharger sur le site »." }

    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(300) }
    $script:Reception = @{ Client = $client; Tache = $tache; Fichier = $fichier; Version = $Version; Recu = 0; Vu = [datetime]::Now; Minuteur = $minuteur }
    $minuteur.Add_Tick({ Update-Reception })
    $minuteur.Start()
    Update-LignesRevo
    Update-Reception
}

function Update-Reception {
    $r = $script:Reception
    if (-not $r) { return }
    if ($r.Tache.IsCompleted) { return Complete-Reception }
    $recu = try { (Get-Item -LiteralPath "$($r.Fichier).partiel" -ErrorAction Stop).Length } catch { 0 }
    if ($recu -ne $r.Recu) { $r.Recu = $recu; $r.Vu = [datetime]::Now }
    elseif (([datetime]::Now - $r.Vu).TotalSeconds -gt $AttenteReception) { return $r.Client.CancelAsync() }
    $total = [long]"0$(if ($r.Client.ResponseHeaders) { $r.Client.ResponseHeaders['Content-Length'] })"
    Set-Statut "Téléchargement de Revo Uninstaller $($r.Version) : $(Format-Taille $recu)$(if ($total) { " sur $(Format-Taille $total)" })..."
}

function Complete-Reception {
    $r = $script:Reception
    $r.Minuteur.Stop()
    $script:Reception = $null
    $erreur = if ($r.Tache.IsCanceled) { 'le site ne répond plus.' } elseif ($r.Tache.IsFaulted) { $r.Tache.Exception.GetBaseException().Message }
    $r.Client.Dispose()
    $partiel = "$($r.Fichier).partiel"
    if (-not $erreur -and -not (Test-Editeur $partiel $EditeurRevo)) { $erreur = 'le fichier reçu n''est pas signé par Revo, il a été supprimé.' }
    if ($erreur) {
        Remove-Item -LiteralPath $partiel -Force -ErrorAction SilentlyContinue
        Update-LignesRevo
        return Set-Statut "Téléchargement impossible : $erreur Essaie « Télécharger sur le site »."
    }
    Move-Item -LiteralPath $partiel -Destination $r.Fichier -Force
    # Marqué comme venant d'Internet, comme le ferait un navigateur : SmartScreen le contrôle normalement.
    Set-Content -LiteralPath $r.Fichier -Stream 'Zone.Identifier' -Value "[ZoneTransfer]`r`nZoneId=3`r`nHostUrl=$LienRevo" -ErrorAction SilentlyContinue
    Update-LignesRevo
    Complete-SetupRevo $r.Fichier
}

function Complete-SetupRevo([string]$Fichier) {
    try {
        Open-Setup $Fichier
        $script:SetupOuvert = $true   # la version installée est relue en revenant sur la fenêtre
        Set-Statut 'L''installation de Revo est ouverte. Suis les étapes : tes réglages sont gardés.'
    }
    catch { Set-Statut "L'installation n'a pas été ouverte (autorisation refusée ?). Le fichier est dans tes Téléchargements : $(Split-Path $Fichier -Leaf)." }
}

function Update-LignesRevo {
    Update-LignesMaj
    if ($UI.OngletNettoyage.IsChecked) { Show-Revo }
}

function Connect-SetupRevo {
    $Fenetre.Add_Activated({ if ($script:SetupOuvert) { Update-LignesRevo; if (-not (Get-EtatMaj Revo).Nouveau) { $script:SetupOuvert = $false } } })
}
