@{
    # ============================================================================
    #  TEXTES DE L'ONGLET CONSEILS
    #  L'application ne touche jamais au BIOS : elle explique, puis surveille.
    #
    #  Bios    : le guide se passe dans le BIOS. Le texte sert à chercher le menu de la carte mère.
    #  Exemple : le guide a un suivi, et voici un exemple de ce qu'on peut y noter.
    #  Etapes  : Stable = $true : cochée par l'application après 2 semaines sans plantage.
    #  Souci   : comment revenir en arrière.
    #  Risques : montrés avant les étapes. Page : ce qu'ouvre le bouton principal. SansCases : des étapes à lire, pas à cocher.
    # ============================================================================

    Guides  = @{
        Memoire         = @{
            Nom    = 'Activer EXPO ou XMP'
            Intro  = 'Au départ, la mémoire tourne à une vitesse prudente. EXPO (AMD) ou XMP (Intel) la met à la vitesse écrite sur la boîte.'
            Bios   = 'activer EXPO XMP'
            Etapes = @(
                @{ Nom = 'Ouvre le BIOS'; Detail = 'Avec le bouton en bas, ou la touche Suppr ou F2 au démarrage.' }
                @{ Nom = 'Active EXPO ou XMP'; Detail = 'Souvent sur la première page. Sinon dans Overclocking, Tweaker ou Ai Tweaker.' }
                @{ Nom = 'Enregistre et redémarre (F10)'; Detail = 'Le premier démarrage peut durer plusieurs minutes avec un écran noir : c''est normal avec de la DDR5.' }
                @{ Nom = 'Reviens ici'; Detail = 'La ligne passe toute seule dans « Déjà fait ».' }
            )
            Souci  = 'Le PC ne démarre plus ? Attends 10 minutes, puis vide la mémoire du BIOS (« Clear CMOS » dans le manuel de la carte mère) : tout revient comme avant.'
        }
        Rebar           = @{
            Nom    = 'Activer Resizable BAR'
            Intro  = 'Le processeur voit alors toute la mémoire de la carte graphique d''un coup, au lieu de petits morceaux. Quelques FPS de plus dans beaucoup de jeux.'
            Bios   = 'Resizable BAR Above 4G Decoding'
            Etapes = @(
                @{ Nom = 'Ouvre le BIOS'; Detail = 'Avec le bouton en bas, ou la touche Suppr ou F2 au démarrage.' }
                @{ Nom = 'Active « Above 4G Decoding », puis « Re-Size BAR »'; Detail = 'Souvent en haut de la première page, ou dans Advanced, partie PCI. AMD l''appelle aussi Smart Access Memory.' }
                @{ Nom = 'Vérifie que « CSM » est désactivé'; Detail = 'Sinon Resizable BAR reste coupé.' }
                @{ Nom = 'Enregistre et redémarre (F10)'; Detail = 'De retour ici, la ligne passe toute seule dans « Déjà fait ».' }
            )
            Souci  = 'Pour revenir en arrière, remets les mêmes lignes comme avant.'
        }
        SecureBoot      = @{
            Nom    = 'Activer le démarrage sécurisé'
            Intro  = 'Le « Secure Boot » vérifie que rien de douteux ne démarre avant Windows. De plus en plus de jeux en ligne le demandent.'
            Bios   = 'activer Secure Boot'
            Etapes = @(
                @{ Nom = 'Ouvre le BIOS'; Detail = 'Avec le bouton en bas, ou la touche Suppr ou F2 au démarrage.' }
                @{ Nom = 'Désactive « CSM »'; Detail = 'Souvent dans la partie Boot.' }
                @{ Nom = 'Active « Secure Boot », en mode Standard'; Detail = 'Dans Security ou Boot. Si le BIOS le propose, installe les clés d''usine (« Install default keys »).' }
                @{ Nom = 'Enregistre et redémarre (F10)'; Detail = 'De retour ici, la ligne passe toute seule dans « Déjà fait ».' }
            )
            Souci  = 'Windows ne démarre plus ? Retourne dans le BIOS et désactive « Secure Boot » : tout revient comme avant.'
        }
        Stabilite       = @{
            Nom     = 'Trouver ce qui fait planter le PC'
            Intro   = 'On teste une pièce à la fois. À refaire après chaque réglage du BIOS ou de la carte graphique.'
            Exemple = 'BIOS d''origine, EXPO coupé'
            Etapes  = @(
                @{ Nom = 'Regarde l''onglet Événements'; Detail = 'Il dit si c''est un écran bleu, un arrêt brutal ou un pilote. Un PC éteint au bouton ou à la multiprise compte aussi comme un arrêt.' }
                @{ Nom = 'Mets à jour le BIOS et le pilote graphique'; Detail = 'Dans l''onglet Mises à jour. C''est gratuit et ça règle beaucoup de plantages.' }
                @{ Nom = 'Remets les réglages d''origine'; Detail = 'Dans le BIOS, garde seulement EXPO ou XMP. Remets aussi la carte graphique par défaut dans son logiciel.' }
                @{ Nom = 'Mémoire : 1 heure'; Detail = 'OCCT (Memory) ou MemTest86. À la moindre erreur, coupe EXPO ou XMP et recommence.' }
                @{ Nom = 'Processeur : 30 minutes'; Detail = 'OCCT (CPU). Surveille la température avec HWiNFO.' }
                @{ Nom = 'Carte graphique : 30 minutes'; Detail = 'OCCT (3D Adaptive, puis VRAM) ou un jeu exigeant.' }
                @{ Nom = 'Tout en même temps : 15 minutes'; Detail = 'OCCT (Power). Si le PC s''éteint d''un coup, l''alimentation ou la prise est suspecte.' }
                @{ Nom = 'Démarre le suivi'; Detail = 'L''application compte les plantages à partir de ce moment.' }
            )
        }
        Integree        = @{
            Nom     = 'Désactiver la puce graphique intégrée'
            Intro   = 'La puce graphique du processeur ne sert à rien quand il y a une vraie carte. La couper enlève un pilote et libère un peu de mémoire. À essayer surtout si le PC plante.'
            Bios    = 'désactiver Integrated Graphics iGPU'
            Exemple = 'puce intégrée désactivée'
            Etapes  = @(
                @{ Nom = 'Regarde où sont branchés tes écrans'; Detail = 'Tous les câbles doivent être sur la carte graphique, pas sur la carte mère. Sinon l''écran reste noir.' }
                @{ Nom = 'Ouvre le BIOS'; Detail = 'Avec le bouton en bas, ou la touche Suppr ou F2 au démarrage.' }
                @{ Nom = 'Mets « Integrated Graphics » (ou « iGPU ») sur Disabled'; Detail = 'Souvent dans Advanced, puis Onboard Devices, NB Configuration ou AMD CBS.' }
                @{ Nom = 'Enregistre et redémarre (F10)' }
                @{ Nom = 'Démarre le suivi'; Detail = 'L''application compte les plantages à partir de ce moment.' }
            )
            Souci   = 'Pour revenir en arrière, remets « Auto » au même endroit.'
        }
        UndervoltCpu    = @{
            Nom     = 'Undervolt du processeur (Curve Optimizer)'
            Intro   = 'Un peu moins de tension : le processeur chauffe moins et garde mieux ses fréquences. Chaque puce est différente, alors on avance par petits pas.'
            Bios    = 'Curve Optimizer'
            Exemple = '-10 sur tous les cœurs'
            Etapes  = @(
                @{ Nom = '2 semaines sans plantage'; Detail = 'Sinon, impossible de savoir si un plantage vient de ce réglage.'; Stable = $true }
                @{ Nom = 'BIOS à jour'; Detail = 'Une mise à jour efface ce réglage : autant la faire avant.' }
                @{ Nom = 'Dans le BIOS, ouvre « Precision Boost Overdrive » puis « Curve Optimizer »'; Detail = 'Souvent dans Overclocking, ou dans Advanced > AMD Overclocking.' }
                @{ Nom = 'Choisis All Cores, Negative, 10'; Detail = 'Laisse tout le reste sur Auto : ni Boost, ni Scalar.' }
                @{ Nom = 'Enregistre (F10), puis démarre le suivi ici' }
                @{ Nom = 'Teste cœur par cœur'; Detail = 'Avec CoreCycler, une nuit si possible. Un test sur tous les cœurs à la fois ne suffit pas.' }
                @{ Nom = 'Utilise le PC normalement pendant 2 semaines'; Detail = 'Un réglage trop fort plante surtout au repos ou sur des tâches légères.' }
                @{ Nom = 'Stable ? Essaie 15, puis 20'; Detail = 'Au premier plantage, reviens 5 en arrière.' }
            )
            Souci   = 'Pour revenir en arrière, remets « Precision Boost Overdrive » sur Auto. AMD considère ce menu comme de l''overclocking, que sa garantie ne couvre pas.'
        }
        UndervoltAmd    = @{
            Nom     = 'Undervolt de la carte graphique'
            Intro   = 'La carte chauffe moins, fait moins de bruit et garde des fréquences plus hautes. Tout se passe dans AMD Software, sans toucher au BIOS.'
            Exemple = '1100 mV, mémoire d''origine'
            Etapes  = @(
                @{ Nom = '2 semaines sans plantage'; Detail = 'Sinon, impossible de savoir si un plantage vient de ce réglage.'; Stable = $true }
                @{ Nom = 'Ouvre AMD Software, onglet Performances'; Detail = 'Dans la partie réglage de la carte, choisis le mode manuel (« Personnalisé »).' }
                @{ Nom = 'Baisse la tension maximale de 25 mV'; Detail = 'Ne recopie pas la valeur de quelqu''un d''autre : deux cartes identiques ne tiennent pas la même.' }
                @{ Nom = 'Joue 30 minutes, puis recommence'; Detail = 'Baisse de 25 mV à chaque fois. Un plantage ou un « délai du pilote dépassé » : remonte de 25 mV.' }
                @{ Nom = 'Démarre le suivi ici' }
                @{ Nom = 'Seulement après : la mémoire'; Detail = 'D''abord « Fast Timing » (timing rapide), puis 100 MHz de plus au maximum. Si les FPS baissent, reviens en arrière.' }
            )
            Souci   = 'Pour revenir en arrière : « Par défaut » au même endroit. AMD Software le fait aussi tout seul après un plantage du pilote.'
        }
        UndervoltNvidia = @{
            Nom     = 'Undervolt de la carte graphique'
            Intro   = 'La carte chauffe moins, fait moins de bruit et garde des fréquences plus stables. Tout se passe dans MSI Afterburner, sans toucher au BIOS.'
            Exemple = '2700 MHz à 950 mV'
            Etapes  = @(
                @{ Nom = '2 semaines sans plantage'; Detail = 'Sinon, impossible de savoir si un plantage vient de ce réglage.'; Stable = $true }
                @{ Nom = 'Note la fréquence de ta carte en jeu'; Detail = 'MSI Afterburner l''affiche. C''est elle qu''on veut garder, avec moins de tension.' }
                @{ Nom = 'Ouvre la courbe : Ctrl + F dans Afterburner'; Detail = 'Chaque point est une fréquence pour une tension.' }
                @{ Nom = 'Monte un point plus à gauche à cette fréquence'; Detail = 'Commence environ 50 mV sous la tension actuelle, puis clique sur Appliquer. La courbe doit être plate à droite de ce point.' }
                @{ Nom = 'Joue 30 minutes, puis recommence un peu plus à gauche'; Detail = 'Un plantage ou un écran noir bref : reviens au point d''avant.' }
                @{ Nom = 'Enregistre le profil, puis démarre le suivi ici' }
            )
            Souci   = 'Pour revenir en arrière : le bouton « Reset » d''Afterburner.'
        }
        Defender        = @{
            Nom       = 'Couper Microsoft Defender'
            Intro     = 'Le plus simple : l''interrupteur « Antivirus Microsoft Defender » dans l''onglet Réglages. Windows ne le laisse couper que si la « protection contre les falsifications » est coupée ; sinon, les boutons ci-dessous ouvrent la bonne page, et c''est toi qui appuies.'
            Page      = @{ Texte = 'Ouvrir Sécurité Windows'; Adresse = 'windowsdefender://threatsettings' }
            SansCases = $true
            Risques   = @(
                @{ Nom = 'Plus rien n''analyse ce que tu télécharges'; Detail = 'Un mod, un crack ou un faux installateur piégé peut voler tes comptes et tes mots de passe en quelques secondes.' }
                @{ Nom = 'Le gain est faible'; Detail = 'Des chargements parfois un peu plus courts. Les FPS, eux, ne changent presque pas.' }
            )
            Etapes    = @(
                @{ Nom = 'Mieux : mets seulement ton dossier de jeux à part'; Detail = 'Defender ne ralentit plus tes jeux et protège tout le reste. « Ajouter une exclusion », puis « Dossier ».'; Bouton = @{ Texte = 'Exclusions'; Adresse = 'windowsdefender://exclusions' } }
                @{ Nom = 'Sinon, coupe « Protection en temps réel »'; Detail = 'Le premier interrupteur de la page.' }
                @{ Nom = 'Rallume-la après ta partie'; Detail = 'Windows le fait aussi tout seul au bout d''un moment.' }
            )
        }
        Iommu           = @{
            Nom     = 'Désactiver l''IOMMU'
            Intro   = 'L''IOMMU empêche un appareil branché de lire toute la mémoire du PC. On lit parfois que le couper réduit la latence : en jeu, le gain est nul ou trop petit pour se voir.'
            Bios    = 'IOMMU VT-d disable'
            Risques = @(
                @{ Nom = 'VALORANT peut refuser de se lancer'; Detail = 'Son anti-triche exige l''IOMMU sur certains PC. Le message est « VAN: RESTRICTION ».'; Bouton = @{ Texte = 'Voir chez Riot'; Adresse = 'https://support.riotgames.com/en-us/riot/support-tools/enabling-iommu' } }
                @{ Nom = 'Une protection en moins'; Detail = 'Un appareil piégé, branché en Thunderbolt, en USB4 ou dans le PC, peut lire ce qu''il y a en mémoire. L''isolation du noyau devient aussi moins solide.' }
            )
            Etapes  = @(
                @{ Nom = 'Ouvre le BIOS'; Detail = 'Avec le bouton en bas, ou la touche Suppr ou F2 au démarrage.' }
                @{ Nom = 'Cherche « IOMMU » et mets-le sur Disabled'; Detail = 'AMD : souvent dans Advanced > AMD CBS > NBIO Common Options. Intel : il s''appelle « VT-d ».' }
                @{ Nom = 'Enregistre et redémarre (F10)'; Detail = 'De retour ici, l''onglet Réglages affiche « Désactivé » sur la ligne IOMMU.' }
            )
            Souci   = 'Remets « Auto » ou « Enabled » au même endroit. Si un jeu refuse de se lancer, commence par là.'
        }
        Boost           = @{
            Nom     = 'Boost +200 MHz du processeur'
            Intro   = 'Le processeur a le droit de monter 200 MHz plus haut, quand il n''est ni trop chaud ni trop chargé. Quelques % au mieux, et rien du tout sur un Ryzen 5000 ou 7000 X3D, bridé d''usine.'
            Bios    = 'Precision Boost Overdrive Max CPU Boost Clock Override'
            Exemple = '+200 MHz, Scalar sur Auto'
            Risques = @(
                @{ Nom = 'Des plantages'; Detail = 'Surtout au repos ou sur des tâches légères, parfois après plusieurs jours.' }
                @{ Nom = 'Plus de chaleur et d''usure'; Detail = 'La puce reste plus longtemps à sa tension maximale. « Scalar x10 » la garde encore plus longtemps : laisse-le sur Auto.' }
                @{ Nom = 'La garantie'; Detail = 'AMD considère ce menu comme de l''overclocking, que sa garantie ne couvre pas.' }
            )
            Etapes  = @(
                @{ Nom = '2 semaines sans plantage'; Detail = 'Sinon, impossible de savoir si un plantage vient de ce réglage.'; Stable = $true }
                @{ Nom = 'Dans le BIOS, ouvre « Precision Boost Overdrive »'; Detail = 'Souvent dans Overclocking, ou dans Advanced > AMD Overclocking. Choisis « Advanced ».' }
                @{ Nom = 'Mets « Max CPU Boost Clock Override » sur +200'; Detail = 'Laisse tout le reste sur Auto, « Scalar » compris.' }
                @{ Nom = 'Enregistre (F10), puis démarre le suivi ici' }
                @{ Nom = 'Vérifie que ça sert à quelque chose'; Detail = 'Regarde la fréquence avec HWiNFO pendant un jeu. Si elle ne monte pas plus haut qu''avant, remets 0.' }
            )
            Souci   = 'Remets « Precision Boost Overdrive » sur Auto.'
        }
        TimingsRam      = @{
            Nom     = 'Timings de la mémoire'
            Intro   = 'Le réglage le plus long et le plus risqué, pour un petit gain. À garder pour la fin, si tu aimes bricoler.'
            Bios    = 'DRAM timings'
            Exemple = 'tRFC 500, tREFI 50000'
            Etapes  = @(
                @{ Nom = '2 semaines sans plantage'; Detail = 'Sinon, impossible de savoir si un plantage vient de ce réglage.'; Stable = $true }
                @{ Nom = 'Apprends à vider la mémoire du BIOS'; Detail = '« Clear CMOS » dans le manuel de la carte mère. Un mauvais timing peut empêcher le PC de démarrer.' }
                @{ Nom = 'Repère le fabricant des puces'; Detail = 'Avec HWiNFO, partie Memory. Les bonnes valeurs ne sont pas les mêmes pour Hynix, Samsung ou Micron.' }
                @{ Nom = 'Change une seule valeur à la fois' }
                @{ Nom = 'Teste 1 heure à chaque fois'; Detail = 'OCCT (Memory) ou MemTest86. Une seule erreur, c''est déjà trop : tes fichiers peuvent s''abîmer.' }
                @{ Nom = 'Démarre le suivi ici' }
            )
            Souci   = 'Pour revenir en arrière, recharge simplement EXPO ou XMP.'
        }
    }

    # Toujours affichés, avec la raison. Guide : comment le faire quand même. Reglage : l'interrupteur, dans l'onglet Réglages. X3D : seulement pour ces processeurs. Ryzen : seulement à partir des Ryzen 5000.
    Eviter  = @(
        @{ Id = 'BoostX3D'; Guide = 'Boost'; X3D = $true; Nom = 'Boost +200 MHz et Scalar x10'; Texte = 'Ton processeur est bridé d''usine à une fréquence maximale : tu n''y gagnes rien, à part de la chaleur et de l''usure. L''undervolt apporte plus.' }
        @{ Id = 'Boost'; Guide = 'Boost'; Ryzen = $true; Nom = 'Boost +200 MHz et Scalar x10'; Texte = 'Quelques % au mieux, contre plus de chaleur et une tension maximale tenue plus longtemps. L''undervolt apporte plus.' }
        @{ Id = 'Iommu'; Guide = 'Iommu'; Nom = 'Désactiver l''IOMMU'; Texte = 'Aucun gain visible en jeu, et VALORANT peut refuser de se lancer.' }
        @{ Id = 'Securite'; Reglage = 'SmartScreen'; Nom = 'Couper Defender, SmartScreen ou l''UAC'; Texte = 'Pas de FPS en plus, et plus rien ne t''arrête si un fichier téléchargé est piégé. Les interrupteurs sont dans l''onglet Réglages, avec le risque de chacun.' }
    )
}
