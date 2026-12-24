# Onglet Événements : lit l'Observateur d'événements de Windows, trie les messages et les traduit (Evenements.psd1).
# Chargé par Application.ps1, et relancé à part pour ne pas figer la fenêtre pendant la lecture :
#   -Analyser -Vers <fichier.json>    écrit ce qui a été trouvé
# Lecture seule, sans droits administrateur. Rien n'est envoyé : « Chercher » ouvre le navigateur avec le nom technique du message.
param([switch]$Analyser, [string]$Vers)

$CatalogueEvenements = Join-Path $PSScriptRoot 'Evenements.psd1'
$MaximumLu = 20000          # au-delà, les plus anciens sont laissés
$script:MessagesConnus = $null
$script:ConnusTrouves = @{}
. $(if ('Chargeur' -as [type]) { [Chargeur]::Script((Join-Path $PSScriptRoot 'EcransBleus.ps1')) } else { Join-Path $PSScriptRoot 'EcransBleus.ps1' })

# ------------------------------------------------------------------ Lire ------

# Seul point de contact avec le journal : les tests le remplacent. Un message dont Windows n'a plus le texte fait une erreur, mais les
# autres arrivent quand même : seule une lecture qui ne donne rien du tout est une panne. Et aucun message, ce n'est pas une erreur.
function Read-Journal($Filtre, [int]$Maximum = 500, [switch]$Ancien) {
    $panne = $null; $erreurs = $null
    $lus = @(try { Get-WinEvent -FilterHashtable $Filtre -MaxEvents $Maximum -Oldest:$Ancien -ErrorAction SilentlyContinue -ErrorVariable erreurs } catch { $panne = $_ })
    if (-not $lus -and -not ($erreurs.FullyQualifiedErrorId -like 'NoMatching*')) { if ($panne) { throw $panne } elseif ($erreurs) { throw $erreurs[0] } }
    $lus
}

function Get-Connus { if (-not $script:MessagesConnus) { $script:MessagesConnus = Import-PowerShellDataFile -LiteralPath $CatalogueEvenements }; $script:MessagesConnus }

function Find-Connu([string]$Source, [int]$Id) {
    $cle = "$Source $Id"
    if (-not $script:ConnusTrouves.ContainsKey($cle)) { $script:ConnusTrouves[$cle] = (Get-Connus).Evenements | Where-Object { $Source -in $_.Source -and (-not $_.Id -or $Id -in $_.Id) } | Select-Object -First 1 }
    $script:ConnusTrouves[$cle]
}

# Le programme ou le service dont parle le message.
function Get-SujetEvenement($Evenement, $Connu) {
    if (-not $Connu -or $null -eq $Connu.Sujet) { return '' }
    $texte = "$($Evenement.Properties[$Connu.Sujet].Value)".Trim()
    if ($Connu.Motif) { return [regex]::Match($texte, $Connu.Motif).Groups[1].Value }
    if ($texte -eq 'svchost.exe' -and $Evenement.Properties.Count -gt 3) { return "$texte ($($Evenement.Properties[3].Value))" }   # svchost fait tourner tous les services : le fichier en cause dit lequel
    $texte
}

function Get-MessageEvenement($Evenement) {
    $texte = try { "$($Evenement.Message)".Trim() } catch { '' }
    if (-not $texte) { $texte = @($Evenement.Properties | ForEach-Object { $_.Value } | Where-Object { $_ -isnot [byte[]] -and "$_".Trim() }) -join "`n" }   # le programme qui l'a écrit n'est plus installé
    if ($texte.Length -gt 1500) { $texte.Substring(0, 1500) + '...' } else { $texte }
}

# Windows écrit le même code de plusieurs façons : 159, 0x0000009f ou 0x1000009f.
function ConvertTo-CodeErreur($Valeur) {
    $m = [regex]::Match("$Valeur", '^\s*(0x)?([0-9a-fA-F]+)')
    if (-not $m.Success) { return '' }
    $nombre = if ($m.Groups[1].Success) { [Convert]::ToInt64($m.Groups[2].Value, 16) } else { [long]$m.Groups[2].Value }
    if (($nombre -shr 28) -eq 1) { $nombre = $nombre -band 0x0FFFFFFF }   # 0xC000021A, lui, s'écrit en entier
    if ($nombre) { '0x{0:X}' -f $nombre } else { '' }
}

