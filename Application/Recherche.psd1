@{
    # ============================================================================
    #  RECHERCHE
    #  Mots    : titre d'une ligne -> autres façons de la chercher. Les accents et les majuscules ne comptent pas.
    #  Entrees : ce qui n'est pas une ligne, ou qui n'existe qu'une fois sa section ouverte.
    #            Cible = nom d'un élément de la fenêtre, ou titre d'une ligne si ce n'est pas Titre. Vue = la vue de l'onglet Applis.
    #            Si    = condition pour la proposer.
    # ============================================================================
    Mots    = @{
        'Enregistrement Xbox (Game DVR)'           = 'capture clip video game bar'
        'Services Xbox'                            = 'game pass manette appli xbox'
        'Accélération de la souris'                = 'précision du pointeur visée aim'
        'Mode Jeu de Windows'                      = 'game mode'
        'Windows Update automatique'               = 'mises à jour bloquer couper désactiver maj pause'
        'Service Windows Update'                   = 'wuauserv usosvc désactiver services'
        'Antivirus Microsoft Defender'             = 'windows defender virus protection temps réel couper désactiver exclusion sécurité'
        'SmartScreen'                              = 'windows a protégé votre ordinateur téléchargement avertissement couper désactiver'
        'Demandes d''autorisation (UAC)'           = 'contrôle de compte utilisateur administrateur couper désactiver'
        'Rapports d''écran bleu'                    = 'bsod minidump plantage whocrashed crash'
        'IOMMU'                                    = 'vt-d amd-vi bios latence couper désactiver'
        'Boost +200 MHz du processeur'             = 'pbo precision overdrive scalar overclocking cpu bios'
        'Pilotes par Windows Update'               = 'driver bloquer maj'
        'Démarrage rapide'                         = 'fast startup boot allumage hibernation'
        'Virtualisation (Hyper-V)'                 = 'vm machine virtuelle wsl docker hyperviseur vbs bac à sable'
        'Télémétrie'                               = 'espion données microsoft diagnostic vie privée'
        'Publicité ciblée'                         = 'pub ads vie privée'
        'Données de diagnostic facultatives'       = 'télémétrie vie privée privacy microsoft'
        'Collecte en arrière-plan'                 = 'tâches planifiées télémétrie ceip compatibility appraiser privacy'
        'Rapports d''erreurs'                       = 'wer wersvc plantage crash microsoft envoyer'
        'Demandes de commentaires'                 = 'feedback avis hub siuf'
        'Diagnostics lus par les applis'           = 'vie privée privacy autorisation'
        'Ce que tu tapes et écris'                 = 'clavier saisie encre dictionnaire vie privée'
        'Reconnaissance vocale en ligne'           = 'voix dictée micro cortana'
        'Historique d''activité'                    = 'timeline chronologie vie privée'
        'Applis que tu ouvres le plus'             = 'suivi lancement démarrer exécuter'
        'Ta langue donnée aux sites'               = 'navigateur web vie privée'
        'Diagnostics de Microsoft Edge'            = 'télémétrie navigateur'
        'Télémétrie de .NET'                       = 'dotnet sdk'
        'winget (installation d''applis)'           = 'télémétrie microsoft store'
        'Suggestions de Windows'                   = 'pub menu démarrer conseils'
        'Internet dans la recherche de Démarrer'   = 'bing web'
        'Impression'                               = 'imprimante spooler'
        'Bluetooth'                                = 'casque manette sans fil appairer'
        'Wi-Fi'                                    = 'wifi réseau internet sans fil'
        'Partage réseau'                           = 'smb nas dossier partagé'
        'Bureau à distance'                        = 'rdp remote'
        'Windows Search (indexation)'              = 'wsearch recherche explorateur fichiers service désactiver'
        'Préchargement des applis (SysMain)'       = 'superfetch disque'
        'Superposition d''affichage (MPO)'         = 'multiplane overlay écran noir scintillement saccade stutter'
        'Minuterie dynamique (dynamic tick)'       = 'timer hpet latence'
        'Point de restauration'                    = 'revenir en arrière sauvegarde système restaurer'
        'Fichiers temporaires'                     = 'temp cache prefetch espace disque clean up nettoyer'
        'Périphériques débranchés'                 = 'fantômes device cleanup usb'
        'Nettoyage de disque Windows'              = 'cleanmgr espace disque'
        'Afficher les logos'                       = 'icônes batterie barre des tâches horloge'
        'Les afficher au démarrage de Windows'     = 'logos batterie allumage lancer'
        'Les mettre à gauche'                      = 'logos batterie place position'
        'RustDesk'                                 = 'anydesk teamviewer distance dépannage contrôle prendre la main'
        'Prévenir quand une batterie est faible'   = 'alerte notification message'
        'Éteindre l''écran après'                  = 'veille minutes délai'
        'Mettre le PC en veille après'             = 'dormir minutes délai'
        'Mode d''alimentation'                     = 'performances puissance équilibré'
        'Plan d''alimentation'                     = 'ultimate haute performance utilisation normale'
        'Changer de profil tout seul'              = 'automatique automatiquement lancement jeu ouvrir'
        'Le profil de chaque jeu'                  = 'choisir fortnite valorant steam jeu par jeu'
        'Raccourci sur le bureau'                  = 'icone lancer ouvrir desktop raccourcis'
        'Dans le menu Démarrer'                    = 'icone lancer ouvrir epingler start raccourci'
        'Langue (Language)'                        = 'langue changer anglais english french traduire traduction translate'
        'Garder une copie'                         = 'sauvegarder sauvegarde exporter enregistrer profils nouveau pc reinstaller windows fichier'
        'Retrouver une copie'                      = 'restaurer importer recuperer sauvegarde profils nouveau pc fichier'
        'Retirer Opti Monor'                       = 'desinstaller supprimer enlever effacer tout remettre comme avant annuler reinitialiser'
        'Signaler un problème'                     = 'bug erreur plantage souci aide contact rapport envoyer discord github support'
        'La page du projet'                        = 'github site mode d''emploi code source'
    }

    Entrees = @(
        # ---- Accueil et profils ----
        @{ Titre = 'Passer en mode Jeu'; Detail = 'Ferme les applis que tu choisis et met en pause les services inutiles en jeu.'; Onglet = 'OngletAccueil'; Cible = 'CarteJeu'; Mots = 'gaming jouer performance fermer applis services' }
        @{ Titre = 'Passer en Bureautique'; Detail = 'Rouvre tes applis et relance les services.'; Onglet = 'OngletAccueil'; Cible = 'CarteBureau'; Mots = 'bureau travail normal rouvrir' }
        @{ Titre = 'Liste du mode Jeu'; Detail = 'Les applis à fermer et les services à mettre en pause, dans le Bloc-notes.'; Onglet = 'OngletAccueil'; Cible = 'LienListe'; Mots = 'config modifier services applis fermer garder' }
        @{ Titre = 'Fermer les lanceurs de jeux'; Detail = 'Steam, Epic Games, Battle.net, Xbox... ceux que tu choisis, ou tous d''un coup.'; Onglet = 'OngletAccueil'; Cible = 'LienLanceurs'; Mots = 'launchers launcher tous quitter arrêter steam epic riot ubisoft ea gog battle.net rockstar xbox' }
        @{ Titre = 'Dernier changement de mode'; Detail = 'Ce qui a été réglé, fermé, rouvert et mis en pause la dernière fois.'; Onglet = 'OngletAccueil'; Cible = 'LienDernier'; Mots = 'historique avant après journal' }
        @{ Titre = 'Profils'; Detail = 'Ce que chaque mode règle : souris, écrans, alimentation, Windows, lanceur. « + Nouveau » en crée un.'; Onglet = 'OngletProfils'; Cible = 'ListeProfils'; Mots = 'créer nouveau sauvegarde enregistrer jeu bureautique fortnite steam riot games epic valorant lanceur' }
        @{ Titre = 'Partager un profil'; Detail = 'Copie un code à envoyer à un ami.'; Onglet = 'OngletProfils'; Cible = 'ListeProfils'; Mots = 'envoyer exporter ami code copier' }
        @{ Titre = 'Importer un profil'; Detail = 'Ajoute le profil dont tu as copié le code.'; Onglet = 'OngletProfils'; Cible = 'BoutonImporter'; Mots = 'recevoir ami code coller partage' }

        # ---- Souris et écrans ----
        @{ Titre = 'Fréquence de la souris'; Detail = 'De 125 à 8000 Hz, pour les souris Logitech.'; Onglet = 'OngletSouris'; Cible = 'CarteSouris'; Mots = 'hz polling rate taux 1000 2000 4000 8000 logitech g hub ghub latence réactivité' }
        @{ Titre = 'DPI de la souris'; Detail = 'La sensibilité, pour les souris Logitech.'; Onglet = 'OngletSouris'; Cible = 'PartieDpi'; Mots = 'dpi sensibilité vitesse curseur 400 800 1600 logitech g hub ghub' }
        @{ Titre = 'Fréquence des écrans'; Detail = 'Hz de chaque écran, essayés 15 secondes avant d''être gardés.'; Onglet = 'OngletEcrans'; Cible = 'ListeEcrans'; Mots = 'hz rafraîchissement 60 120 144 165 240 360 moniteur screen fluide' }
        @{ Titre = 'Résolution des écrans'; Detail = 'Celle de chaque écran, essayée 15 secondes avant d''être gardée.'; Onglet = 'OngletEcrans'; Cible = 'ListeEcrans'; Mots = 'définition taille image étirée stretched 1080p 1440p 4k 4:3 1920x1080 1280x960 moniteur screen' }
        @{ Titre = 'Résolution sur mesure'; Detail = 'Créer la tienne, à la fin du menu de résolution d''un écran.'; Onglet = 'OngletEcrans'; Cible = 'ListeEcrans'; Mots = 'custom personnalisée étirée stretched créer ajouter 1720x1080 1728x1080 1440x1080 amd nvidia' }
        @{ Titre = 'HDR'; Detail = 'L''activer ou le couper, écran par écran.'; Onglet = 'OngletEcrans'; Cible = 'ListeEcrans'; Mots = 'couleurs luminosité contraste moniteur screen' }

        @{ Titre = 'Mesurer les FPS d''un jeu'; Detail = 'Compte les images pendant une minute, puis compare avant et après un réglage.'; Onglet = 'OngletFps'; Cible = 'ListeMesure'; Mots = 'images par seconde benchmark performance fluide saccade 1 % low comparer frametime' }

        # ---- Batteries et alimentation ----
        @{ Titre = 'Niveau des batteries'; Detail = 'Souris, casque, manette, clavier.'; Onglet = 'OngletBatteries'; Cible = 'CartesBatteries'; Mots = 'charge pourcentage autonomie sans fil' }
        @{ Titre = 'Logos dans la barre des tâches'; Detail = 'Les afficher, au démarrage, leur taille, et sur quels écrans.'; Onglet = 'OngletBatteries'; Mots = 'taille grosseur petit grand icônes batterie horloge taskbar second écran' }
        @{ Titre = 'Icônes toujours visibles'; Detail = 'À côté de l''horloge, sans passer par la flèche.'; Onglet = 'OngletBarreTaches'; Cible = 'ListeIcones'; Mots = 'cachées flèche encoche systray zone notification horloge logos afficher barre des tâches taskbar' }
        @{ Titre = 'Icône d''Opti Monor'; Detail = 'À côté de l''horloge, avec des raccourcis au clic droit.'; Onglet = 'OngletBarreTaches'; Cible = 'ListeIcones'; Mots = 'raccourci clic droit menu systray zone notification hz dpi mode jeu bureautique' }
        @{ Titre = 'Masquer des éléments de la barre des tâches'; Detail = 'Recherche, vue des tâches, heure, cloche, badges...'; Onglet = 'OngletBarreTaches'; Cible = 'ListeElements'; Mots = 'cacher enlever loupe search task view widgets météo horloge secondes notifications taskbar personnaliser' }
        @{ Titre = 'Barre des tâches à gauche ou au centre'; Detail = 'La place du bouton Démarrer et des icônes.'; Onglet = 'OngletBarreTaches'; Cible = 'ListeElements'; Mots = 'aligner alignement démarrer taskbar regrouper fenêtres tous les écrans' }
        @{ Titre = 'Taille de la barre des tâches'; Detail = 'Plus fine ou plus haute, avec des profils.'; Onglet = 'OngletBarreTaches'; Cible = 'ListeTaille'; Mots = 'traycompact hauteur réduire petite grande taskbar pixels profil' }
        @{ Titre = 'Taille des icônes à côté de l''horloge'; Detail = 'Et l''écart entre elles.'; Onglet = 'OngletBarreTaches'; Cible = 'ListeTaille'; Mots = 'traycompact réduire petites grandes espacement systray pixels barre des tâches' }
        @{ Titre = 'Réglages conseillés pour ton PC'; Detail = 'Choisis d''après tes composants, avec la fiche de ton PC.'; Onglet = 'OngletAccueil'; Cible = 'LienPc'; Mots = 'composants processeur carte graphique mémoire configuration adapter conseil fiche matériel portable windows version' }
        @{ Titre = 'Ouvrir Battery Hub au démarrage de Windows'; Detail = 'Pour chaque logiciel de batterie installé.'; Onglet = 'OngletBatteries'; Cible = 'AutresBatteries'; Mots = 'batteryhub lancer allumage hyperx cloud'; Si = '$UI.AutresBatteries.Visibility -eq ''Visible'' -or @(Read-AutresLogiciels).Count' }
        @{ Titre = 'Éteindre l''écran après'; Detail = 'Quand tu ne touches plus au PC.'; Onglet = 'OngletAlimentation'; Mots = 'veille minutes délai' }
        @{ Titre = 'Mettre le PC en veille après'; Detail = 'Quand tu ne touches plus au PC.'; Onglet = 'OngletAlimentation'; Mots = 'dormir minutes délai' }
        @{ Titre = 'Mode d''alimentation'; Detail = 'Économies, équilibré ou performances.'; Onglet = 'OngletAlimentation'; Mots = 'performances puissance équilibré' }
        @{ Titre = 'Plan d''alimentation'; Detail = '« Utilisation normale » est conseillé, même pour jouer.'; Onglet = 'OngletAlimentation'; Mots = 'ultimate haute performance' }
        @{ Titre = 'Mettre le PC en veille'; Detail = 'Tout de suite.'; Onglet = 'OngletAlimentation'; Mots = 'dormir maintenant' }
        @{ Titre = 'Éteindre l''écran'; Detail = 'Tout de suite.'; Onglet = 'OngletAlimentation'; Mots = 'maintenant noir' }

        # ---- Applis ----
        @{ Titre = 'Accélération matérielle des applis'; Detail = 'Un interrupteur par appli : navigateurs, Discord, Steam...'; Onglet = 'OngletApplis'; Vue = 'VueAcceleration'; Cible = 'ListeAcceleration'; Mots = 'hardware acceleration gpu carte graphique brave chrome edge firefox opera discord steam spotify epic games' }
        @{ Titre = 'Overlays'; Detail = 'Ce que les logiciels affichent par-dessus tes jeux.'; Onglet = 'OngletApplis'; Vue = 'VueOverlays'; Cible = 'ListeOverlays'; Mots = 'superposition discord steam epic games xbox game bar nvidia geforce amd fps compteur' }
        @{ Titre = 'Ce qui utilise la carte graphique'; Detail = 'En direct, appli par appli.'; Onglet = 'OngletApplis'; Vue = 'VueDirect'; Cible = 'PanneauDirect'; Mots = 'gpu engine dxva checker processus' }
        @{ Titre = 'Services de Windows et des logiciels'; Detail = 'Les désactiver, les mettre en manuel, ou remettre leur départ d''origine.'; Onglet = 'OngletApplis'; Vue = 'VueServices'; Cible = 'PanneauServices'; Mots = 'services.msc serviwin désactiver couper disable manuel automatique arrêter' }
        @{ Titre = 'Programmes et services au démarrage de Windows'; Detail = 'Cocher ou décocher ce qui se lance tout seul.'; Onglet = 'OngletApplis'; Vue = 'VueDemarrage'; Cible = 'PanneauDemarrage'; Mots = 'autoruns autorun lancer allumage startup applications tâches services discord steam epic' }

        # ---- Outils, mises à jour, périphériques, carte graphique ----
        @{ Titre = 'Outils utiles'; Detail = 'Ouvrir ceux que tu as, installer les autres.'; Onglet = 'OngletOutils'; Cible = 'ListeOutils'; Mots = 'winget installer logiciel hwinfo afterburner ddu occt autoruns whocrashed crystaldiskinfo rustdesk anydesk parsec spotify spicetify marketplace musique thème' }
        @{ Titre = 'Contrôleurs audio, vidéo et jeu'; Detail = 'Couper les sorties et les micros en double.'; Onglet = 'OngletPeripheriques'; Mots = 'son haut-parleurs micro casque hdmi realtek doublon gestionnaire' }
        @{ Titre = 'Périphériques système'; Detail = 'Six appareils virtuels dont beaucoup de PC se passent.'; Onglet = 'OngletPeripheriques'; Mots = 'bus énumérateur composite racine umbus ndis virtuel lecteur iso hyper-v bureau à distance rdp gestionnaire' }
        @{ Titre = 'Mise à jour d''Opti Monor'; Detail = 'La version installée, la dernière, et ce qu''elle apporte.'; Onglet = 'OngletMaj'; Cible = 'Opti Monor'; Mots = 'nouvelle version maj github nouveautés télécharger application logiciel' }
        @{ Titre = 'Pilote de la carte graphique'; Detail = 'Version installée et mise à jour.'; Onglet = 'OngletMaj'; Cible = 'ListeMaj'; Mots = 'driver amd nvidia intel radeon geforce adrenalin maj' }
        @{ Titre = 'BIOS de la carte mère'; Detail = 'Version installée et page du fabricant.'; Onglet = 'OngletMaj'; Mots = 'uefi firmware asrock asus msi gigabyte maj' }
        @{ Titre = 'Tout mettre à jour'; Detail = 'Tes logiciels et tes outils à la suite, sans cliquer sur chacun.'; Onglet = 'OngletMaj'; Cible = 'BoutonToutMaj'; Mots = 'tous toutes maj update all winget logiciels d''un coup' }
        @{ Titre = 'Mises à jour de tes logiciels'; Detail = 'Ce que winget peut mettre à jour sur ton PC, un par un ou tous à la suite.'; Onglet = 'OngletMaj'; Cible = 'ListeMaj'; Mots = 'winget nouvelle version maj update logiciel programme application' }
        @{ Titre = 'Réglages de la carte graphique'; Detail = 'Anti-lag, synchronisation verticale, limite de FPS... reliés au pilote.'; Onglet = 'OngletMateriel'; Cible = 'ListeCarte'; Mots = 'amd nvidia radeon geforce vsync freesync gsync fps chill boost rsr sharpening' }

        # ---- Nettoyage, événements, conseils ----
        @{ Titre = 'Revo Uninstaller'; Detail = 'Désinstaller un logiciel sans laisser de traces.'; Onglet = 'OngletNettoyage'; Cible = 'ListeRevo'; Mots = 'désinstaller supprimer enlever programme' }
        @{ Titre = 'Plantages du PC'; Detail = 'Écrans bleus, arrêts brutaux, erreurs matérielles.'; Onglet = 'OngletEvenements'; Cible = 'TuilesStabilite'; Mots = 'crash bsod écran bleu redémarrage stabilité whocrashed' }
        @{ Titre = 'Messages de Windows'; Detail = 'L''Observateur d''événements, trié et expliqué.'; Onglet = 'OngletEvenements'; Mots = 'erreurs journal anomalies problème' }
        @{ Titre = 'Conseils BIOS et Windows'; Detail = 'EXPO, Resizable BAR, undervolt, stabilité : ce qui vaut le coup sur ton PC.'; Onglet = 'OngletConseils'; Cible = 'ConseilsFaire'; Mots = 'expo xmp rebar undervolt curve optimizer ram timings iommu hags secure boot optimiser' }
    )
}
