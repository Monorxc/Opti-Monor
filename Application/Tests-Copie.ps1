# Vérifie « Garder une copie » et « Retrouver une copie » : rien n'est perdu entre deux PC, et un fichier piégé ou abîmé ne change rien.
# Rien n'est changé sur ce PC : les réglages, les écrans et les fichiers sont des faux.
#   powershell -STA -File Tests-Copie.ps1
#   powershell -STA -File Tests-Copie.ps1 -Captures C:\un\dossier    en plus, une image de la fenêtre à chaque étape
param([string]$Captures)

$ErrorActionPreference = 'Stop'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorCopie-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}
function Wait-Fenetre([scriptblock]$Condition = { $false }, [double]$Secondes = 5) {
    $limite = [datetime]::Now.AddSeconds($Secondes)
    while ([datetime]::Now -lt $limite) {
        $Fenetre.Dispatcher.Invoke([Action] { }, [Windows.Threading.DispatcherPriority]::ApplicationIdle)
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 20
    }
}
function Invoke-Clic($Bouton) { $Bouton.RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Primitives.ButtonBase]::ClickEvent)); Wait-Fenetre -Secondes 0.05 }
function Save-Image([string]$Nom) {
    if (-not $Captures) { return }
    Wait-Fenetre -Secondes 0.4
    $racine = $Fenetre.Content
    $image = [Windows.Media.Imaging.RenderTargetBitmap]::new([int]$racine.ActualWidth, [int]$racine.ActualHeight, 96, 96, [Windows.Media.PixelFormats]::Pbgra32)
    $fond = [Windows.Media.DrawingVisual]::new(); $dessin = $fond.RenderOpen()
    $dessin.DrawRectangle($Fenetre.Background, $null, [Windows.Rect]::new(0, 0, $racine.ActualWidth, $racine.ActualHeight)); $dessin.Close()
    $image.Render($fond); $image.Render($racine)
    $png = [Windows.Media.Imaging.PngBitmapEncoder]::new(); $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($image))
    $flux = [IO.File]::Create((Join-Path $Captures "$Nom.png")); $png.Save($flux); $flux.Close()
}

