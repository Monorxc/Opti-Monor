# Vérifie ce que la fenêtre « Appliquer » annonce : c'est exactement ce que le moteur fait ensuite.
# Fausses clés de registre, faux services, fausses tâches : rien n'est changé sur le PC.
#   powershell -File Tests-Effets.ps1
$ErrorActionPreference = 'Stop'
$Base = 'HKCU:\Software\OptiMonorEffets'
$Temp = Join-Path ([IO.Path]::GetTempPath()) "OptiMonorEffets-$PID"
$script:Echecs = 0

function Test-Egal([string]$Nom, $Obtenu, $Attendu) {
    if ("$Obtenu" -ceq "$Attendu") { Write-Host "  [OK] $Nom" -ForegroundColor Green }
    else { $script:Echecs++; Write-Host "  [KO] $Nom : obtenu '$Obtenu', attendu '$Attendu'" -ForegroundColor Red }
}

New-Item -ItemType Directory -Path $Temp | Out-Null
Remove-Item $Base -Recurse -Force -ErrorAction SilentlyContinue
New-Item $Base -Force | Out-Null

@'
@{ Groupes = @( @{ Nom = 'Test'; Reglages = @(
    @{ Id = 'Reg'; Nom = 'Registre'; Registre = @(
        @{ Chemin = 'HKCU:\Software\OptiMonorEffets\A'; Nom = 'Un'; Active = 1; Desactive = 0 }
        @{ Chemin = 'HKCU:\Software\OptiMonorEffets\A'; Nom = 'Deux'; Active = $null; Desactive = 1 }
        @{ Chemin = 'HKCU:\Software\OptiMonorEffets\A'; Nom = 'Menage'; Active = $null; NettoyageSeul = $true } ) }
    @{ Id = 'Voix'; Nom = 'Voix'; Registre = @( @{ Chemin = 'HKCU:\Software\OptiMonorEffets\B'; Nom = 'Accepte'; Active = 1; Desactive = 0; AbsentCoupe = $true } ) }
    @{ Id = 'Svc'; Nom = 'Mises a jour'; Services = @(
        @{ Nom = 'OmtAuto'; Active = 'Auto' }
        @{ Nom = 'OmtManuel'; Active = 'Manuel' }
        @{ Nom = 'OmtGarde'; Active = 'Manuel'; GarderActif = $true }
        @{ Nom = 'OmtAbsent'; Active = 'Auto' } ) }
    @{ Id = 'Autre'; Nom = 'Le meme service'; Services = @( @{ Nom = 'OmtManuel'; Active = 'Auto' } ) }
    @{ Id = 'Tac'; Nom = 'Taches'; Taches = @('\Test\Une', '\Test\Deux', '\Test\Absente') }
    @{ Id = 'Bcd'; Nom = 'Demarrage'; Redemarrage = $true; Demarrage = @( @{ Nom = 'essai'; Active = $null; Desactive = 'Yes' } ) }
    @{ Id = 'Virt'; Nom = 'Fonctions'; Redemarrage = $true; Fonctions = @('FonctionA', 'FonctionAbsente') }
    @{ Id = 'Prog'; Nom = 'Programme absent'; Presence = @('%TEMP%\OptiMonor-nexiste-pas'); Registre = @( @{ Chemin = 'HKCU:\Software\OptiMonorEffets\C'; Nom = 'Trois'; Active = 1; Desactive = 0 } ) }
    @{ Id = 'Prog2'; Nom = 'Programme present'; Presence = @('%TEMP%\OptiMonor-nexiste-pas', '%SystemRoot%'); Registre = @( @{ Chemin = 'HKCU:\Software\OptiMonorEffets\C'; Nom = 'Trois'; Active = 1; Desactive = 0 } ) }
    @{ Id = 'Mix'; Nom = 'Un peu de tout'; Registre = @( @{ Chemin = 'HKCU:\Software\OptiMonorEffets\E'; Nom = 'Valeur'; Active = 1; Desactive = 0 } ); Taches = @('\Test\Une', '\Test\Trois'); Services = @( @{ Nom = 'OmtAuto'; Active = 'Auto' } ) }
) }
  @{ Nom = 'Vie privee'; Onglet = 'OngletConfidentialite'; Reglages = @(
    @{ Id = 'Conf'; Nom = 'Accord'; Registre = @( @{ Chemin = 'HKCU:\Software\OptiMonorEffets\D'; Nom = 'Accord'; Active = 1; Desactive = 0 } ) }
) } ) }
'@ | Set-Content -LiteralPath "$Temp\catalogue.psd1" -Encoding UTF8