# Erreurs du processeur, de la mémoire ou du PCI Express. Sauf la 17 (PCI Express, corrigée toute seule) : certains PC en
# notent des milliers sans conséquence, et elles cacheraient les autres.
function Read-ErreursMaterielles {
    $source = @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-WHEA-Logger' }
    Read-Journal ($source + @{ Level = 1, 2 })
    Read-Journal ($source + @{ Level = 3; Id = 2, 19, 21, 23, 25, 27, 28, 29, 41, 43, 45, 47, 49 })
}

# Tous les plantages du PC gardés dans le journal, du plus récent au plus ancien.
# Type : EcranBleu, Bouton (éteint en maintenant le bouton), Arret, Materiel, Pilote. Les deux derniers comptent par jour.
# Une erreur du matériel ou du pilote graphique notée autour d'un plantage en fait partie : elle s'ajoute à sa ligne
# (Materiel et Pilote = combien) au lieu de compter pour un plantage de plus.
function Get-Plantages {
    $bleus = @(Read-Journal @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-WER-SystemErrorReporting'; Id = 1001 } | ForEach-Object {
            $dit = "$($_.Properties[0].Value)"
            @{ Date = $_.TimeCreated; Code = ConvertTo-CodeErreur $dit; Parametres = @([regex]::Matches($dit, '0x[0-9a-fA-F]+') | Select-Object -Skip 1 | ForEach-Object { $_.Value }); Fichier = $(if ($_.Properties.Count -gt 1) { "$($_.Properties[1].Value)" }); Vu = $false }
        })
    $arrets = @(
        foreach ($e in Read-Journal @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Power'; Id = 41 }) {
            $code = ConvertTo-CodeErreur $e.Properties[0].Value
            # Le rapport d'un écran bleu s'écrit juste après, au même démarrage. Il ne sert qu'une fois : deux écrans bleus peuvent se suivre.
            $rapport = $bleus | Where-Object { $ecart = ($_.Date - $e.TimeCreated).TotalMinutes; -not $_.Vu -and $ecart -gt -1 -and $ecart -lt 15 } | Sort-Object { $_.Date } | Select-Object -First 1
            if ($rapport) { $rapport.Vu = $true; if (-not $code) { $code = $rapport.Code } }
            $p = @{ Date = $e.TimeCreated; Code = $code; Nombre = 1; Type = $(if ($code) { 'EcranBleu' } elseif ([long]"0$($e.Properties[6].Value)") { 'Bouton' } else { 'Arret' }) }
            if ($code) { $p.Fichier = $rapport.Fichier; $p.Parametres = @(if ($rapport.Parametres) { $rapport.Parametres } else { 1..4 | ForEach-Object { '0x{0:x}' -f $e.Properties[$_].Value } }) }
            $p
        }
        foreach ($b in $bleus) { if (-not $b.Vu) { @{ Date = $b.Date; Code = $b.Code; Nombre = 1; Type = 'EcranBleu'; Fichier = $b.Fichier; Parametres = $b.Parametres } } }
    )
    $parJour = [ordered]@{}
    foreach ($m in @(Read-ErreursMaterielles) + @(Read-Journal @{ LogName = 'System'; ProviderName = 'Display'; Id = 4101 })) {
        if (-not $m) { continue }
        $type = if ($m.ProviderName -eq 'Display') { 'Pilote' } else { 'Materiel' }
        $plantage = $arrets | Where-Object { [math]::Abs(($_.Date - $m.TimeCreated).TotalMinutes) -lt 15 } | Select-Object -First 1
        if ($plantage) { $plantage[$type] = 1 + $plantage[$type]; continue }
        $cle = "$type $($m.TimeCreated.ToString('yyyyMMdd'))"
        if ($parJour.Contains($cle)) { $parJour[$cle].Nombre++ } else { $parJour[$cle] = @{ Date = $m.TimeCreated; Code = ''; Nombre = 1; Type = $type } }
    }
    $arrets + @($parJour.Values) | Sort-Object { $_.Date } -Descending | Select-Object -First 200 | ForEach-Object { $_.Date = $_.Date.ToString('s'); $_ }
}

