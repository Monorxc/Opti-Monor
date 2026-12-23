# Écrans bleus : les pilotes qu'on y retrouve souvent, et quoi essayer. Lu par EcransBleus.ps1.
#   Pilotes : Motif = début du nom du fichier, le premier qui correspond gagne. Genre : quoi essayer.
#             Windows : livré par Microsoft, cité seulement si aucun autre ne l'est. Sans Genre : trop général pour accuser quoi que ce soit.
#   Genres  : ce qu'il faut essayer, dans l'ordre : @{ Nom; Detail; Bouton + Onglet ou Programme }
@{
    Pilotes = @(
        @{ Motif = 'ntoskrnl|ntkrnl|hal\.|win32k|fltmgr|wdf01000|watchdog|ci\.dll|cng|clipsp|tm\.sys|pshed|kdcom|kd\.dll|mcupdate|intelppm|amdppm|processr|pcw|msrpc|ksecdd|werkernel|wdfldr|verifier'; Nom = 'Noyau de Windows'; Windows = $true }

        @{ Motif = 'nvlddmkm'; Nom = 'Pilote graphique NVIDIA'; Genre = 'Graphique' }
        @{ Motif = 'amdkmd|atikm|amdwddm'; Nom = 'Pilote graphique AMD'; Genre = 'Graphique' }
        @{ Motif = 'igdkmd|igfx'; Nom = 'Pilote graphique Intel'; Genre = 'Graphique' }
        @{ Motif = 'dxgkrnl|dxgmms|cdd\.|basicdisplay|basicrender|monitor\.'; Nom = 'Affichage de Windows'; Genre = 'Graphique'; Windows = $true }

        @{ Motif = 'nvhda|nvvad|atihd|amdsafd|amdacp'; Nom = 'Son de la carte graphique'; Genre = 'Audio' }
        @{ Motif = 'rtkvhd|rtkhd|rtaiodat|rtdusbad'; Nom = 'Son Realtek'; Genre = 'Audio' }
        @{ Motif = 'nahimic|a-volute'; Nom = 'Nahimic (effets sonores)'; Genre = 'Audio' }
        @{ Motif = 'vbaudio|voicemeeter|vmdrv|sonar|ssdevfactory'; Nom = 'Carte son virtuelle'; Genre = 'Audio' }
        @{ Motif = 'hdaudbus|hdaudio|portcls|ks\.|ksthunk|usbaudio|drmk'; Nom = 'Son de Windows'; Genre = 'Audio'; Windows = $true }

        @{ Motif = 'netwtw|netwbw|netw'; Nom = 'Wi-Fi Intel'; Genre = 'Reseau' }
        @{ Motif = 'rtwlan|rtl8'; Nom = 'Wi-Fi Realtek'; Genre = 'Reseau' }
        @{ Motif = 'rt640|rt68|rtcx|rtux|rtu5|rt25'; Nom = 'Réseau Realtek'; Genre = 'Reseau' }
        @{ Motif = 'e1[a-z]\d|e2f|igc|ixgb|iqvw'; Nom = 'Réseau Intel'; Genre = 'Reseau' }
        @{ Motif = 'mtkw|mt79|mt76'; Nom = 'Wi-Fi MediaTek'; Genre = 'Reseau' }
        @{ Motif = 'bcmw|bcmp|b57|killer|e2x|kfeco|aqnic|qca|athw'; Nom = 'Carte réseau'; Genre = 'Reseau' }
        @{ Motif = 'wintun|wireguard|tap0|tapnord|nordlwf|ndivert|windivert|ovpn|tapexpress|pango'; Nom = 'VPN'; Genre = 'Vpn' }
        @{ Motif = 'ndis|tcpip|netio|afd\.|nwifi|vwifi|wfplwfs|netbt|http\.'; Nom = 'Réseau de Windows'; Genre = 'Reseau'; Windows = $true }

        @{ Motif = 'ibtusb|qcbt|rtkbt|btfilter|mtkbt'; Nom = 'Bluetooth'; Genre = 'Bluetooth' }
        @{ Motif = 'bth|microsoft\.bluetooth'; Nom = 'Bluetooth de Windows'; Genre = 'Bluetooth'; Windows = $true }

        @{ Motif = 'logi_|lgbus|lgvir|lgjoy|lghub'; Nom = 'Logitech G HUB'; Genre = 'Peripherique' }
        @{ Motif = 'rzudd|rzdev|rzcommon|rzpnk|rz\w+\.sys'; Nom = 'Razer Synapse'; Genre = 'Peripherique' }
        @{ Motif = 'corsair'; Nom = 'Corsair iCUE'; Genre = 'Peripherique' }
        @{ Motif = 'vigembus|hidhide|scpvbus|vjoy|nssvpd'; Nom = 'Manette virtuelle (DSX, DS4Windows...)'; Genre = 'Peripherique' }
        @{ Motif = 'usbxhci|ucx01000|usbhub|usbccgp|usbstor|uaspstor|winusb|usbser|usbd'; Nom = 'USB de Windows'; Genre = 'Usb'; Windows = $true }
        @{ Motif = 'hid|kbd|mou|xusb|xboxgip|xinputhid'; Nom = 'Claviers, souris et manettes'; Genre = 'Usb'; Windows = $true }

        @{ Motif = 'iastor|iavroc|rcraid|rcbottom|amdsata|secnvme|asstor|jraid'; Nom = 'Pilote du disque'; Genre = 'Disque' }
        @{ Motif = 'ntfs|refs|storport|stornvme|storahci|disk\.|classpnp|partmgr|volmgr|volsnap|fvevol|spaceport|exfat|fastfat|iorate|rdyboost|ehstor'; Nom = 'Disques de Windows'; Genre = 'Disque'; Windows = $true }
        @{ Motif = 'googledrivefs|cbfs|dokan|winfsp'; Nom = 'Disque virtuel (Google Drive...)'; Genre = 'Logiciel' }

        @{ Motif = 'amdpsp|amdgpio|amdi2c|amdppkg|amdpcidev|amdpmf|amdmicropep|amduart|amdhsmp'; Nom = 'Pilotes AMD de la carte mère'; Genre = 'CarteMere' }
        @{ Motif = 'ialpss|heci|teedriver|intelpmt|intelgna|intcoed|intcsmb'; Nom = 'Pilotes Intel de la carte mère'; Genre = 'CarteMere' }
        @{ Motif = 'acpi|pci\.|msisadrv|vdrvroot|pdc\.'; Nom = 'Carte mère'; Genre = 'CarteMere'; Windows = $true }

        @{ Motif = 'vgk'; Nom = 'Riot Vanguard'; Genre = 'AntiTriche' }
        @{ Motif = 'easyanticheat|eac_'; Nom = 'Easy Anti-Cheat'; Genre = 'AntiTriche' }
        @{ Motif = 'bedaisy|battleye'; Nom = 'BattlEye'; Genre = 'AntiTriche' }
        @{ Motif = 'faceit|eaanticheat|randgrid|ace-|mhyprot|xhunter'; Nom = 'Anti-triche d''un jeu'; Genre = 'AntiTriche' }

        @{ Motif = 'asw|avg'; Nom = 'Avast ou AVG'; Genre = 'Antivirus' }
        @{ Motif = 'bddci|bdprivmon|gzflt|trufos|vlflt|atc\.'; Nom = 'Bitdefender'; Genre = 'Antivirus' }
        @{ Motif = 'klif|klhk|klflt|klbg|klim|klwfp|klupd|kneps'; Nom = 'Kaspersky'; Genre = 'Antivirus' }
        @{ Motif = 'eamonm|ehdrv|epfw|edevmon'; Nom = 'ESET'; Genre = 'Antivirus' }
        @{ Motif = 'mbam|farflt|mwac'; Nom = 'Malwarebytes'; Genre = 'Antivirus' }
        @{ Motif = 'symef|srtsp|symevnt|bhdrv|idsvi'; Nom = 'Norton'; Genre = 'Antivirus' }
        @{ Motif = 'mfe'; Nom = 'McAfee'; Genre = 'Antivirus' }
        @{ Motif = 'wdfilter|wdnis|wdboot|ksld'; Nom = 'Microsoft Defender'; Genre = 'Antivirus'; Windows = $true }

        @{ Motif = 'rtcore'; Nom = 'MSI Afterburner'; Genre = 'Surveillance' }
        @{ Motif = 'hwinfo'; Nom = 'HWiNFO'; Genre = 'Surveillance' }
        @{ Motif = 'cpuz|gpu-z'; Nom = 'CPU-Z ou GPU-Z'; Genre = 'Surveillance' }
        @{ Motif = 'winring0|r0fancontrol|librehardware|openhardware|pawnio|inpout'; Nom = 'Outil de surveillance (FanControl, OpenRGB...)'; Genre = 'Surveillance' }
        @{ Motif = 'amdryzenmaster'; Nom = 'AMD Ryzen Master'; Genre = 'Surveillance' }
        @{ Motif = 'asrdrv|asromg|asrrgb|asio|asupio|glckio|ene\.|gdrv|gvci|ntiolib|msio'; Nom = 'Utilitaire de la carte mère ou de l''éclairage'; Genre = 'Surveillance' }

        @{ Motif = 'vmci|vmx86|vmnet|vsock'; Nom = 'VMware'; Genre = 'Logiciel' }
        @{ Motif = 'vbox'; Nom = 'VirtualBox'; Genre = 'Logiciel' }
        @{ Motif = 'vmbus|vmswitch|hvix|winhv|hvloader'; Nom = 'Hyper-V'; Genre = 'Logiciel'; Windows = $true }
    )

    Genres = @{
        Graphique    = @(
            @{ Nom = 'Mets le pilote graphique à jour'; Detail = 'S''il vient de changer, remets plutôt la version d''avant.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
            @{ Nom = 'Enlève l''undervolt ou l''overclocking de la carte'; Detail = 'Le temps de voir si ça recommence.' }
            @{ Nom = 'Si ça continue, réinstalle le pilote proprement'; Detail = 'DDU efface l''ancien en entier.'; Bouton = 'Ouvrir Outils'; Onglet = 'OngletOutils' }
        )
        Reseau       = @(
            @{ Nom = 'Mets à jour le pilote réseau ou Wi-Fi'; Detail = 'Il est sur la page de ta carte mère, ou sur celle de ton portable.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
            @{ Nom = 'Essaie sans VPN'; Detail = 'Beaucoup de VPN ajoutent leur propre pilote réseau.' }
            @{ Nom = 'Change de connexion pour comparer'; Detail = 'Le câble si tu es en Wi-Fi, ou l''inverse.' }
        )
        Vpn          = @(
            @{ Nom = 'Mets le VPN à jour'; Detail = 'Son pilote réseau est mis à jour en même temps.' }
            @{ Nom = 'Si ça continue, désinstalle-le le temps de tester'; Detail = 'Le fermer ne suffit pas : son pilote reste chargé.' }
        )
        Bluetooth    = @(
            @{ Nom = 'Mets à jour le pilote Bluetooth'; Detail = 'Il est sur la page de ta carte mère, ou sur celle de ton portable.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
            @{ Nom = 'Coupe le Bluetooth si tu ne t''en sers pas'; Detail = 'L''interrupteur est dans l''onglet Réglages.'; Bouton = 'Ouvrir Réglages'; Onglet = 'OngletReglages' }
        )
        Audio        = @(
            @{ Nom = 'Mets à jour le pilote du son'; Detail = 'Celui de la carte mère, de la carte graphique ou du casque.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
            @{ Nom = 'Débranche le casque ou la carte son USB'; Detail = 'Quelques jours, pour comparer.' }
            @{ Nom = 'Coupe les sorties audio dont tu ne te sers pas'; Detail = 'Par exemple le son des écrans.'; Bouton = 'Ouvrir Périphériques'; Onglet = 'OngletPeripheriques' }
        )
        Usb          = @(
            @{ Nom = 'Débranche les appareils USB dont tu ne te sers pas'; Detail = 'Si les plantages s''arrêtent, rebranche-les un par un.' }
            @{ Nom = 'Change de prise USB'; Detail = 'Directement sur la carte mère, sans rallonge ni multiprise USB.' }
            @{ Nom = 'Mets à jour les pilotes de la carte mère et le BIOS'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
        )
        Peripherique = @(
            @{ Nom = 'Mets ce logiciel à jour'; Detail = 'Son pilote est mis à jour en même temps.' }
            @{ Nom = 'Si ça continue, désinstalle-le le temps de tester'; Detail = 'L''appareil marche en général sans lui, avec moins de réglages.' }
        )
        Disque       = @(
            @{ Nom = 'Copie d''abord tes fichiers importants ailleurs'; Detail = 'Un disque qui fatigue peut lâcher sans prévenir.' }
            @{ Nom = 'Vérifie la santé du disque'; Detail = 'CrystalDiskInfo doit afficher « Correct ».'; Bouton = 'Ouvrir Outils'; Onglet = 'OngletOutils' }
            @{ Nom = 'Mets à jour le BIOS'; Detail = 'Il corrige parfois la gestion des SSD.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
        )
        CarteMere    = @(
            @{ Nom = 'Mets à jour le BIOS et les pilotes de la carte mère'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
            @{ Nom = 'S''ils viennent de changer, reviens en arrière'; Detail = 'Avec un point de restauration, dans l''onglet Réglages.'; Bouton = 'Ouvrir Réglages'; Onglet = 'OngletReglages' }
        )
        AntiTriche   = @(
            @{ Nom = 'Répare ou réinstalle le jeu'; Detail = 'Son anti-triche se réinstalle avec lui.' }
            @{ Nom = 'Ferme les outils de réglage pendant que tu joues'; Detail = 'Afterburner, FanControl ou l''éclairage RGB : les anti-triche les supportent mal.' }
            @{ Nom = 'Mets à jour le BIOS'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
        )
        Antivirus    = @(
            @{ Nom = 'Mets l''antivirus à jour' }
            @{ Nom = 'Garde un seul antivirus'; Detail = 'Deux antivirus en même temps se gênent. Celui de Windows suffit.' }
        )
        Surveillance = @(
            @{ Nom = 'Ferme ce logiciel, et empêche-le de démarrer avec Windows'; Detail = 'Le temps de voir si ça recommence.'; Bouton = 'Ouvrir Applis'; Onglet = 'OngletApplis' }
            @{ Nom = 'Garde un seul outil de surveillance à la fois'; Detail = 'Ils lisent les mêmes capteurs et peuvent se gêner.' }
        )
        Logiciel     = @(
            @{ Nom = 'Mets ce logiciel à jour' }
            @{ Nom = 'Si ça continue, désinstalle-le le temps de tester' }
        )
        Memoire      = @(
            @{ Nom = 'Coupe EXPO ou XMP dans le BIOS'; Detail = 'Si les plantages s''arrêtent, la mémoire était réglée trop vite.'; Bouton = 'Ouvrir Conseils'; Onglet = 'OngletConseils' }
            @{ Nom = 'Teste la mémoire'; Detail = 'L''outil de Windows redémarre le PC et teste pendant 10 à 30 minutes. Enregistre ton travail avant.'; Bouton = 'Tester'; Programme = 'mdsched.exe' }
            @{ Nom = 'Essaie avec une seule barrette, puis l''autre'; Detail = 'PC éteint et débranché.' }
        )
        Materiel     = @(
            @{ Nom = 'Remets le processeur et la mémoire aux réglages d''usine'; Detail = 'Ni undervolt, ni PBO, ni EXPO. S''il ne plante plus, remets-les un par un.'; Bouton = 'Ouvrir Conseils'; Onglet = 'OngletConseils' }
            @{ Nom = 'Surveille les températures'; Detail = 'Avec HWiNFO, pendant un jeu.'; Bouton = 'Ouvrir Outils'; Onglet = 'OngletOutils' }
            @{ Nom = 'Mets à jour le BIOS'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
        )
        Windows      = @(
            @{ Nom = 'Répare les fichiers de Windows'; Detail = 'Dans un terminal ouvert en administrateur, tape : sfc /scannow' }
            @{ Nom = 'Vérifie la santé du disque'; Detail = 'CrystalDiskInfo doit afficher « Correct ».'; Bouton = 'Ouvrir Outils'; Onglet = 'OngletOutils' }
        )
        Pilote       = @(
            @{ Nom = 'Mets à jour la carte graphique, le réseau et la carte mère'; Detail = 'Ce sont les pilotes le plus souvent en cause.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
            @{ Nom = 'Débranche ou désinstalle ce que tu as ajouté récemment'; Detail = 'Un appareil, un VPN, un antivirus, un outil d''éclairage...' }
            @{ Nom = 'Si ça recommence, rouvre cette page'; Detail = 'Avec deux rapports, on voit si le même pilote revient.' }
        )
    }
}
