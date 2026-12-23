# Télécharge un fichier officiel sans bloquer la fenêtre, avec sa progression en bas. Un seul à la fois. Chargé par Application.ps1,
# utilisé par RevoSetup.ps1 et MajApp.ps1.

$AttenteReception = 30         # secondes sans rien recevoir avant d'abandonner
$script:Reception = $null      # en cours : @{ Client; Tache; Nom; Fichier; Controle; Ensuite; Recu; Vu; Minuteur }

# $Controle reçoit le fichier arrivé et dit ce qui ne va pas, ou rien : un fichier refusé est supprimé, jamais ouvert.
# $Ensuite reçoit le fichier, une fois contrôlé et à sa place.
function Start-Reception([string]$Nom, [string]$Adresse, [string]$Fichier, [scriptblock]$Controle, [scriptblock]$Ensuite) {
    if ($script:Reception) { return }
    try {
        [void][IO.Directory]::CreateDirectory((Split-Path $Fichier))
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        $client = [Net.WebClient]::new()
        $client.Headers['User-Agent'] = 'OptiMonor/1.0'
        $tache = $client.DownloadFileTaskAsync([uri]$Adresse, "$Fichier.partiel")
    }
    catch { return Set-Statut "Téléchargement impossible : $($_.Exception.GetBaseException().Message) Essaie « Télécharger sur le site »." }

    $minuteur = [Windows.Threading.DispatcherTimer]@{ Interval = [timespan]::FromMilliseconds(300) }
    $script:Reception = @{ Client = $client; Tache = $tache; Nom = $Nom; Fichier = $Fichier; Controle = $Controle; Ensuite = $Ensuite; Recu = 0; Vu = [datetime]::Now; Minuteur = $minuteur }
    $minuteur.Add_Tick({ Update-Reception })
    $minuteur.Start()
    Update-BoutonsReception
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
    Set-Statut "Téléchargement : $($r.Nom), $(Format-Taille $recu)$(if ($total) { " sur $(Format-Taille $total)" })..."
}

function Complete-Reception {
    $r = $script:Reception
    $r.Minuteur.Stop()
    $script:Reception = $null
    $erreur = if ($r.Tache.IsCanceled) { 'le site ne répond plus.' } elseif ($r.Tache.IsFaulted) { $r.Tache.Exception.GetBaseException().Message }
    $r.Client.Dispose()
    $partiel = "$($r.Fichier).partiel"
    if (-not $erreur) { $erreur = & $r.Controle $partiel }
    if ($erreur) {
        Remove-Item -LiteralPath $partiel -Force -ErrorAction SilentlyContinue
        Update-BoutonsReception
        return Set-Statut "Téléchargement impossible : $erreur Essaie « Télécharger sur le site »."
    }
    Move-Item -LiteralPath $partiel -Destination $r.Fichier -Force
    Update-BoutonsReception
    & $r.Ensuite $r.Fichier
}

# Tous les boutons qui lancent un téléchargement.
function Update-BoutonsReception {
    Update-LignesRevo
    Update-BoutonMaj
}