# $Precedente : le fichier de la dernière analyse, pour les rapports d'écran bleu lus ce jour-là avec une autorisation.
function Get-AnalyseEvenements([string]$Precedente) {
    $maintenant = [datetime]::Now
    $lus = @(Read-Journal @{ LogName = 'System', 'Application'; Level = 1, 2, 3; StartTime = $maintenant.AddDays(-30) } $MaximumLu)
    $groupes = [ordered]@{}
    foreach ($e in $lus) {   # du plus récent au plus ancien
        $connu = Find-Connu $e.ProviderName $e.Id
        $sujet = Get-SujetEvenement $e $connu
        $cle = if ($connu) { "$(@($connu.Source)[0]) $(@($connu.Id)[0]) $sujet".Trim() } else { "$($e.ProviderName) $($e.Id)" }
        $g = $groupes[$cle]
        if (-not $g) { $g = $groupes[$cle] = @{ Cle = $cle; Source = $e.ProviderName; Id = $e.Id; Niveau = $e.Level; Sujet = $sujet; Jour = 0; Semaine = 0; Mois = 0; Dates = @(); Message = Get-MessageEvenement $e } }
        $age = ($maintenant - $e.TimeCreated).TotalDays
        $g.Mois++
        if ($age -le 7) { $g.Semaine++ }
        if ($age -le 1) { $g.Jour++ }
        if ($g.Dates.Count -lt 12) { $g.Dates += $e.TimeCreated.ToString('s') }
    }
    $premier = Read-Journal @{ LogName = 'System' } 1 -Ancien
    $plantages = @(Get-Plantages)
    [ordered]@{
        Date      = $maintenant.ToString('s')
        Depuis    = $(if ($premier) { $premier.TimeCreated.ToString('s') })
        Total     = $lus.Count
        Complet   = $lus.Count -lt $MaximumLu
        Plantages = $plantages
        Bleus     = @(Get-EcransBleus $plantages $(if ($Precedente) { try { (Get-Content -LiteralPath $Precedente -Raw -Encoding UTF8 -ErrorAction Stop | ConvertFrom-Json).Bleus } catch { } }))
        Changements = @(Get-NouveauxPilotes)
        Groupes   = @($groupes.Values)
    }
}

if ($MyInvocation.InvocationName -ne '.') {   # lancé à part
    $ErrorActionPreference = 'Stop'
    if ($Analyser -and $Vers) {
        ConvertTo-Json -InputObject (Get-AnalyseEvenements $Vers) -Depth 5 | Set-Content -LiteralPath "$Vers.tmp" -Encoding UTF8
        Move-Item -LiteralPath "$Vers.tmp" -Destination $Vers -Force
    }
    return
}

# ------------------------------------------------------------- Expliquer ------

$FichierEvenements = Join-Path $Donnees 'evenements.json'
$script:Evenements = $null       # dernière analyse
$script:Analyse = $null          # analyse en cours
$script:AnalyseRatee = $false
$script:Periode = 'Semaine'
$script:MontrerNormaux = $false
$LignesEvenements = @{ Grave = [ordered]@{}; Surveiller = [ordered]@{}; Normal = [ordered]@{} }
$NomsPeriodes = @{ Jour = 'ces dernières 24 heures'; Semaine = 'ces 7 derniers jours'; Mois = 'ces 30 derniers jours' }
$NomsPlantages = @{
    EcranBleu = 'écran bleu'
    Bouton    = 'PC éteint en maintenant le bouton'
    Arret     = 'arrêt brutal'
    Materiel  = 'erreur du processeur ou de la mémoire'
    Pilote    = 'pilote graphique relancé'
}

