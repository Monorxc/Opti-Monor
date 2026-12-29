# Vérifie la version anglaise : la table des traductions, chaque texte des scripts, de la fenêtre et des programmes, puis l'application chargée en anglais.
# Rien n'est changé sur le PC. Un texte ajouté dans le code sans sa traduction fait échouer cette série : il suffit d'une ligne dans Langues\en.tsv.
#   powershell -STA -File Tests-Langue.ps1
param([string]$Captures)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework, PresentationCore, WindowsBase, System.Xaml
$Racine = Split-Path $PSScriptRoot
[void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path $Racine 'Opti Monor.exe')))
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorLangue-$PID"
$script:Echecs = 0
function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green } else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}
# Aucun attendu. Sinon, les premiers trouvés.
function Test-Aucun([string]$Nom, $Trouves) { $t = @($Trouves | Where-Object { $_ }); Test-Egal $Nom "$($t.Count) $(($t | Select-Object -First 5) -join ' | ')" '0 ' }

$ResteFrancais = [regex]'(?i)[éèêàçùûîôœ«»]|\b(le|la|les|des|du|une?|pas|est|sur|dans|pour|avec|aucune?|et|ton|ta|tes|tu|ce|cette|au|aux|par|qui|que|sans)\b| [:;?!](\s|$)|\d %'
# Des repères du code ou des adresses, pas des textes affichés. SpicetifyAuto.ps1 écrit en français : l'application le traduit en le lisant.
$Reperes = '^(Aucun|aucun|sans|Français|\^\[AEIOUYÉ\]|https?://\S+|HKLM:\\.+|\.\.\\\.\.\\Services \(.+|forcee \(.+)$'
$EnFrancais = 'SpicetifyAuto.ps1', 'Config.psd1'