New-Item -ItemType Directory -Path $Temp | Out-Null
try {
    . (Join-Path $PSScriptRoot 'Application.ps1')
    foreach ($f in 'Start-Autorise', 'Stop-ServiceUnMoment', 'Invoke-Services', 'Set-Alimentation', 'Set-FrequenceSouris', 'Set-DpiSouris', 'Invoke-Winget', 'Start-Tache', 'Start-Fond', 'Invoke-Icones', 'Invoke-Changements', 'Start-Logos', 'Stop-AnciensLogos') { Set-Item "function:$f" { throw 'interdit pendant les tests' } }
    foreach ($v in Get-Variable -Name Fichier*) { if ("$($v.Value)".StartsWith($Donnees)) { Set-Variable -Name $v.Name -Value $v.Value.Replace($Donnees, $Temp) } }   # rien dans le vrai dossier
    $Donnees = $Temp
    function Update-Jeux { }
    function Read-Souris { }
    function Read-Batteries { }
    function Test-TraceLanceur { $false }
    $script:Fichier = Join-Path $Temp 'Ma copie [1].json'; $script:Choisi = $script:Fichier
    function Select-NouvelleCopie { $script:Choisi }
    function Select-Copie { $script:Choisi }
    $script:Changes = @(); function Start-Changements($Demandes) { $script:Changes += @($Demandes | ForEach-Object { "$($_.Id)=$($_.Voulu)" }) }
    $Fenetre.Left = -5000; $Fenetre.Top = 0; $Fenetre.Width = 1180; $Fenetre.Height = 900; $Fenetre.ShowInTaskbar = $false; $Fenetre.ShowActivated = $false; $Fenetre.WindowStartupLocation = 'Manual'
    $Fenetre.Show(); $Fenetre.UpdateLayout()
    $garder = { Invoke-Clic $LignesApplication.Garder.Droite.Children[0] }; $retrouver = { Invoke-Clic $LignesApplication.Retrouver.Droite.Children[0] }
    $vraieFiche = ${function:Show-Fiche}; function Show-Fiche($Contenu) { $script:LignesVues = @($Contenu.Lignes | Where-Object { $_ }); & $vraieFiche $Contenu }
    $UI.OngletApplication.IsChecked = $true; Wait-Fenetre -Secondes 0.2

    # Le premier PC : deux écrans, un profil par mode et un autre pour Fortnite.
    $ecran = { param($id, $principal, $x) [pscustomobject]@{ Id = $id; Peripherique = "\\.\$x"; Nom = "Modèle $x"; Largeur = 2560; Hauteur = 1440; Frequence = 60; Frequences = [int[]](60, 240); Principal = $principal; X = $x; Y = 0; HdrPossible = $true; Hdr = $false } }
    $script:Faux = @(); function Read-Ecrans { $script:Faux }
    $sam = '\\?\DISPLAY#SAM793F#7&1&UID520#{g}'; $len = '\\?\DISPLAY#LEN66AA#7&1&UID516#{g}'
    $script:Faux = @((& $ecran $sam $true 0), (& $ecran $len $false 2560)); Show-Ecrans
    $etats = @($Rangees.Keys | Where-Object { (Test-ReglagePartage $Rangees[$_].Reglage) }); $protege = @($Rangees.Keys | Where-Object { $Rangees[$_].Reglage.HorsPartage -and (Test-ReglageProfil $Rangees[$_].Reglage) })[0]; $jamais = @($Rangees.Keys | Where-Object { -not (Test-ReglageProfil $Rangees[$_].Reglage) })[0]
    $bureau = New-Profil 'Bureautique' 'Bureau'; $jeu = New-Profil 'Jeu' 'Jeu'; $fortnite = New-Profil 'Fortnite « à moi »' 'Jeu'
    $jeu.Souris = [pscustomobject]@{ Frequence = 8000; Dpi = 1600 }; $jeu.Alimentation.Mode = @($ModesPuissance.Keys)[2]; $jeu.Alimentation.Veille = '600,300'; $jeu.Applis['Discord'] = 'Garder'; $jeu.Taches['nordvpn'] = 'Fermer'; $jeu.Services['Spooler'] = 'Impression'
    $jeu.Ecrans.Liste = @([pscustomobject]@{ Id = $sam; Titre = 'First screen'; Resolution = '2560x1440'; Frequence = 240; Hdr = $true }, [pscustomobject]@{ Id = $len; Titre = 'Second screen'; Resolution = $null; Frequence = 60; Hdr = $null })
    $jeu.Reglages.Etats[$etats[0]] = 'Desactive'; $jeu.Reglages.Etats[$protege] = 'Desactive'
    $script:Profils = @{ Liste = @($bureau, $jeu, $fortnite); Choix = @{ Bureau = $bureau.Id; Jeu = $jeu.Id }; Avant = New-Avant; Modeles = @('Steam') }
    $jeuAjoute = Join-Path $Temp 'Mon jeu\jeu.exe'; [void][IO.Directory]::CreateDirectory((Split-Path $jeuAjoute)); [IO.File]::WriteAllText($jeuAjoute, 'x')
    $script:ChoixJeux = @{ Trouves = @(); Choix = @{ 'steam:730' = $fortnite.Id; 'epic:x' = 'aucun' }; Ajoutes = @([pscustomobject]@{ Nom = 'Mon jeu'; Chemin = $jeuAjoute }, [pscustomobject]@{ Nom = 'Parti'; Chemin = 'D:\Parti\p.exe' }) }
    $script:Apparence.Theme = 'Clair'; $script:Apparence.Transparence = 12; Save-Options @{ RechercheAuto = $false; MajIgnorees = @('Steam'); Prive = 'x' }
    $s = Read-Suivi; foreach ($id in $etats[0], $etats[1], $protege) { $s.Origine[$id] = [pscustomobject]@{ Registre = @() }; $Rangees[$id].Lu = 'Desactive' }; Save-Suivi $s

    Write-Host 'Garder'
    $script:Choisi = $null; & $garder; Test-Egal 'annulé : aucun fichier' ([IO.File]::Exists($script:Fichier)) 'False'
    $script:Choisi = $script:Fichier; & $garder
    Test-Egal 'le fichier est là, et c''est dit' "$([IO.File]::Exists($script:Fichier)) $($UI.Statut.Text)" 'True Copie gardée : Ma copie [1].json. Mets-la sur une clé USB ou dans ton espace en ligne avant de changer de PC.'
    $texte = [IO.File]::ReadAllText($script:Fichier)
    Test-Egal 'ni nom du PC, ni compte, ni état d''origine' "$($texte -match [regex]::Escape([Environment]::MachineName)) $($texte -match 'Origine|Avant|Prive')" 'False False'
    $vraiDossier = $DossierApplication; $DossierApplication = $Temp; $script:Choisi = Join-Path $Temp 'dedans.json'; $l = Save-MaCopie; $DossierApplication = $vraiDossier
    Test-Egal 'dans le dossier d''Opti Monor : prévenu' "$($l.Souci) / $($UI.Statut.Text)" 'Elle est dans le dossier d''Opti Monor : elle partirait avec lui. Garde-la ailleurs. / Copie gardée, mais dans le dossier d''Opti Monor : mets-la ailleurs, elle partirait avec lui.'
    $script:Choisi = 'Z:\absent\x.json'; & $garder; Test-Egal 'dossier impossible : c''est dit' ($UI.Statut.Text -like 'La copie n''a pas pu être enregistrée : *') 'True'

    Write-Host "`nSur un autre PC"
    $script:Choisi = $script:Fichier
    # Le même Samsung sur une autre prise, un autre deuxième écran, et des profils tout neufs.
    $sam2 = '\\?\DISPLAY#SAM793F#5&9&UID4352#{g}'; $dell = '\\?\DISPLAY#DEL1234#5&9&UID4353#{g}'
    $script:Faux = @((& $ecran $dell $true 0), (& $ecran $sam2 $false 2560)); Show-Ecrans
    $neufs = @((New-Profil 'Bureautique' 'Bureau'), (New-Profil 'Jeu' 'Jeu'), (New-Profil 'Voiture' 'Jeu'))
    $script:Profils = @{ Liste = $neufs; Choix = @{ Bureau = $neufs[0].Id; Jeu = $neufs[1].Id }; Avant = New-Avant; Modeles = @('Epic') }
    $script:ChoixJeux = @{ Trouves = @(); Choix = @{ 'riot:val' = $neufs[1].Id; 'riot:lol' = $neufs[2].Id }; Ajoutes = @() }
    $script:Apparence = $ApparenceDepart.Clone(); Save-Options @{ RechercheAuto = $true; VueBatteries = 'Liste' }
    foreach ($id in $etats[0], $protege) { $Rangees[$id].Lu = 'Active' }   # $etats[1] y est déjà
    & $retrouver
    Test-Egal 'ce qu''elle contient' "$($UI.TitreFiche.Text) / $(@($script:LignesVues | ForEach-Object { $_.Nom }) -join ', ')" 'Retrouver mes réglages / 3 profils, Apparence et options, Réglages de Windows, Réglages à risque'
    Test-Egal 'les profils remplacés sont annoncés' $script:LignesVues[0].Detail 'Bureautique, Jeu, Fortnite « à moi » (Jeu). Ceux qui ont le même nom ici sont remplacés : Bureautique, Jeu. Avec le profil choisi pour chaque jeu.'
    Test-Egal 'seulement les réglages différents ici' "$($script:LignesVues[2].Detail -ceq "$($Rangees[$etats[0]].Reglage.Nom) (désactivé).") $($script:LignesVues[3].Detail -ceq "$($Rangees[$protege].Reglage.Nom) (désactivé). Dans les profils : $($Rangees[$protege].Reglage.Nom).")" 'True True'
    Test-Egal 'les protections ne sont pas cochées' (@($script:CopieLue.Parties | ForEach-Object { $_.Coche }) -join ' ') 'True True True False'
    Test-Egal 'la date et la version' ($UI.TexteFiche.Text -like "Copie du $((Get-Date).ToString('d MMMM yyyy', [Globalization.CultureInfo]'fr-FR')), faite avec la version $(Get-VersionOptiMonor). *") 'True'
    Save-Image '51-retrouver'
    Test-Egal 'rien ne change tout seul' ($UI.TexteFiche.Text -like '*Un profil ne change rien tant qu''il n''est pas appliqué.') 'True'
    Invoke-Clic $UI.FermerFiche; Test-Egal 'annuler : rien' "$($script:Profils.Liste.Count) $($script:Apparence.Theme) $($script:Changes.Count) $([IO.File]::Exists($FichierAvantCopie))" "3 $($ApparenceDepart.Theme) 0 False"
    Save-Barre @{ Actif = $false; Demarrage = $false; Prevenir = $false; Gauche = $false; Taille = 20; Masques = @(); Jeux = $true; Icones = $false; Raccourcis = $null; Rig = $false }
    & $retrouver; Test-Egal 'changement automatique activé : c''est dit' ($UI.TexteFiche.Text -like '*« Changer de profil tout seul » est activé, les profils repris s''appliqueront dès qu''un jeu*') 'True'
    Invoke-Clic $UI.ValiderFiche
    Test-Egal 'c''est dit, avec de quoi revenir en arrière' "$($UI.Statut.Text) $([IO.File]::Exists($FichierAvantCopie))" 'Ta copie est reprise. Ce qu''il y avait avant est gardé dans « Application\Donnees\avant-copie.json ». True'
    $p = Read-Profils; $j = $p.Liste | Where-Object { $_.Id -eq $jeu.Id }
    Test-Egal 'les profils, sans doublon, le tien en plus' "$((@($p.Liste | ForEach-Object { $_.Nom }) | Sort-Object) -join ', ') / $($p.Choix.Bureau -eq $bureau.Id) $($p.Choix.Jeu -eq $jeu.Id) / $(@($p.Modeles | Sort-Object) -join ',')" 'Bureautique, Fortnite « à moi », Jeu, Voiture / True True / Epic,Steam'
    Test-Egal 'le contenu du profil' "$($j.Souris.Frequence) $($j.Souris.Dpi) $($j.Alimentation.Veille) $($j.Alimentation.Mode -eq @($ModesPuissance.Keys)[2]) $($j.Applis.Discord) $($j.Taches.nordvpn) $($j.Services.Spooler) $($j.Reglages.Etats[$etats[0]])" '8000 1600 600,300 True Garder Fermer Impression Desactive'
    Test-Egal 'le même écran sur une autre prise est reconnu, l''autre attend' "$($j.Ecrans.Liste[0].Id -eq $sam2) $($j.Ecrans.Liste[0].Titre) $($j.Ecrans.Liste[0].Resolution) $($j.Ecrans.Liste[0].Frequence) $($j.Ecrans.Liste[0].Hdr) / $($j.Ecrans.Liste[1].Id -eq $len)" 'True Second screen 2560x1440 240 True / True'
    $c = Read-JsonGarde $FichierJeux
    Test-Egal 'le profil de chaque jeu, les choix d''ici suivent' "$($c.Choix.'steam:730' -eq $fortnite.Id) $($c.Choix.'epic:x') $($c.Choix.'riot:val' -eq $jeu.Id) $($c.Choix.'riot:lol' -eq $neufs[2].Id) / $(@($c.Ajoutes.Nom) -join ',') $(@($c.Trouves).Count)" 'True aucun True True / Mon jeu 1'
    $o = Read-Options; Test-Egal 'l''apparence et les options' "$($script:Apparence.Theme) $($script:Apparence.Transparence) $($o.RechercheAuto) $($o.MajIgnorees) $($o.VueBatteries) [$($o.Prive)]" 'Clair 12 False Steam Liste []'
    Test-Egal 'les réglages passent par le chemin habituel, sans les protections' ($script:Changes -join ',') "$($etats[0])=Desactive"
    Test-Egal 'ni dans les profils' $j.Reglages.Etats.ContainsKey($protege) 'False'
    & $retrouver; $script:CopieLue.Parties[-1].Coche = $true; $script:Changes = @(); Invoke-Clic $UI.ValiderFiche; $j = (Read-Profils).Liste | Where-Object { $_.Id -eq $jeu.Id }
    Test-Egal 'protections cochées : partout, comme dans la copie' "$($j.Reglages.Etats[$protege]) $($script:Changes -contains "$protege=Desactive")" 'Desactive True'
    Test-Egal 'une deuxième fois : pas de doublon' $(& $retrouver; Invoke-Clic $UI.ValiderFiche; @((Read-Profils).Liste).Count) 4
    $script:Choisi = $FichierAvantCopie; Test-Egal 'ce qu''il y avait avant se reprend aussi' $((Read-Copie $FichierAvantCopie).Profils.Count) 4

    Write-Host "`nUn fichier qui ne convient pas"
    $script:Choisi = Join-Path $Temp 'autre.json'; $avant = [IO.File]::ReadAllText($FichierProfils)
    foreach ($casse in @('vide', ''), @('pas du JSON', '{ "a": '), @('autre chose', '{"Liste":[]}'), @('une liste', '[1,2]'), @('sans version', '{"Format":"CopieOptiMonor"}')) {
        [IO.File]::WriteAllText($script:Choisi, $casse[1]); Set-Statut ''; & $retrouver
        Test-Egal $casse[0] "$($UI.Fiche.Visibility) $($UI.Statut.Text)" 'Collapsed Ce fichier n''est pas une copie faite par Opti Monor, ou il est abîmé.'
    }
    [IO.File]::WriteAllText($script:Choisi, '{"Format":"CopieOptiMonor","Version":2}'); & $retrouver; Test-Egal 'version plus récente' ($UI.Statut.Text -like 'Cette copie vient d''une version plus récente*') 'True'
    # Écrit à la main par quelqu'un de mal intentionné.
    $piege = @{ Format = 'CopieOptiMonor'; Version = 1; Date = 'hier'; Application = '<x>'; Apparence = @{ Theme = 'Rose'; Transparence = 9999; Flou = 'x' }; Options = @{ MajIgnorees = @('a;b"c'); Autre = 1 }
        Jeux = @{ Choix = @{ a = 'inconnu' }; Ajoutes = @(@{ Nom = 'x'; Chemin = '\\serveur\x.exe' }, @{ Nom = 'y'; Chemin = 'C:\Windows\notepad.txt' }) }
        Reglages = @(@{ Id = 'Inconnu'; Etat = 'Active' }, @{ Id = $etats[0]; Etat = 'Supprime' }, @{ Id = $protege; Etat = 'Desactive' })
        Profils = @{ Choix = @{ Jeu = 'zzz' }; Modeles = @('Faux'); Liste = @(
                @{ Id = 'abc" & calc'; Nom = 'A'; Mode = 'Jeu' }, @{ Id = '0123abcd'; Nom = 'B'; Mode = 'Autre' }, @{ Id = '0123abce'; Nom = " `n "; Mode = 'Jeu' }
                @{ Id = '0123abcf'; Nom = ("Nom`ntrès " + 'long ' * 20); Mode = 'Jeu'; Lanceur = 'Faux'; Souris = @{ Frequence = 12345; Dpi = 'x' }; Alimentation = @{ Mode = 'x & calc'; Veille = '600; calc'; Ecran = '300'; Autre = '1' }
                    Ecrans = @{ Liste = @(@{ Id = 'E'; Resolution = '1x1; calc'; Frequence = 99999; Hdr = 'oui' }) }; Reglages = @{ Inclus = $true; Etats = @{ $protege = 'Desactive'; $jamais = 'Desactive'; $etats[0] = 'Active'; $etats[1] = 'Nimporte'; Faux = 'Active' } } }) } }
    [IO.File]::WriteAllText($script:Choisi, (ConvertTo-Json -InputObject $piege -Depth 8)); $c = Read-Copie $script:Choisi
    $q = $c.Profils[0]
    Test-Egal 'profils : le seul utilisable, avec un nom court' "$($c.Profils.Count) $($q.Nom.Length -le 30) $($q.Nom -match '\n') [$($q.Lanceur)] $($c.Choix.Count) $(@($c.Modeles).Count)" '1 True False [] 0 0'
    Test-Egal 'valeurs impossibles retirées' "$($q.Souris.Frequence) [$($q.Souris.Dpi)] $(@($q.Alimentation.Keys) -join ',') [$($q.Ecrans.Liste[0].Resolution)] $($q.Ecrans.Liste[0].Frequence) [$($q.Ecrans.Liste[0].Hdr)] $(@($q.Reglages.Etats.Keys) -join ',')" "0 [] Ecran [] 0 [] $($etats[0])"
    Test-Egal 'ce qui n''a pas sa place dans un profil n''est même pas proposé' "$(@($c.Proteges.'0123abcf'.Keys) -join ',')" $protege
    Test-Egal 'jeux, options et réglages inconnus aussi' "$($c.Jeux.Count) $(@($c.Ajoutes).Count) $(@($c.Options.MajIgnorees).Count) $(@($c.Options.Keys).Count) $($c.Reglages.Count) $($c.Protections.Count) [$($c.Application)]" '0 0 0 2 0 1 []'
    & $retrouver; Test-Egal 'une protection à couper : jamais cochée d''avance, avec l''avertissement' "$($script:CopieLue.Parties[-1].Cle) $($script:CopieLue.Parties[-1].Coche) $($script:LignesVues[-1].Souci)" 'Protections False Coche seulement si cette copie est bien la tienne.'
    foreach ($partie in $script:CopieLue.Parties) { $partie.Coche = $partie.Cle -eq 'Allure' }; $script:Changes = @(); Invoke-Clic $UI.ValiderFiche
    Test-Egal 'apparence ramenée à des valeurs possibles' "$($script:Apparence.Theme) $($script:Apparence.Transparence) $($script:Apparence.Flou)" "$($ApparenceDepart.Theme) 80 $($ApparenceDepart.Flou)"
    Test-Egal 'le reste n''a pas bougé' "$([IO.File]::ReadAllText($FichierProfils) -ceq $avant) $($script:Changes.Count)" 'True 0'

    # Tout ce qui protège le PC, l'ouvre à d'autres ou coupe la connexion : jamais dans la partie cochée d'avance, et nommé en entier.
    $risques = 'Defender', 'SmartScreen', 'Uac', 'MisesAJour', 'ServiceMaj', 'PilotesWindowsUpdate', 'PartageReseau', 'BureauDistance', 'WiFi', 'Bluetooth'
    foreach ($id in $risques) { $Rangees[$id].Lu = 'Active' }
    $piege.Reglages = @($risques | ForEach-Object { @{ Id = $_; Etat = 'Desactive' } }); $piege.Profils.Liste = @(@{ Id = '0123abcf'; Nom = 'Abîmé'; Mode = 'Jeu'; Date = 'hier'; Applis = @{ Discord = 'Garder'; Autre = 'Lancer' }; Taches = @{ 'a.exe (Appli)' = 'Fermer'; 'b" -Action "x' = 'Fermer' }
            Services = @{ 'Intel(R) TPM Service' = 'Intel'; 'MSSQL$X' = 'SQL'; 'x" -Rouvrir "y' = 'a'; 'c|d' = 'b'; 'fin\' = 'c' } })
    [IO.File]::WriteAllText($script:Choisi, (ConvertTo-Json -InputObject $piege -Depth 8)); & $retrouver
    $partie = $script:CopieLue.Parties[-1]
    Test-Egal 'à risque : à part, pas coché, tous nommés' "$($partie.Cle) $($partie.Coche) $(@($script:CopieLue.Parties | Where-Object { $_.Cle -eq 'Reglages' }).Count) $(@($risques | Where-Object { -not $partie.Detail.Contains($Rangees[$_].Reglage.Nom) }).Count)" 'Protections False 0 0'
    Test-Egal 'rallumer une protection n''est pas un risque' "$(Test-Risque $Rangees.Uac.Reglage 'Active') $(Test-Risque $Rangees.WiFi.Reglage 'Active') $(Test-Risque $Rangees.MisesAJour.Reglage 'Active')" 'False False True'
    $script:Changes = @(); Invoke-Clic $UI.ValiderFiche; $j = (Read-Profils).Liste | Where-Object { $_.Id -eq '0123abcf' }
    Test-Egal 'rien de tout ça n''est changé' $script:Changes.Count 0
    Test-Egal 'noms piégés retirés, vrais noms gardés' "$(@($j.Services.Keys | Sort-Object) -join ',') / $(@($j.Taches.Keys) -join ',') / $(@($j.Applis.Keys) -join ',')" 'Intel(R) TPM Service,MSSQL$X / a.exe (Appli) / Discord'
    Test-Egal 'date illisible : sans date, et l''onglet Profils s''affiche' "[$($j.Date)] $(Format-Date 'hier')" '[] Enregistré'

    Write-Host "`nPas maintenant"
    $script:EnJeu = $true; & $retrouver; Test-Egal 'en mode Jeu' "$($UI.Fiche.Visibility) $($UI.Statut.Text)" 'Collapsed Repasse d''abord en Bureautique, puis recommence.'; $script:EnJeu = $false
    Set-Couleurs; Save-Image '50-application'
    Update-Index
    Test-Egal 'trouvé par la recherche' "$(@(Find-Reglages 'sauvegarder')[0].Titre), $(@(Find-Reglages 'restaurer mes profils')[0].Titre)" 'Garder une copie, Retrouver une copie'
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    $script:Occupe = $false; $script:Essai = $null
    if ($Fenetre) { $Fenetre.Close() }
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