function ConvertTo-Moment([string]$Texte) { [datetime]::Parse($Texte, [Globalization.CultureInfo]::InvariantCulture) }
function Format-Moment([datetime]$Date) {
    $jours = ([datetime]::Today - $Date.Date).Days
    $(if ($jours -eq 0) { "aujourd'hui" } elseif ($jours -eq 1) { 'hier' } else { 'le {0}' -f $Date.ToString($(if ($Date.Year -eq [datetime]::Today.Year) { 'dd/MM' } else { 'dd/MM/yyyy' })) }) + $Date.ToString(' à HH:mm')
}
function Format-Fois([int]$Nombre) { if ($Nombre -gt 1) { "$Nombre fois" } else { 'Une fois' } }

function Get-TexteCode([string]$Code) {
    $c = (Get-Connus).Codes[$Code]
    if ($c) { "Code $Code ($($c.Nom)). Piste : $($c.Texte)." } elseif ($Code) { "Code $Code." }
}

# Ce que veut dire un groupe de messages, et s'il faut s'en occuper.
function Get-Explication($Groupe) {
    $nombre = $Groupe.($script:Periode)
    $c = Find-Connu $Groupe.Source $Groupe.Id
    if (-not $c) {
        # Inconnu : le message de Windows sert d'explication.
        $phrase = ($Groupe.Message -split '\r?\n' | Where-Object { $_.Trim() } | Select-Object -First 1)
        if ("$phrase".Length -gt 170) { $phrase = $phrase.Substring(0, 170).TrimEnd() + '...' }
        $gravite = if ($Groupe.Niveau -eq 1) { 'Grave' } elseif ($Groupe.Niveau -eq 2 -and $nombre -ge 3) { 'Surveiller' } else { 'Normal' }
        return @{ Gravite = $gravite; Nom = "$($Groupe.Source)"; Texte = "$phrase"; Faire = ''; Recherche = "$($Groupe.Source) event id $($Groupe.Id)" }
    }
    $recherche = "$($Groupe.Source) event id $($Groupe.Id)"
    $texte = $c.Texte
    if ($c.Nom -eq 'Écran bleu') {
        $code = ConvertTo-CodeErreur ([regex]::Match($Groupe.Message, '0x[0-9a-fA-F]{8,}').Value)
        if ($code) { $texte = "$texte $(Get-TexteCode $code)"; $recherche = "$code $((Get-Connus).Codes[$code].Nom) Windows 11".Replace('  ', ' ') }
    }
    elseif ($Groupe.Source -eq 'Application Error') {
        # Le nom du programme et le code de l'erreur suffisent, sans le chemin des fichiers.
        $code = [regex]::Match($Groupe.Message, '0x[cC][0-9a-fA-F]{7}').Value
        $recherche = "$($Groupe.Sujet) crash $code".Trim()
    }
    elseif ($Groupe.Sujet) { $recherche = "$($Groupe.Sujet) event id $($Groupe.Id)" }
    @{
        Gravite   = $(if ($c.Souvent -and $nombre -lt $c.Souvent) { 'Normal' } else { $c.Gravite })
        Nom       = ($c.Nom -f $(if ($Groupe.Sujet) { $Groupe.Sujet } else { 'inconnu' }))
        Texte     = $texte
        Faire     = "$($c.Faire)"
        Recherche = $recherche
        AvecArret = $c.AvecArret
    }
}

# Les plantages comptés sur tout le journal. Stable : aucun depuis deux semaines. Instable : le dernier est plus récent.
# Ni l'un ni l'autre : aucun plantage, mais le journal est trop court pour le dire. Sert aussi à l'onglet Conseils.
function Get-Stabilite {
    if (-not $script:Evenements) { return }
    $liste = @($script:Evenements.Plantages | Where-Object { $_ })
    $depuis = if ($script:Evenements.Depuis) { ConvertTo-Moment $script:Evenements.Depuis } else { [datetime]::Now }
    $dernier = if ($liste) { ConvertTo-Moment $liste[0].Date }
    $jours = [int][math]::Floor(([datetime]::Now - $(if ($dernier) { $dernier } else { $depuis })).TotalDays)
    $somme = { param($type) [int]($liste | ForEach-Object { if ($_.Type -eq $type) { $_.Nombre } else { [int]$_.$type } } | Measure-Object -Sum).Sum }
    @{
        Dernier   = $dernier
        Depuis    = $depuis
        Jours     = $jours
        Stable    = $jours -ge 14
        Instable  = $dernier -and $jours -lt 14
        Bleus     = @($liste | Where-Object { $_.Type -eq 'EcranBleu' }).Count
        Arrets    = @($liste | Where-Object { $_.Type -in 'Arret', 'Bouton' }).Count
        Materiels = & $somme Materiel
        Pilotes   = & $somme Pilote
    }
}