try {
    [void][IO.Directory]::CreateDirectory("$Temp\Application\Donnees")
    $lignes = @([IO.File]::ReadAllLines("$PSScriptRoot\Langues\en.tsv", [Text.Encoding]::UTF8))
    $table = @(foreach ($l in $lignes) { $c = $l -split "`t"; [pscustomobject]@{ Fr = $c[0]; En = $c[1]; Places = $c[2]; Nombre = $c.Count } })

    Write-Host "`nLa table"
    Test-Egal 'elle est là' ($table.Count -gt 3000) 'True'
    Test-Aucun 'deux ou trois colonnes, rien de vide' ($table | Where-Object { $_.Nombre -notin 2, 3 -or -not $_.Fr -or -not $_.En } | ForEach-Object { $_.Fr })
    $cles = foreach ($r in $table) { if ($r.Places) { foreach ($p in $r.Places -split ',') { "$($p.Trim())`t$($r.Fr)" } } else { $r.Fr } }
    $vues = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    Test-Aucun 'aucun texte en double' ($cles | Where-Object { -not $vues.Add($_) })
    $trou = [regex]'%\d+|\{\d+'
    Test-Aucun 'aucun trou inventé dans la traduction' ($table | Where-Object { $fr = @($trou.Matches($_.Fr) | ForEach-Object { $_.Value }); @($trou.Matches($_.En) | Where-Object { $_.Value -notin $fr }).Count } | ForEach-Object { $_.En })
    Test-Aucun 'autant de lignes des deux côtés' ($table | Where-Object { ($_.Fr -split '⏎').Count -ne ($_.En -split '⏎').Count } | ForEach-Object { $_.En })
    Test-Aucun 'plus de français dans la traduction' ($table | Where-Object { $ResteFrancais.IsMatch(($_.En -replace '%\d+', 'x' -replace 'Langue|French', '')) } | ForEach-Object { $_.En })
    Test-Aucun 'une espace au bout reste au bout' ($table | Where-Object { -not $_.Places -and $_.Fr.EndsWith(' ') -ne $_.En.EndsWith(' ') } | ForEach-Object { "$($_.Fr)=>$($_.En)" })

    Write-Host "`nLes scripts"
    [Langue]::Charger($Racine, 'en')
    Test-Egal 'la table se charge' "$([Langue]::Code) $([Langue]::Traduite)" 'en True'
    $traduire = [Chargeur].GetMethods([Reflection.BindingFlags]'NonPublic, Static') | Where-Object { $_.Name -eq 'Traduire' -and $_.GetParameters().Count -eq 1 }
    $manquent = @(); $fautes = @(); $servis = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal); $sources = [Text.StringBuilder]::new()
    $scripts = @(Get-ChildItem -LiteralPath $PSScriptRoot -File | Where-Object { $_.Extension -in '.ps1', '.psd1' -and $_.Name -notlike 'Tests*' }) + (Get-Item -LiteralPath "$Racine\ModeJeu.ps1", "$Racine\Config.psd1")
    foreach ($f in $scripts) {
        $mots = $null; $erreurs = $null
        $arbre = [Management.Automation.Language.Parser]::ParseFile($f.FullName, [ref]$mots, [ref]$erreurs)
        [void]$sources.AppendLine($arbre.Extent.Text)
        foreach ($s in $arbre.FindAll({ param($n) $n -is [Management.Automation.Language.StringConstantExpressionAst] -or $n -is [Management.Automation.Language.ExpandableStringExpressionAst] }, $true)) {
            if ("$($s.StringConstantType)" -match 'BareWord|Here') { continue }
            $texte = [Chargeur]::Modele($s); $script:PlaceVue = [Chargeur]::Place($s)
            if ($null -ne [Langue]::Texte($texte, [Func[string]] { $script:PlaceVue })) { [void]$servis.Add($texte) }
            elseif ($f.Name -notin $EnFrancais -and $s.Extent.Text -notmatch '^.$' -and ($ResteFrancais.IsMatch(($texte -replace '%\d+', 'x')) -or $texte -cmatch '^ ?\((?!native)\p{Ll}+\)$') -and $texte -match '\p{L}{2}' -and $texte -cnotmatch $Reperes -and "$($script:PlaceVue)" -ne '$MotsVides =') { $manquent += "$($f.Name):$($s.Extent.StartLineNumber) $texte" }
        }
        if ($f.Name -eq 'Config.psd1') { continue }
        $code = $traduire.Invoke($null, @(, $arbre))
        if ($code) { [void][Management.Automation.Language.Parser]::ParseInput($code, [ref]$mots, [ref]$erreurs); foreach ($e in $erreurs) { $fautes += "$($f.Name):$($e.Extent.StartLineNumber) $($e.Message)" } }
    }
    Test-Aucun 'chaque texte a sa traduction' $manquent
    Test-Aucun 'une fois traduits, ils se lisent toujours' $fautes
    $config = [Chargeur]::Donnees("$Racine\Config.psd1") | ConvertTo-Json -Depth 8 -Compress
    Test-Egal 'la liste d''applis garde ses noms : ils servent de repères' ($config -ceq (Import-PowerShellDataFile -LiteralPath "$Racine\Config.psd1" | ConvertTo-Json -Depth 8 -Compress)) 'True'

    Write-Host "`nLa fenêtre et les programmes"
    $xaml = [IO.File]::ReadAllText("$PSScriptRoot\Interface.xaml"); $traduit = [Langue]::Xaml($xaml); [void]$sources.AppendLine($xaml)
    $affiche = [regex]'(?<=[\s.](?:Text|Content|ToolTip|Header|Title|Name|HelpText)=")[^"{][^"]*(?=")'
    Test-Aucun 'plus de français dans la fenêtre' ($affiche.Matches($traduit) | Where-Object { $_.Value -cmatch '\s|[éèêàç]' -and $ResteFrancais.IsMatch($_.Value) } | ForEach-Object { $_.Value })
    Test-Aucun 'les repères de la fenêtre restent' ([regex]::Matches($xaml, 'Property="Tag" Value="([^"]+)"') | ForEach-Object { "Tag=`"$($_.Groups[1].Value)`"" } | Where-Object { $xaml.Contains($_) -and -not $traduit.Contains($_) })
    Test-Aucun 'aucun libellé comparé à un mot resté en français' ([regex]::Matches($sources.ToString(), '\.(?:Content|Text|ToolTip) -c?(?:eq|ne) ''([^'']+)''') | ForEach-Object { $_.Groups[1].Value } | Where-Object { $_ -in $table.Fr -and $null -eq [Langue]::Texte($_, [Func[string]] { 'op' }) })
    Test-Egal 'elle se construit' ([Windows.Markup.XamlReader]::Parse($traduit).GetType().Name) 'Window'
    $dits = @()
    foreach ($f in Get-ChildItem -LiteralPath "$PSScriptRoot\Lanceur" -Filter '*.cs') {
        $code = [IO.File]::ReadAllText($f.FullName); [void]$sources.AppendLine($code)
        foreach ($m in [regex]::Matches($code, 'Langue\.Dire\([^"()]*"((?:[^"\\]|\\.)*)"(?: : "((?:[^"\\]|\\.)*)")?')) { foreach ($g in 1, 2) { if ($m.Groups[$g].Success) { $dits += [regex]::Unescape($m.Groups[$g].Value) } } }
    }
    # La suite est en Rust : l'application (qui contient aussi ce que dit Carte.exe), Batteries.exe et Lecture.exe.
    foreach ($f in 'application', 'logos', 'lecture' | ForEach-Object { Get-ChildItem -LiteralPath (Join-Path $Racine "Rust\$_\src") -Filter '*.rs' -Recurse }) { [void]$sources.AppendLine([IO.File]::ReadAllText($f.FullName)) }
    Test-Aucun 'ce que disent les programmes aussi' ($dits | Where-Object { $null -eq [Langue]::Texte($_, [Func[string]] { 'cs' }) })
    Test-Egal 'il y en a' ($dits.Count -gt 30) 'True'
    # Une ligne dont plus rien ne se sert : le texte a changé dans le code, sa traduction ne s'affichera jamais.
    $tout = $sources.ToString().Replace("''", "'").Replace('`"', '"').Replace('\"', '"').Replace('&quot;', '"').Replace('&lt;', '<').Replace('&gt;', '>').Replace('&amp;', '&').Replace('&#10;', "`n").Replace("`r", '').Replace('`n', "`n").Replace('\n', "`n").Replace('``', '`').Replace('\\', '\')
    Test-Aucun 'aucune traduction pour rien' ($table | Where-Object { $fr = $_.Fr.Replace('⏎', "`n"); -not $servis.Contains($fr) -and $tout.IndexOf(@($fr -replace ' \d$' -split '%\d+' | Sort-Object Length)[-1], [StringComparison]::Ordinal) -lt 0 } | ForEach-Object { $_.Fr })

    Write-Host "`nLes messages reçus en français"
    Test-Egal 'un message d''un programme à part' ([Langue]::Lire('Windows a refusé le changement (code -5).')) 'Windows refused the change (code -5).'
    Test-Egal 'ce qui est dedans aussi' ([Langue]::Lire('Le pilote AMD a refusé : réglages 3D (code 3).')) 'The AMD driver refused: 3D settings (code 3).'
    Test-Egal 'ce qui n''est pas de nous ne change pas' ([Langue]::Lire('Coordinateur de transactions distribuées')) 'Coordinateur de transactions distribuées'
    Test-Egal 'un nom d''appareil' "$([Langue]::Lire('Manette Xbox 2')) / $([Langue]::Lire('PRO X2 SUPERSTRIKE'))" 'Xbox controller 2 / PRO X2 SUPERSTRIKE'
    $lu = [Chargeur]::Objet(('{"Ok":true,"Nombre":3,"Souci":"Windows a refusé le changement.","Liste":[{"Message":"Lecture trop longue"}]}' | ConvertFrom-Json))
    Test-Egal 'dans un fichier : les textes, pas le reste' "$($lu.Ok) $($lu.Nombre) $($lu.Souci) $($lu.Liste[0].Message)" 'True 3 Windows refused the change. Reading took too long'
    Test-Egal 'et le chemin inverse' "$([Langue]::Origine([Langue]::Lire('Lecture trop longue'))) / $([Langue]::Origine('Claude (background service)')) / $([Langue]::Origine('NordVPN'))" 'Lecture trop longue / Claude (service en arrière-plan) / NordVPN'
    Test-Egal 'le compte rendu du nettoyage, avec ses tailles' ([Langue]::Lire('[OK] C:\Windows\Temp : 1,2 Go libérés. Gardés : 3 de moins de 12 heures, 2 en cours d''utilisation')) '[OK] C:\Windows\Temp: 1.2 GB freed. Kept: 3 less than 12 hours old, 2 in use'
    Test-Egal 'un message plus long qu''un des nôtres garde tout' "$([Langue]::Lire('Désactivé par une stratégie')) / $([Langue]::Lire('Désactivée'))" 'Désactivé par une stratégie / Off'

    Test-Egal 'deux refus à la suite' ([Langue]::Lire('le service DiagTrack n''a pas accepté le changement, la tâche Consolidator n''a pas accepté le changement. Le reste est fait')) 'the DiagTrack service did not accept the change, the Consolidator task did not accept the change. The rest is done'
    Test-Egal 'un seul, et le reste est fait' ([Langue]::Lire('la tâche Consolidator n''a pas accepté le changement. Le reste est fait')) 'the Consolidator task did not accept the change. The rest is done'
    Test-Egal 'un nom, puis ce qu''on en dit' ([Langue]::Lire('Discord : introuvable (mise à jour ?), à rouvrir à la main')) 'Discord: not found (update?), reopen it by hand'

    Write-Host "`nLe choix de la langue"
    [Langue]::Garder($Temp, 'en'); $choix = "$([Langue]::Voulue($Temp)) $([Langue]::Prevue($Temp))"; [Langue]::Garder($Temp, 'fr'); $choix += " $([Langue]::Prevue($Temp))"; [Langue]::Garder($Temp, '')
    Test-Egal 'gardé, changé, puis oublié' "$choix [$([Langue]::Voulue($Temp))] $([IO.File]::ReadAllText("$Temp\Application\Donnees\langue.txt"))" 'en en fr [] windows'
    Test-Egal 'sans choix : celle de Windows' ([Langue]::Prevue($Temp)) $(if ([Globalization.CultureInfo]::InstalledUICulture.TwoLetterISOLanguageName -eq 'fr' -or [Globalization.CultureInfo]::CurrentUICulture.TwoLetterISOLanguageName -eq 'fr') { 'fr' } else { 'en' })
    [IO.File]::WriteAllText("$Temp\Application\Donnees\langue.txt", '..\..\autre'); Test-Egal 'un fichier abîmé ne compte pas' "[$([Langue]::Voulue($Temp))]" '[]'; [Langue]::Garder($Temp, '')
    # Un dossier de la 1.10 mis à jour à la main, sur un Windows dans une autre langue.
    $ici = [Langue]::WindowsFrancais; $reprendre = { param($profils, $langue, $windows) [Langue]::WindowsFrancais = [bool]$windows; $d = "$Temp\Application\Donnees"; [IO.File]::Delete("$d\langue.txt"); [IO.File]::Delete("$d\profils.json"); if ($langue) { [IO.File]::WriteAllText("$d\langue.txt", $langue) }; if ($profils) { [IO.File]::WriteAllText("$d\profils.json", $profils) }; [Langue]::Reprendre($Temp); [Langue]::Prevue($Temp) }
    $ancien = '{"Liste":[{"Id":"a","Nom":"Jeu"}]}'; $recent = '{"Langue":"en","Liste":[]}'
    Test-Egal 'mis à jour à la main, il reste en français ; neuf, ou déjà choisi, rien ne change' "$(& $reprendre $ancien) $(& $reprendre '') $(& $reprendre $recent) $(& $reprendre $ancien 'windows') $(& $reprendre $ancien 'en') $(& $reprendre 'abimé') / $(& $reprendre $ancien '' $true) $([IO.File]::Exists("$Temp\Application\Donnees\langue.txt"))" 'fr en en en en en / fr False'
    [Langue]::WindowsFrancais = $ici; [IO.File]::Delete("$Temp\Application\Donnees\profils.json"); [Langue]::Garder($Temp, '')
    $culture = [Threading.Thread]::CurrentThread.CurrentCulture
    [void][IO.Directory]::CreateDirectory("$Temp\Application\Langues"); Copy-Item -LiteralPath "$PSScriptRoot\Langues\en.tsv" -Destination "$Temp\Application\Langues"
    $script:Suivis = "$([Langue]::Suivre($Temp))"; [Langue]::Garder($Temp, 'fr'); $script:Suivis += " $([Langue]::Suivre($Temp)) $([Langue]::Code) $([Langue]::Suivre($Temp))"
    [Langue]::Garder($Temp, 'en'); [IO.File]::SetLastWriteTimeUtc("$Temp\Application\Donnees\langue.txt", [datetime]::UtcNow.AddMinutes(1)); $script:Suivis += " $([Langue]::Suivre($Temp)) $([Langue]::Code)"
    Test-Egal 'un programme ouvert suit le changement, une seule fois' $script:Suivis 'False True fr False True en'
    [Threading.Thread]::CurrentThread.CurrentCulture = $culture; [Globalization.CultureInfo]::DefaultThreadCurrentCulture = $null
    [Langue]::Charger($Temp, 'xx'); Test-Egal 'table absente : en français, sans erreur' "$([Langue]::Code) $([Langue]::Traduite) $([Langue]::Dire('Windows est resté à %1 Hz.', 60)) $([Langue]::Lire('Lecture trop longue'))" 'fr False Windows est resté à 60 Hz. Lecture trop longue'

    Write-Host "`nL'application en anglais"
    [Langue]::Charger($Racine, 'en')
    . ([Chargeur]::Script("$PSScriptRoot\Application.ps1"))
    Test-Egal 'chargée' "$($UI.OngletAccueil.Content) / $([Langue]::Code) / $PourTests" "$($UI.OngletAccueil.Content) / en / True"
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp; $DossierApplication = $Temp
    function Start-Suivante { $script:Rouverte = $true }
    function Close-Application { $script:Fermee = $true }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.Width = 1180; $Fenetre.Height = 900; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()
    Test-Egal 'les noms des modes' "$($NomsModes.Bureau) $($NomsModes.Jeu)" 'Desktop Gaming'
    $anciens = @{ Version = 1; Liste = @(@{ Id = '11111111'; Mode = 'Bureau'; Nom = 'Bureautique' }, @{ Id = '22222222'; Mode = 'Jeu'; Nom = 'Jeu' }, @{ Id = '33333333'; Mode = 'Jeu'; Nom = 'Fortnite' }) }
    [IO.File]::WriteAllText($FichierProfils, ($anciens | ConvertTo-Json -Depth 5)); $lus = Read-Profils
    Test-Egal 'les profils de base prennent son nom, les autres non' (@($lus.Liste | Where-Object { $_.Id -in $anciens.Liste.Id } | ForEach-Object { "$($_.Mode)=$($_.Nom)" }) -join ' ') 'Bureau=Desktop Jeu=Gaming Jeu=Fortnite'
    $anciens.Langue = 'en'; [IO.File]::WriteAllText($FichierProfils, ($anciens | ConvertTo-Json -Depth 5)); $lus = Read-Profils
    Test-Egal 'un nom choisi dans cette langue ne change plus' "$(@($lus.Liste | Where-Object { $_.Id -in $anciens.Liste.Id } | ForEach-Object { $_.Nom }) -join ' ') $($lus.Langue)" 'Bureautique Jeu Fortnite en'
    $service = @{ Appli = ''; Cle = 'svc'; Nom = [Langue]::Lire('Claude (service en arrière-plan)'); Coche = $true; Habitude = $false }; $profilService = @{ Services = @{}; Taches = @{} }
    Set-ChoixService $profilService $service
    Test-Egal 'le choix d''un service est gardé sous son nom français' "$($service.Nom) / $($profilService.Taches.Keys)" 'Claude (background service) / Claude (service en arrière-plan)'
    $mesure = { param($l, $v) [pscustomobject]@{ Jeu = 'A'; Moyenne = 100; Un = 80; Dixieme = 60; Incertitude = 0; Ecran = 0; Langue = $l; Reglages = @([pscustomobject]@{ Nom = 'Mode'; Valeur = $v }) } }
    Test-Egal 'deux mesures : comparées dans la même langue seulement' "$((Compare-Mesures (& $mesure 'en' 'Desktop') (& $mesure 'en' 'Gaming')).Changes.Count) $((Compare-Mesures (& $mesure '' 'Jeu') (& $mesure 'en' 'Gaming')).Changes.Count) $((Compare-Mesures (& $mesure '' 'Jeu') (& $mesure 'fr' 'Bureautique')).Changes.Count)" '1 0 1'
    $jour = [datetime]::new(2024, 3, 9, 21, 5, 0); Test-Egal 'les dates' (Format-Moment $jour) 'on 2024-03-09 at 21:05'
    $script:SuiviConseils = @{ Essai = @{ Faits = @([Langue]::Lire('Enregistre et redémarre (F10)')); Debut = ''; Note = ''; Anciens = @() } }; Save-SuiviConseils
    $ecrit = ([IO.File]::ReadAllText($FichierConseils) | ConvertFrom-Json).Essai.Faits -join ','
    Test-Egal 'une étape cochée est retrouvée dans les deux langues' "$ecrit / $((Read-SuiviConseils).Essai.Faits -join ',')" "Enregistre et redémarre (F10) / $([Langue]::Lire('Enregistre et redémarre (F10)'))"
    Update-Index; Test-Egal 'la recherche comprend l''anglais' "$(@(Find-Reglages 'how to change the language')[0].Titre) / $(@(Find-Reglages 'desktop shortcut')[0].Titre)" 'Language (Langue) / Desktop shortcut'

    $notes = "## Nouveautés`n- **Souris** : plus vite`n`n## What's new`n- **Mouse**: faster"
    Test-Egal 'les nouveautés d''une version : en anglais, sinon en français' "$((Get-Nouveautes $notes).Nom) $((Get-Nouveautes ($notes -replace '(?s)## What.*')).Nom)" 'Mouse Souris'

    $UI.OngletApplication.IsChecked = $true; $Fenetre.UpdateLayout()
    $choisir = { param($code) $script:Rouverte = $false; $MenuLangue.SelectedItem = $MenuLangue.Items | Where-Object { "$($_.Tag)" -eq $code }; $Fenetre.UpdateLayout() }
    Test-Egal 'le menu : trois choix, celui de Windows au départ' "$(@($MenuLangue.Items | ForEach-Object { $_.Content }) -join ', ') / $($MenuLangue.SelectedItem.Content)" 'Same as Windows, Français, English / Same as Windows'
    & $choisir 'en'; Test-Egal 'déjà la bonne : rien à rouvrir' "$([Langue]::Voulue($Temp)) $($UI.Fiche.Visibility) $($UI.Statut.Text)" 'en Collapsed This is the language shown right now.'
    & $choisir 'fr'; Test-Egal 'une autre : gardée, et proposée tout de suite' "$([Langue]::Voulue($Temp)) $($UI.Fiche.Visibility) $($UI.TitreFiche.Text) $($UI.ValiderFiche.Content) $($UI.FermerFiche.Content)" 'fr Visible Reopen Opti Monor? Reopen now Later'
    $UI.ValiderFiche.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent))
    Test-Egal 'un clic la rouvre' "$($script:Rouverte) $($script:Fermee)" 'True True'
    $script:Rouverte = $script:Fermee = $false; $script:Occupe = $true; Restart-Application; $script:Occupe = $false
    Test-Egal 'pas pendant un changement' "$($script:Rouverte) $($script:Fermee)" 'False False'
    function Confirm-Attente([string]$Quoi, [scriptblock]$Suite, $Argument) { $script:Question = $Quoi; $false }; Restart-Application
    Test-Egal 'des changements en attente : la question d''abord, rien ne s''ouvre' "$($script:Rouverte) $($script:Fermee) $($script:Question)" 'False False reopening Opti Monor'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    $script:Occupe = $false; $script:Essai = $null
    if ($Fenetre) { $Fenetre.Close() }
    [Langue]::Charger($Racine, 'fr')
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
