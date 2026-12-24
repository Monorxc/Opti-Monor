# Onglet Opti Monor : la langue de l'application. Elle est prise à l'ouverture : la changer rouvre Opti Monor. Chargé par Application.ps1.
# Les textes et leur traduction : Lanceur\Langue.cs et le dossier Langues.

$NomsLangues = [ordered]@{ '' = 'Comme Windows'; fr = 'Français'; en = 'English' }

function Restart-Application {
    if ($script:Occupe) { return Set-Statut 'Encore un instant : un changement est en cours.' }
    # Avant d'ouvrir l'autre : après, il attendrait une fenêtre qui ne se ferme pas.
    if (-not (Confirm-Attente 'de rouvrir Opti Monor' { Restart-Application })) { return }
    foreach ($f in $FichierOutils, $FichierEvenements) { Remove-Item -LiteralPath $f -Force -ErrorAction SilentlyContinue }   # relus à l'ouverture, dans la nouvelle langue
    Start-Suivante
    Close-Application
}
function Start-Suivante { Start-Process -FilePath (Join-Path $DossierApplication 'Opti Monor.exe') -ArgumentList "rouvrir $PID" }   # elle attend que cette fenêtre soit fermée

function Set-LangueVoulue([string]$Code) {
    try { [Langue]::Garder($DossierApplication, $Code) } catch { Update-LigneLangue; return Set-Statut "La langue n'a pas pu être changée : $($_.Exception.GetBaseException().Message)" }
    if ([Langue]::Prevue($DossierApplication) -eq [Langue]::Code) { return Set-Statut 'C''est la langue affichée en ce moment.' }
    Show-Fiche @{
        Titre = 'Rouvrir Opti Monor ?'; Texte = 'La langue change à l''ouverture. Tes profils et tes réglages restent les mêmes.'
        Valider = 'Rouvrir maintenant'; Action = { Restart-Application }; Fermer = 'Plus tard'
    }
}

function Update-LigneLangue { Set-Choix $MenuLangue @(foreach ($cle in $NomsLangues.Keys) { @{ Texte = $NomsLangues[$cle]; Valeur = $cle } }) ([Langue]::Voulue($DossierApplication)) }

function Connect-ChoixLangue {
    $script:MenuLangue = New-Choix 'Langue (Language)' @() '' $null { param($rien, $code) Set-LangueVoulue $code }
    Update-LigneLangue
    [void]$UI.ListeVersion.Children.Add((New-Ligne 'Langue (Language)' 'Sans choix de ta part : en français si Windows est en français, en anglais sinon.' $MenuLangue).Bloc)
}