# --------------------------------------------------------------- Analyser ------

function Read-Evenements {
    $script:Evenements = $null
    if (Test-Path -LiteralPath $FichierEvenements) { try { $script:Evenements = Read-Traduit (Get-Content -LiteralPath $FichierEvenements -Raw -Encoding UTF8 | ConvertFrom-Json) } catch { } }
}

function Start-Analyse {
    if ($script:Analyse) { return }
    $script:AnalyseRatee = $false
    try { $script:Analyse = Start-Fond 'Evenements.ps1' "-Analyser -Vers `"$FichierEvenements`"" { param($ok) Complete-Analyse $ok } 90 }
    catch { $script:AnalyseRatee = $true; return Set-Texte $UI.TexteEvenements "Lecture impossible : $($_.Exception.Message)" }
    Update-Evenements
}

function Complete-Analyse([bool]$Reussie) {
    $script:Analyse = $null
    $script:AnalyseRatee = -not $Reussie
    if ($Reussie) { Read-Evenements }
    Update-Evenements
    if (-not $Reussie) { Set-Texte $UI.TexteEvenements 'Le journal de Windows n''a pas répondu. Réessaie avec « Relancer l''analyse ».' }
    if ($UI.OngletConseils.IsChecked) { Update-Conseils }
}

# --------------------------------------------------------------- Afficher ------

function Test-AnalyseAncienne { -not $script:Evenements -or ([datetime]::Now - (ConvertTo-Moment $script:Evenements.Date)).TotalMinutes -gt 10 }
function Show-Evenements {
    if (-not $script:Evenements) { Read-Evenements }
    Update-Evenements
    if (Test-AnalyseAncienne) { Start-Analyse }
}

function Update-Evenements {
    $a = $script:Evenements
    $UI.BoutonAnalyser.IsEnabled = -not $script:Analyse
    $UI.BoutonAnalyser.Content = if ($script:Analyse) { 'Lecture en cours...' } else { 'Relancer l''analyse' }
    $UI.ResultatEvenements.Visibility = if ($a) { 'Visible' } else { 'Collapsed' }
    if (-not $a) { return Set-Texte $UI.TexteEvenements $(if ($script:Analyse) { 'Lecture du journal de Windows...' }) }
    Set-Texte $UI.TexteEvenements "Analyse faite $(Format-Moment (ConvertTo-Moment $a.Date)).$(if (-not $a.Complet) { ' Le journal est très rempli : seuls les messages les plus récents ont été lus.' })"

    $s = Get-Stabilite
    $debut = 'depuis le {0:dd/MM/yyyy}' -f $s.Depuis
    $UI.ValeurStable.Text = if ($s.Jours -gt 1) { "$($s.Jours) jours" } elseif ($s.Jours) { '1 jour' } else { 'Aujourd''hui' }
    $UI.DetailStable.Text = if (-not $s.Dernier) { "Aucun plantage $debut" } elseif ($s.Jours) { "sans plantage. Le dernier : $(Format-Moment $s.Dernier)" } else { "Dernier plantage $(Format-Moment $s.Dernier)" }
    foreach ($t in @{ Nom = 'Bleus'; Vide = 'Aucun' }, @{ Nom = 'Arrets'; Vide = 'Aucun' }, @{ Nom = 'Materiels'; Vide = 'Aucune' }) {
        $UI["Valeur$($t.Nom)"].Text = if ($s.($t.Nom)) { "$($s.($t.Nom))" } else { $t.Vide }
        $UI["Detail$($t.Nom)"].Text = $debut
    }
    if ($s.Pilotes) { $UI.DetailMateriels.Text = "$debut. Pilote graphique relancé : $($s.Pilotes) fois" }
    Update-EcransBleus

    $groupes = @($a.Groupes | Where-Object { $_.($script:Periode) } | ForEach-Object { @{ Cle = $_.Cle; Groupe = $_; Dit = Get-Explication $_ } })
    # Notés deux fois par Windows : un arrêt brutal, et le plantage d'un programme .NET.
    $arret = @($groupes | Where-Object { $_.Groupe.Source -eq 'Microsoft-Windows-Kernel-Power' -and $_.Groupe.Id -eq 41 }).Count
    $plantes = @($groupes | Where-Object { $_.Groupe.Source -eq 'Application Error' } | ForEach-Object { $_.Groupe.Sujet })
    $groupes = @($groupes | Where-Object { -not ($arret -and $_.Dit.AvecArret) -and -not ($_.Groupe.Source -eq '.NET Runtime' -and $_.Groupe.Sujet -in $plantes) })
    foreach ($gravite in 'Grave', 'Surveiller', 'Normal') {
        $liste = @($groupes | Where-Object { $_.Dit.Gravite -eq $gravite } | Sort-Object { $_.Groupe.($script:Periode) }, { "$($_.Groupe.Dates[0])" } -Descending)   # les plus fréquents, puis les plus récents
        Sync-Lignes $UI["Liste$gravite"] $LignesEvenements[$gravite] $liste ${function:New-LigneEvenement} ${function:Update-LigneEvenement}
        if ($gravite -ne 'Normal') { $UI["Titre$gravite"].Visibility = if ($liste) { 'Visible' } else { 'Collapsed' } }
    }
    $normaux = $LignesEvenements.Normal.Count
    Set-Texte $UI.BilanEvenements $(
        if ($LignesEvenements.Grave.Count) { '' }
        elseif ($LignesEvenements.Surveiller.Count) { "Rien de grave $($NomsPeriodes[$script:Periode])." }
        else { "Rien d'anormal $($NomsPeriodes[$script:Periode])." })
    $UI.LienNormaux.Visibility = if ($normaux) { 'Visible' } else { 'Collapsed' }
    $UI.LienNormaux.Content = "$(if ($script:MontrerNormaux) { 'Cacher' } else { 'Afficher' }) $(if ($normaux -gt 1) { "les $normaux messages" } else { 'le message' }) sans gravité"
    $UI.BlocNormaux.Visibility = if ($normaux -and $script:MontrerNormaux) { 'Visible' } else { 'Collapsed' }
}

function New-LigneEvenement($Element) {
    $ligne = New-Ligne '' '' @(
        New-Bouton 'Détails' $Element.Cle { param($cle) Show-DetailEvenement $cle }
        New-Bouton 'Chercher' $Element.Cle { param($cle) Search-Evenement $cle }
    ) -Horizontal
    foreach ($b in $ligne.Droite.Children) { $b.ToolTip = if ($b.Content -eq 'Chercher') { 'Chercher ce message sur Internet' } else { 'Que faire, les dates et le message complet' } }
    $ligne
}
function Update-LigneEvenement($Ligne, $Element) {
    $dit = $Element.Dit
    $Ligne.Titre.Text = $dit.Nom
    Set-Detail $Ligne "$(Format-Fois $Element.Groupe.($script:Periode)), $(Format-Moment (ConvertTo-Moment $Element.Groupe.Dates[0])). $($dit.Texte)"
    if ($dit.Gravite -eq 'Grave') { Set-Icone $Ligne ([string][char]0xE7BA) 'Critique' } elseif ($dit.Gravite -eq 'Surveiller') { Set-Icone $Ligne ([string][char]0xE7BA) 'Alerte' } else { Set-Icone $Ligne ([string][char]0xE946) 'Discret' }
}

function Get-GroupeEvenement([string]$Cle) { $script:Evenements.Groupes | Where-Object { $_.Cle -eq $Cle } | Select-Object -First 1 }

function Search-Evenement([string]$Cle) {
    $dit = Get-Explication (Get-GroupeEvenement $Cle)
    Open-Page "https://www.google.com/search?q=$([uri]::EscapeDataString($dit.Recherche))"
}

function Show-DetailEvenement([string]$Cle) {
    $g = Get-GroupeEvenement $Cle
    $dit = Get-Explication $g
    $script:EvenementOuvert = $Cle
    $dates = @($g.Dates | ForEach-Object { Format-Moment (ConvertTo-Moment $_) })
    Show-Fiche @{
        Titre = $dit.Nom; Texte = $dit.Texte
        Lignes = @(
            if ($dit.Faire) { @{ Nom = 'Quoi essayer'; Detail = $dit.Faire } }
            @{ Nom = "$(Format-Fois $g.Mois) en 30 jours"; Detail = "$($dates -join ', ')$(if ($g.Mois -gt $dates.Count) { '...' })." }
            @{ Nom = "Message de Windows ($($g.Source), numéro $($g.Id))"; Detail = $g.Message }
        )
        Valider = 'Chercher sur Internet'; Action = { Search-Evenement $script:EvenementOuvert }
    }
}

function Show-Plantages {
    $s = Get-Stabilite
    $liste = @($script:Evenements.Plantages | Where-Object { $_ })
    Show-Fiche @{
        Titre = 'Plantages du PC'
        Texte = "Tout ce que Windows a gardé depuis le $('{0:dd/MM/yyyy}' -f $s.Depuis). L'heure est celle du redémarrage."
        Vide = 'Aucun plantage : tout va bien.'
        Lignes = @(foreach ($p in $liste) {
                $date = ConvertTo-Moment $p.Date; $moment = Format-Moment $date
                $bleu = if ($p.Type -eq 'EcranBleu') { Get-BleuDe $p.Date }
                $detail = switch ($p.Type) {
                    'EcranBleu' { "$(Get-TexteCode $p.Code)$(if ($bleu.Pilote) { " $(Get-PisteBleu $bleu)" })" }
                    'Bouton' { 'Quelqu''un a gardé le bouton appuyé, sans doute parce que le PC ne répondait plus.' }
                    'Arret' { 'Windows n''a noté aucune cause : coupure de courant, bouton de l''alimentation ou blocage complet.' }
                    'Materiel' { "$(Format-Fois $p.Nombre) ce jour-là. Signe classique d'un undervolt, d'un overclocking ou d'un EXPO trop poussé." }
                    'Pilote' { "$(Format-Fois $p.Nombre) ce jour-là. La carte graphique n'a pas répondu à temps." }
                }
                if ($p.Type -notin 'Materiel', 'Pilote') {
                    if ($p.Materiel) { $detail += ' Au même moment, Windows a noté une erreur du processeur ou de la mémoire.' }
                    if ($p.Pilote) { $detail += ' Au même moment, la carte graphique n''a pas répondu à temps.' }
                    $detail += Get-TexteAvant $date 3
                }
                @{ Nom = "$($moment.Substring(0, 1).ToUpper())$($moment.Substring(1)) : $($NomsPlantages[$p.Type])"; Detail = $detail; Controle = $(if ($bleu) { New-Bouton 'Rapport' $bleu.Date { param($d) Show-RapportBleu $d } }) }
            })
    }
}

function Connect-Evenements {
    foreach ($p in 'Jour', 'Semaine', 'Mois') { $UI["Periode$p"].Tag = $p; $UI["Periode$p"].Add_Checked({ param($source) $script:Periode = $source.Tag; Update-Evenements }) }
    $UI.BoutonAnalyser.Add_Click({ Start-Analyse })
    $UI.LienNormaux.Add_Click({ $script:MontrerNormaux = -not $script:MontrerNormaux; Update-Evenements })
    foreach ($nom in 'TuileStable', 'TuileBleus', 'TuileArrets', 'TuileMateriels') { $UI[$nom].Add_Click({ Show-Plantages }) }
    $UI.BoutonObservateur.Add_Click({ try { Start-Process eventvwr.exe } catch { Set-Statut 'L''Observateur d''événements n''a pas été ouvert.' } })
    $UI.BoutonFiabilite.Add_Click({ try { Start-Process perfmon.exe -ArgumentList '/rel' } catch { Set-Statut 'L''historique de fiabilité n''a pas été ouvert.' } })
}
