<p align="center"><img src="Application/Lanceur/Logo.png" width="96" alt="Opti Monor logo"></p>
<h1 align="center">Opti Monor in Rust: preview</h1>
<p align="center"><b>English</b> | <a href="README.fr.md">Français</a></p>
<p align="center">The whole Opti Monor app, rewritten in Rust, with a new look and a few new features.<br>It is a preview: the normal version is <a href="https://github.com/Monorxc/Opti-Monor">on the main page</a>.</p>
<p align="center"><a href="https://github.com/Monorxc/Opti-Monor/releases/tag/rust-v0.8.20"><b>Download the preview</b></a> | <a href="https://github.com/Monorxc/Opti-Monor/releases/latest">Download the normal version</a></p>

![Home in the Rust version](.github/images/rust/home.png)

## Read this first

Every tab is there, but this version has been used on one PC only. These actions were tested on copies and simulations, never yet for real:

- switching to Gaming mode and back;
- the cleanup;
- turning off a service, a device or a startup program;
- AMD settings and custom resolutions;
- installing or updating software, customized Spotify;
- the size of the taskbar;
- updating or removing Opti Monor;
- disconnecting a controller.

Create a restore point first, in **Settings**. If you want something proven, take the [normal version](https://github.com/Monorxc/Opti-Monor/releases/latest).

## Try it

1. If you already use Opti Monor: turn off the icons in **Batteries**, then close it. The two versions must not run at the same time.
2. Download **Opti-Monor-Rust-0.8.20.zip** from the [preview page](https://github.com/Monorxc/Opti-Monor/releases/tag/rust-v0.8.20).
3. Right-click the ZIP file, then **Properties**. Check **Unblock** at the bottom, then **OK**.
4. Right-click it again, then **Extract All**, in a folder of its own. Do not extract it over the normal version.
5. Open **OptiMonorRust.exe**.

It starts with new settings. To bring yours: "Save a copy" in the **Opti Monor** tab of the normal version, then "Restore a copy" in this one.

Later, a small icon at the bottom of the menu tells you when a newer preview is out, and one click installs it.

The app is not signed: if Windows shows "Windows protected your PC", click **More info**, then **Run anyway**, only if you downloaded it from this page.

**Going back:** in the **Opti Monor** tab, "Remove Opti Monor" puts everything back as before, then you delete the folder. The folder also contains the normal version, `Opti Monor.exe`, with the same profiles.

## What is different

- **New look:** clear glass, 26 backgrounds, each with its own colors. Light or dark.
- **Faster:** on the PC where it was measured, the window opens in about 0.1 second instead of 2, and uses about 120 MB of memory instead of 300.
- **Battery icons, display by display:** at the start of the taskbar, next to the Windows logo or next to the clock, with a slider to move them.
- **Light battery icons:** the small program that stays open for them all day now uses about 4 MB of memory instead of about 50, and reads your devices faster. Same look, same menus.
- **Your Logitech mouse without G HUB:** a switch in the Mouse tab closes G HUB and frees about 250 MB of memory. Opti Monor sets the polling rate and the DPI itself, and gives them back every time the mouse turns on. One click brings G HUB back.
- **Its own search:** a switch in the Taskbar tab replaces Windows search, which keeps about 280 MB of memory. Type in the Start menu: your apps, settings, files and calculations show up. The window opens in place of that menu, and you can drag it wherever you like: it remembers. Closed, it uses nothing. One click and a restart bring the Windows one back.
- **Time left:** under the name of each wireless device, how long its battery will last. It starts from what the maker announces, then learns from your own use.
- **Disconnect a controller:** right-click its icon, or use the **Batteries** tab. Never the mouse or the keyboard. A wireless controller comes back when you press its button; with a cable, plug it back in or bring it back from the app. Wired controllers such as the DualSense keep charging in the meantime. You can also choose that it stays disconnected until you bring it back yourself.
- **Taskbar, display by display:** hide it on some displays and keep it on others, in the **Taskbar** tab.
- **Cleanup without the wait:** disk cleanup no longer goes through the Windows tool. The same things are cleared, several at a time: you check what goes, on which drives, and see what each one frees. The small blue screen reports and the Downloads folder are never cleared.
- **What fills your drives:** the **Files** tab shows which folders and files take up space, on every drive. One million files are read in a few seconds, and nothing is deleted from there. You can also find any file by its name, on all your drives, while you type.
- **A Gaming mode that sees the icons near the clock:** Roblox, TranslucentTB, Wootility, Adrenalin, Afterburner… Each has its own line, with what you lose by closing it. "Close as much as possible" ticks them all at once, except anything with an open window, your VPN, your antivirus and what handles your sound, controllers or fans.
- **Visual C++ refreshed:** when a game no longer opens, the **Updates** tab shows which versions are present or damaged, and cleanly reinstalls them from Microsoft's website.
- **Archives:** the **Files** tab opens .zip, .7z and .rar files and creates .zip and .7z files, without WinRAR. An up-to-date Windows 11 is needed; archives with a password are not supported.
- **Music (first trial):** a separate, home-made player for Spotify and the music on your PC, opened from the **Tools** tab. Themes, lyrics, equalizer, cinema mode. It is not made by Spotify and needs a Premium account. It can use Soloist, Spotify's official engine, which you get from them with your personal key; not tried with a real account yet. The other engine is not allowed by Spotify, which may block it. It removes no ads and keeps no tracks.
- **Its own taskbar (trial):** a floating clear glass bar, on every screen if you like: programs, search, music, batteries, the icons near the clock. Next to the Windows one, or in its place. The Windows taskbar is then hidden, never removed: it comes back whenever you want, or by itself if ours stops. Replacing it does not free any memory.
- **PC diagnostic:** for a problem that only happens on your PC, the app checks your displays, taskbar, batteries and graphics card, and turns it into a report.

![Batteries and controllers](.github/images/rust/batteries.png)

![The music player, with made-up tracks](.github/images/rust/music.png)

![The Opti Monor taskbar, with a made-up track](.github/images/rust/taskbar.png)

![Home in a light theme](.github/images/rust/light.png)

A problem? In the **Opti Monor** tab, "Report a problem" checks your PC and prepares a message without your name or your folders. Nothing is sent by itself: you read it, remove what you want, then paste it or save it to a file. Send it in an [issue](https://github.com/Monorxc/Opti-Monor/issues) and say that it is the Rust version.

## For developers

| Folder | Contents |
| --- | --- |
| `Rust/application` | the app, in Rust |
| `Rust/logos` | the battery icons in the taskbar and the automatic profiles, `Batteries.exe` |
| `Rust/lecture` | what uses the graphics card, and the devices, for the normal version, `Lecture.exe` |
| `Rust/carte` | the settings of the graphics card, for the normal version, `Carte.exe` |
| `Rust/musique` | the music player, `Musique.exe` |
| `Rust/barre` | the taskbar, `Barre.exe` |
| `Rust/briques` | the drawing, motion and glass building blocks |
| `Application` | the lists, the translations, and the normal version, `Opti Monor.exe` |

    cd Rust/application
    cargo build --release
    cargo test

The same in `Rust/logos`, `Rust/lecture`, `Rust/carte`, `Rust/musique` and `Rust/barre`.

The ZIP is built by GitHub from this code: `.github/workflows/publier-rust.yml`.

## Credits

`shapes`, `motion` and `compose`, in `Rust/briques`, come from [Smooth](https://github.com/fursonek/smooth) (MIT or Apache-2.0). The other open-source projects inside the program are listed with their licenses in `Rust/Licences.txt`. The credits of the [normal version](https://github.com/Monorxc/Opti-Monor#credits) apply here too.