try {
    . (Join-Path $PSScriptRoot 'Moteur.ps1') -Catalogue "$Temp\catalogue.psd1" -Donnees "$Temp\Donnees" -RacineServices "$Base\Services"
    . (Join-Path $PSScriptRoot 'Effets.ps1')

    # ---- Faux Windows ----
    $script:FauxBcd = @{ nx = 'OptIn' }; $script:FauxFonctions = @{ FonctionA = $false }; $script:Tetu = ''
    function Read-Bcd { $script:FauxBcd.Clone() }
    function Set-Bcd($Nom, $Valeur) { if ($null -eq $Valeur) { $script:FauxBcd.Remove($Nom) } else { $script:FauxBcd[$Nom] = $Valeur } }
    function Get-Fonction($Nom) { $script:FauxFonctions[$Nom] }
    function Get-Fonctions($Noms) { $lues = @{}; foreach ($n in $Noms) { $lues[$n] = $script:FauxFonctions[$n] }; $lues }
    function Set-Fonction($Nom, $Active) { $script:FauxFonctions[$Nom] = $Active }
    $script:TacheRefusee = ''
    function Set-TachePlanifiee([string]$Chemin, [bool]$Active) { if ($Chemin -eq $script:TacheRefusee) { throw "la tâche $(Split-Path $Chemin -Leaf) n'a pas accepté le changement" }; $script:Taches[$Chemin] = $Active }
    $script:Services = [ordered]@{}
    function Get-ServicesWindows { $script:Services.Values }
    function Get-Service { [CmdletBinding()] param([string]$Name) $script:Services[$Name] }
    function Start-Service { [CmdletBinding()] param($InputObject) $InputObject.Status = 'Running' }
    function Stop-ServiceReglage([string]$Nom) { if ($Nom -eq $script:Tetu) { return $false }; $script:Services[$Nom].Status = 'Stopped'; $true }
    function Write-Erreur($Erreur) { $script:Echecs++; Write-Host "  [KO] erreur notée : $Erreur" -ForegroundColor Red }

    function Reset-Pc($Demarrages) {
        Remove-Item "$Base\*" -Recurse -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath "$Temp\Donnees" -Recurse -Force -ErrorAction SilentlyContinue
        $script:Services.Clear(); $script:Tetu = ''; $script:TacheRefusee = ''; $script:FonctionsLues = @{}
        foreach ($nom in $Demarrages.Keys) {
            New-Item "$Base\Services\$nom" -Force | Out-Null
            New-ItemProperty "$Base\Services\$nom" -Name Start -Value $Demarrages[$nom][0] -PropertyType DWord | Out-Null
            $script:Services[$nom] = [pscustomobject]@{ Name = $nom; ServiceName = $nom; DisplayName = "Service $nom"; Status = $(if ($Demarrages[$nom][1]) { 'Running' } else { 'Stopped' }) }
        }
        $script:Taches = @{ '\Test\Une' = $true; '\Test\Deux' = $false }
        [Lecteur]::FaussesTaches = $script:Taches
        $script:FauxBcd = @{ nx = 'OptIn' }; $script:FauxFonctions = @{ FonctionA = $false }
    }
    $Rangees = [ordered]@{}; foreach ($r in Get-Reglages) { $Rangees[$r.Id] = @{ Reglage = $r } }
    $texte = { param($effets) @($effets | ForEach-Object { "$($_.Nom) : $($_.Avant) > $($_.Apres)$(if ($_.Souci) { " ! $($_.Souci)" })" }) -join ' | ' }
    $normal = [ordered]@{ OmtAuto = @(2, $true); OmtManuel = @(3, $true); OmtGarde = @(3, $false) }

    Write-Host "`nAnnoncé, puis fait : la même chose"
    # Chaque réglage, depuis plusieurs états de départ, dans tous les ordres utiles.
    $faux = 0; $essais = 0
    foreach ($depart in $normal, ([ordered]@{ OmtAuto = @(4, $false); OmtManuel = @(4, $false); OmtGarde = @(3, $true) }), ([ordered]@{ OmtAuto = @(3, $false); OmtManuel = @(2, $true); OmtGarde = @(2, $true) })) {
        foreach ($suite in @('Desactive', 'Active', 'Origine'), @('Active', 'Desactive', 'Origine'), @('Desactive', 'Origine', 'Active')) {
            foreach ($avant in 'rien', 'actif', 'coupe') {
                Reset-Pc $depart
                New-Item "$Base\A" -Force | Out-Null; New-Item "$Base\B" -Force | Out-Null; New-Item "$Base\D" -Force | Out-Null
                if ($avant -eq 'actif') { Set-ItemProperty "$Base\A" Un 3 -Type DWord; Set-ItemProperty "$Base\A" Menage 'x'; Set-ItemProperty "$Base\B" Accepte 1 -Type DWord; Set-ItemProperty "$Base\D" Accord 1 -Type DWord }
                if ($avant -eq 'coupe') { Set-ItemProperty "$Base\A" Un 0 -Type DWord; Set-ItemProperty "$Base\A" Deux 1 -Type DWord; Set-ItemProperty "$Base\B" Accepte 0 -Type DWord; Set-ItemProperty "$Base\D" Accord 0 -Type DWord; $script:FauxBcd.essai = 'Yes' }
                foreach ($voulu in $suite) {
                    $demandes = @('Reg', 'Voix', 'Conf', 'Svc', 'Autre', 'Tac', 'Bcd', 'Virt' | ForEach-Object { @{ Id = $_; Voulu = $voulu } })
                    if ($voulu -eq 'Origine') { $demandes = @($demandes | Where-Object { (Read-Suivi).Origine[$_.Id] }) }
                    $prevus = @(Get-Effets $demandes)
                    $resultats = @(Invoke-Changements $demandes)
                    foreach ($r in $resultats | Where-Object { -not $_.Ok }) { $faux++; Write-Host "     refusé : $($r.Id) $voulu $($r.Message)" }
                    $relus = @{}; foreach ($e in Get-Effets $demandes) { $relus[$e.Cle] = $e.Avant }
                    foreach ($p in $prevus) {
                        if ($p.Detail -like 'Fonction*') { continue }
                        $essais++
                        if ($relus[$p.Cle] -cne $p.Apres) { $faux++; if ($faux -lt 6) { Write-Host "     $avant, $voulu, $($p.Nom) : annoncé '$($p.Apres)', en vrai '$($relus[$p.Cle])'" } }
                    }
                }
            }
        }
    }
    Test-Egal 'aucun écart' "$faux $($essais -gt 400)" '0 True'

    Write-Host "`nCe qui est écrit"
    Reset-Pc $normal
    $e = @(Get-Effets @(@{ Id = 'Svc'; Voulu = 'Desactive' }))
    Test-Egal 'services : le vrai nom, l''état, ceux qu''on garde ne bougent pas' (& $texte $e) 'Service OmtAuto : en marche, automatique > arrêté, désactivé | Service OmtManuel : en marche, manuel > arrêté, désactivé | Service OmtGarde : arrêté, manuel > arrêté, manuel'
    Test-Egal 'le compte ne prend que ce qui change' (Format-CompteEffets $e) '2 services'
    $e = @(Get-Effets @(@{ Id = 'Tac'; Voulu = 'Desactive' }))
    Test-Egal 'tâches : celle qui n''existe pas n''est pas montrée' "$(& $texte $e) / $($e[0].Detail) / $(Format-CompteEffets $e)" 'Une : activée > désactivée | Deux : désactivée > désactivée / Test / 1 tâche planifiée'
    $e = @(Get-Effets @(@{ Id = 'Reg'; Voulu = 'Desactive' }))
    Test-Egal 'registre' "$(& $texte $e) / $($e[0].Detail)" 'Un : absent > 0 | Deux : absent > 1 | Menage : absent > absent / HKCU\Software\OptiMonorEffets\A'
    Test-Egal 'démarrage de Windows : pas encore lu, donc inconnu' (& $texte @(Get-Effets @(@{ Id = 'Bcd'; Voulu = 'Desactive' }))) 'essai : inconnu > Yes'
    Test-Egal 'fonction de Windows à installer, l''absente est ignorée' (& $texte @(Get-Effets @(@{ Id = 'Virt'; Voulu = 'Active' }))) 'FonctionA : désactivée > activée'
    $tout = @(Get-Effets @('Svc', 'Tac', 'Reg' | ForEach-Object { @{ Id = $_; Voulu = 'Desactive' } }))
    Test-Egal 'plusieurs sortes' (Format-CompteEffets $tout) '2 services, 1 tâche planifiée et 2 valeurs du registre'
    Test-Egal 'rien' "[$(Format-CompteEffets @())] $(@(Get-Effets @()).Count) $(@(Get-Effets @(@{ Id = 'Nexiste'; Voulu = 'Active' })).Count)" '[] 0 0'
    Test-Egal 'deux réglages, un même service : une seule ligne, l''état final' (& $texte @(Get-Effets @(@{ Id = 'Autre'; Voulu = 'Desactive' }, @{ Id = 'Svc'; Voulu = 'Active' }) | Where-Object { $_.Detail -eq 'OmtManuel' })) 'Service OmtManuel : en marche, manuel > arrêté, manuel'
    Test-Egal 'et les deux noms' (@(Get-Effets @(@{ Id = 'Autre'; Voulu = 'Desactive' }, @{ Id = 'Svc'; Voulu = 'Active' }) | Where-Object { $_.Detail -eq 'OmtManuel' }).Reglage) 'Le meme service, Mises a jour'
    Test-Egal 'une valeur très longue est coupée' (Format-ValeurRegistre @{ Existe = $true; Valeur = 'a' * 60 }) ('a' * 30 + '...')

    Write-Host "`nAprès : ce que Windows répond vraiment"
    Reset-Pc $normal; $script:Tetu = 'OmtAuto'
    $d = @(@{ Id = 'Svc'; Voulu = 'Desactive' }, @{ Id = 'Tac'; Voulu = 'Desactive' }); $prevus = @(Get-Effets $d); $r = @(Invoke-Changements $d)
    Test-Egal 'un service qui ne veut pas s''arrêter : c''est dit' (& $texte @(Compare-Effets $prevus $r)) 'Service OmtAuto : en marche, automatique > en marche, désactivé ! S''arrêtera au prochain redémarrage. | Service OmtManuel : en marche, manuel > arrêté, désactivé | Une : activée > désactivée'
    Reset-Pc $normal
    $prevus = @(Get-Effets $d); $r = @(Invoke-Changements $d); $script:Taches['\Test\Une'] = $true
    Test-Egal 'une tâche rallumée aussitôt : c''est dit' (& $texte @(Compare-Effets $prevus $r | Where-Object { $_.Partie -eq 'Taches' })) 'Une : activée > activée ! Windows n''a pas gardé ce changement.'
    $r[1].Ok = $false
    Test-Egal 'un réglage refusé n''est pas annoncé comme fait' (@(Compare-Effets $prevus $r | ForEach-Object { $_.Partie } | Select-Object -Unique) -join ' ') 'Services'

    Write-Host "`nUne tâche refusée"
    Reset-Pc $normal; $script:Taches['\Test\Trois'] = $true; $script:TacheRefusee = '\Test\Une'
    $d = @(@{ Id = 'Mix'; Voulu = 'Desactive' }); $prevus = @(Get-Effets $d); $r = @(Invoke-Changements $d)
    Test-Egal 'le reste est fait quand même, et c''est dit' "$($r[0].Ok) $($r[0].Message) / $($script:Taches['\Test\Trois']) $((Get-Valeur "$Base\E" 'Valeur').Valeur) $((Get-DemarrageService OmtAuto).Start)" 'False la tâche Une n''a pas accepté le changement. Le reste est fait / False 0 4'
    $effets = @(Compare-Effets $prevus $r)
    Test-Egal 'le détail montre ce qui a changé et ce qui a refusé' (& $texte $effets) 'Service OmtAuto : en marche, automatique > arrêté, désactivé | Une : activée > activée ! Windows n''a pas gardé ce changement. | Trois : activée > désactivée | Valeur : absent > 0'
    Test-Egal 'le réglage a bien bougé' "$(Get-Bouges $effets)" 'Mix'
    $r = @(Invoke-Changements @(@{ Id = 'Mix'; Voulu = 'Origine' })); $script:TacheRefusee = ''
    Test-Egal 'retour à l''origine : rien à refaire pour elle' "$($r[0].Ok) $($script:Taches['\Test\Trois']) $((Get-DemarrageService OmtAuto).Start) $((Get-Valeur "$Base\E" 'Valeur').Existe)" 'True True 2 False'
    Reset-Pc $normal; $script:Taches['\Test\Trois'] = $true; [void](Invoke-Changements $d); $script:TacheRefusee = '\Test\Une'
    $r = @(Invoke-Changements @(@{ Id = 'Mix'; Voulu = 'Origine' })); $script:TacheRefusee = ''
    Test-Egal 'refusée au retour : le reste revient, et on peut réessayer' "$($r[0].Ok) $($script:Taches['\Test\Trois']) $((Get-DemarrageService OmtAuto).Start) $([bool](Read-Suivi).Origine.Mix)" 'False True 2 True'
    [void](Invoke-Changements @(@{ Id = 'Mix'; Voulu = 'Origine' })); Test-Egal 'au deuxième essai, tout est revenu' "$($script:Taches['\Test\Une']) $([bool](Read-Suivi).Origine.Mix)" 'True False'

    Write-Host "`nPhoto d'origine, accord, fonctions"
    Reset-Pc $normal; $script:Taches['\Test\Deux'] = $true; $d = @(@{ Id = 'Tac'; Voulu = 'Desactive' })
    [void](Invoke-Changements $d); $script:Taches['\Test\Absente'] = $true; [void](Invoke-Changements $d); $coupee = $script:Taches['\Test\Absente']
    [void](Invoke-Changements @(@{ Id = 'Tac'; Voulu = 'Origine' }))
    Test-Egal 'une tâche arrivée après la photo revient aussi' "$coupee $($script:Taches['\Test\Absente']) $($script:Taches['\Test\Une']) $($script:Taches['\Test\Deux'])" 'False True True True'
    Reset-Pc $normal; New-Item "$Base\D" -Force | Out-Null
    [void](Invoke-Changements @(@{ Id = 'Conf'; Voulu = 'Desactive' })); $coupe = (Get-Valeur "$Base\D" 'Accord').Valeur; [void](Invoke-Changements @(@{ Id = 'Conf'; Voulu = 'Active' }))
    Test-Egal 'un accord jamais donné n''est pas écrit en réactivant' "$coupe $((Get-Valeur "$Base\D" 'Accord').Existe)" '0 False'
    Reset-Pc $normal; $d = @(@{ Id = 'Virt'; Voulu = 'Active' }); $prevus = @(Get-Effets $d); $r = @(Invoke-Changements $d)
    Test-Egal 'une fonction installée reste dans le compte rendu' (& $texte @(Compare-Effets $prevus $r)) 'FonctionA : désactivée > activée'
    $script:FauxFonctions.FonctionA = $false; Test-Egal 'ou attend le redémarrage' (& $texte @(Compare-Effets $prevus $r)) 'FonctionA : désactivée > désactivée ! S''installera au prochain redémarrage.'

    Write-Host "`nTâches, programme absent, valeur absente"
    Reset-Pc $normal
    $etat = { param($id) Get-EtatReglage $Rangees[$id].Reglage (Read-Suivi) }
    Test-Egal 'une sur deux : en partie, et réservé aux administrateurs' "$(& $etat Tac) $($Rangees.Tac.Reglage.Admin)" 'Partiel True'
    [void](Invoke-Changements @(@{ Id = 'Tac'; Voulu = 'Desactive' })); $coupe = & $etat Tac
    [void](Invoke-Changements @(@{ Id = 'Tac'; Voulu = 'Active' })); $rallume = & $etat Tac
    [void](Invoke-Changements @(@{ Id = 'Tac'; Voulu = 'Origine' }))
    Test-Egal 'coupées, rallumées, puis comme au début' "$coupe $rallume $($script:Taches['\Test\Une']) $($script:Taches['\Test\Deux']) $($script:Taches.Count)" 'Desactive Active True False 2'
    $script:Taches.Clear(); Test-Egal 'aucune tâche sur ce PC' (& $etat Tac) 'Absent'
    Test-Egal 'programme absent, puis présent' "$(& $etat Prog) $(& $etat Prog2)" 'Absent Active'
    $avant = & $etat Voix; [void](Invoke-Changements @(@{ Id = 'Voix'; Voulu = 'Active' }))
    Test-Egal 'absent veut dire coupé : activer écrit la valeur' "$avant $(& $etat Voix) $((Get-Valeur "$Base\B" 'Accepte').Valeur)" 'Desactive Active 1'
    [Lecteur]::FaussesTaches = $null
    Test-Egal 'une vraie tâche absente : rien, sans erreur' "[$(Get-TachePlanifiee '\OptiMonor\Nexiste\Pas')]" '[]'
    $vraie = (New-Object -ComObject Schedule.Service); $vraie.Connect(); $une = @($vraie.GetFolder('\Microsoft\Windows\Defrag').GetTasks(1))[0]
    if ($une) { Test-Egal 'une vraie tâche : le même état que dans Windows' (Get-TachePlanifiee $une.Path) $une.Enabled }
}
catch { $script:Echecs++; Write-Host "  [KO] arrêt : $($_.Exception.Message)`n$($_.ScriptStackTrace)" -ForegroundColor Red }
finally {
    if ('Lecteur' -as [type]) { [Lecteur]::FaussesTaches = $null }
    Remove-Item $Base -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Temp -Recurse -Force -ErrorAction SilentlyContinue
}

if ($script:Echecs) { Write-Host "`n$($script:Echecs) échec(s)" -ForegroundColor Red; exit 1 }
Write-Host "`nTout est bon." -ForegroundColor Green
