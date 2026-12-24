# Bouton « Mettre à jour » de Revo Uninstaller : récupère son programme d'installation officiel, vérifie qu'il est bien
# signé par Revo, puis l'ouvre. C'est la même chose que la mise à jour proposée dans Revo. Chargé par Application.ps1.
# L'installation reste visible : Windows demande l'autorisation, et c'est l'utilisateur qui clique dans l'assistant.

$PageRevo = 'https://www.revouninstaller.com/revo-uninstaller-free-download/'
$LienRevo = 'https://download.revouninstaller.com/download/revosetup.exe'   # le fichier du bouton « Free Download » de cette page
$EditeurRevo = 'VS REVO GROUP OOD'

function Get-DossierTelechargements { (New-Object -ComObject Shell.Application).NameSpace('shell:Downloads').Self.Path }

# Un fichier modifié, ou signé par quelqu'un d'autre, n'est jamais ouvert.
function Test-Editeur([string]$Fichier, [string]$Editeur) {
    $s = Get-AuthenticodeSignature -LiteralPath $Fichier
    $s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match "(^|, )O=`"?$([regex]::Escape($Editeur))`"?(,|$)"
}

function Open-Setup([string]$Fichier) { Start-Process -FilePath $Fichier }

function Start-SetupRevo([string]$Version) {
    if ($script:Reception -or (Test-NettoyageTemp)) { return }
    $script:SetupOuvert = $false
    try { $fichier = Join-Path (Get-DossierTelechargements) "revosetup-$(if ($Version) { $Version } else { 'derniere' }).exe" }
    catch { return Set-Statut "Téléchargement impossible : $($_.Exception.GetBaseException().Message) Essaie « Télécharger sur le site »." }
    if ($Version -and (Test-Path -LiteralPath $fichier) -and (Test-Editeur $fichier $EditeurRevo)) { return Complete-SetupRevo $fichier }   # déjà reçu
    Start-Reception "Revo Uninstaller $Version".Trim() $LienRevo $fichier {
        param($recu)
        if (-not (Test-Editeur $recu $EditeurRevo)) { 'le fichier reçu n''est pas signé par Revo, il a été supprimé.' }
    } {
        param($recu)
        # Marqué comme venant d'Internet, comme le ferait un navigateur : SmartScreen le contrôle normalement.
        Set-Content -LiteralPath $recu -Stream 'Zone.Identifier' -Value "[ZoneTransfer]`r`nZoneId=3`r`nHostUrl=$LienRevo" -ErrorAction SilentlyContinue
        Complete-SetupRevo $recu
    }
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
