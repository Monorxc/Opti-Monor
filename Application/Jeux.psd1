@{
    # Vendus sur Steam, mais ce ne sont pas des jeux : les ouvrir ne change pas de profil. Le numéro est celui de la page Steam.
    PasDesJeux = @{
        '228980'  = 'Steamworks Common Redistributables'
        '431960'  = 'Wallpaper Engine'
        '1812620' = 'DSX'
        '250820'  = 'SteamVR'
        '993090'  = 'Lossless Scaling'
        '388080'  = 'Borderless Gaming'
        '1366800' = 'Crosshair X'
        '629520'  = 'Soundpad'
        '1905180' = 'OBS Studio'
        '1325860' = 'VTube Studio'
        '365670'  = 'Blender'
        '431730'  = 'Aseprite'
        '404790'  = 'Godot Engine'
        '1840'    = 'Source Filmmaker'
    }
    # Des noms qui trahissent un outil, un serveur ou une bande-son.
    NomsExclus = 'Dedicated Server|Redistributable|\bSDK\b|Soundtrack|Steam Linux Runtime|^Proton '

    # Quand le programme ne dit pas son nom, ou pas le bon (Minecraft s'appelle « javaw.exe »). Cherché dans son chemin, dans cet ordre.
    Noms = @(
        @{ Dans = '\\\.lunarclient\\'; Nom = 'Lunar Client (Minecraft)' }
        @{ Dans = 'minecraft|\\\.tlauncher\\|\\PrismLauncher|\\feather'; Nom = 'Minecraft' }
        @{ Dans = '\\Overwatch\\'; Nom = 'Overwatch' }
        @{ Dans = '\\World of Warcraft\\'; Nom = 'World of Warcraft' }
        @{ Dans = '\\Diablo IV\\'; Nom = 'Diablo IV' }
    )
}
