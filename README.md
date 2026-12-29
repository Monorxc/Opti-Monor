<p align="center"><img src="Application/Lanceur/Logo.png" width="96" alt="Opti Monor logo"></p>
<h1 align="center">Opti Monor</h1>
<p align="center"><b>English</b> | <a href="README.fr.md">Français</a></p>
<p align="center">A Windows optimization app with a Gaming mode and a Desktop mode: one click switches from one to the other, and you can go back whenever you want.<br>It also shows the battery level of your mouse, headset and controller in the taskbar.</p>
<p align="center"><a href="https://github.com/Monorxc/Opti-Monor/releases/latest"><b>Download Opti Monor</b></a></p>

**Opti Monor in one minute** (the devices shown are examples):

https://github.com/user-attachments/assets/867e9733-2a55-4450-b2e4-a2f2402c3db0

![The Opti Monor home page](.github/images/en/home.png)

## Install

1. Download **Opti-Monor-1.11.6.zip** from the [latest version](https://github.com/Monorxc/Opti-Monor/releases/latest).
2. Right-click the ZIP file, then **Properties**. Check **Unblock** at the bottom, then **OK**.
3. Right-click it again, then **Extract All**. Choose a folder of your own, such as Documents.
4. In the extracted folder, open **Opti Monor.exe**.

There is nothing else to install. The app is made for 64-bit Windows 10 and 11.

**Language:** the app opens in French if Windows is in French, and in English otherwise. You can change it in the **Opti Monor** tab, with **Language (Langue)**.

**If Windows shows "Windows protected your PC":** this is because the app is not signed. Click **More info**, then **Run anyway**, only if you downloaded it from this page. If Smart App Control is turned on in Windows 11, it blocks unsigned apps and Opti Monor will not open.

## Opti Monor in Rust (preview)

The whole app is being rewritten in Rust: a new look in clear glass, a window that opens almost at once, and a few new features, such as disconnecting a controller from its icon or hiding the taskbar on some displays only.

![Home in the Rust version](.github/images/rust/home.png)

**[Download the Rust preview](https://github.com/Monorxc/Opti-Monor/releases/tag/rust-v0.8.18)** | [What it changes, and its code](https://github.com/Monorxc/Opti-Monor/tree/rust)

It is a preview: it has been used on one PC only, and several actions have only been tested in simulation so far. It goes in its own folder, and Opti Monor never offers it as an update. The version above remains the normal version.

## What it does

The search box at the top of the menu finds a setting and takes you to it. Just above it, you choose the profile to show, from any tab. The first time you open it, the app suggests the recommended settings for your PC: nothing changes without your click.

| Tab | What it is for |
|---|---|
| **Home** and **Profiles** | One profile per use or per game: mouse, displays, power, Windows settings, apps to close. You can also close every game launcher at once. A profile can apply by itself when a game starts, and be shared with a friend |
| **Mouse** | Polling rate from 125 to 8000 Hz and DPI, for Logitech mice with G HUB |
| **Displays** | Refresh rate, resolution and HDR of each display. With an AMD card, you can also create a custom resolution |
| **Batteries** | Level of wireless mice, keyboards, headsets and controllers from many brands (Logitech, Razer, SteelSeries, Corsair, HyperX, PlayStation...), with icons in the taskbar, in the size you want |
| **Taskbar** | The Opti Monor icon and its right-click shortcuts (modes, mouse Hz and DPI, quit), icons that always stay visible next to the clock, items to hide (search, task view, time, bell...), size of the taskbar and of its icons |
| **Power** | Turning off the display, sleep, power mode |
| **Settings** | Windows settings for gaming, Windows Update and Windows Search services, security with the risks explained, restore points |
| **Privacy** | What Windows and your apps send: diagnostics, advertising, history. One switch per line, or turn everything off at once in Windows |
| **Apps** | Hardware acceleration, running overlays, startup programs. The **Services** view adjusts or disables the services of Windows and of your software, with advice for each one, and can turn off all the useless ones at once |
| **Tools** | Useful software: what you already have, then what you can install. **Customized Spotify** adds themes and extensions to Spotify with Spicetify and its Marketplace, puts them back after a Spotify update, and returns to normal Spotify in one click |
| **Updates** | Opti Monor, graphics driver, BIOS and the software on your PC: what needs an update, what is up to date. **Update everything** does them one after the other, and the crossed-out eye leaves a program aside |
| **Devices** | Audio and system devices to turn off if you do not use them |
| **Graphics card** | AMD or NVIDIA driver settings |
| **FPS** | Measures a game before and after a setting, to see whether it really changes anything |
| **Cleanup** | Temporary files, unplugged devices and the Windows disk cleanup, while you keep using the app |
| **Events** | Windows crashes, errors and blue screens explained simply, with the driver at fault when the report gives it |
| **Tips** | What is worth doing in the BIOS and in Windows, with a step-by-step guide |
| **Opti Monor** | The version you have, what is new in it, the language, a copy of your settings to keep for a new PC, a shortcut on the desktop or in the Start menu, "Report a problem", which prepares the message for you, and "Remove Opti Monor", which puts everything back as before |

The palette button at the top right changes the look: dark or light theme, gradient, transparency, blur, wallpaper.

![Before switching to Gaming mode, you choose the apps, tasks and services to close](.github/images/en/gaming-mode.png)

![The details of what will change in Windows, before applying](.github/images/en/before-after.png)

![Profiles](.github/images/en/profiles.png)

![Mouse: Hz and DPI](.github/images/en/mouse.png)

**Which polling rate should you choose for the mouse?** The higher it is, the more the processor works. At 4000 or 8000 Hz, a modest PC can lose FPS or stutter when the mouse moves. No setting is ideal for everyone: try it on your PC, in your games. The **FPS** tab lets you compare before and after. If you see a drop, go down to 2000 or 1000 Hz.

![Displays: resolution and refresh rate, tried for 15 seconds](.github/images/en/displays.png)

![The services of Windows and of your software](.github/images/en/services.png)

![Updates: Opti Monor, the driver and the software on your PC](.github/images/en/updates.png)

![Batteries](.github/images/en/batteries.png)

![FPS before and after a setting](.github/images/en/fps.png)

![A blue screen explained](.github/images/en/blue-screen.png)

## What changes on your PC

- **Gaming mode:** the app first shows you the apps, tasks and services involved, and you choose what closes. An app you keep open also keeps its services. No service is disabled: switch back to Desktop mode, or restart the PC, and everything comes back.
- **Windows settings:** in **Settings** and **Privacy**, before applying, the app shows you the services, scheduled tasks and registry values that will change, with before and after. Nothing is done without your agreement, and each setting can be put back as before. Windows asks for your permission when administrator rights are needed.
- **Displays:** a new resolution or refresh rate is tried for 15 seconds. If you do not keep it, the old one comes back by itself. Changing the resolution can move the icons on your desktop. A custom resolution is added by the AMD driver, and you can remove it in the same place.
- **Services:** disabling one can stop a program from working. The app remembers how it originally started, and "Put back as before" restores it. The ones Windows needs are not in the list.
- **Windows Update:** you can prevent automatic installation, or turn off the whole service. Without it, no more security fixes and no Microsoft Store: turn it back on from time to time. Windows sometimes turns it back on by itself.
- **Privacy:** Brave, Visual Studio Code and winget are turned off directly in the app. For the others, it tells you where to look.
- **Security:** the switches for SmartScreen, permission requests (UAC) and Microsoft Defender Antivirus are there, with their risks. The Defender switch turns off real-time protection; it stays greyed out if Windows protects it (tamper protection) or if another antivirus has taken over, and buttons take you to Windows Security and to the exclusion of a folder. Turning them off does not give you FPS: it is better to leave them on.
- **Taskbar size:** this goes through TrayCompact, a small program that comes with the app. It is set up the first time you change a size, not before. It loads a module into Windows Explorer, without changing any Windows file, and the taskbar goes back to its size when you remove it.
- **Cleanup:** temporary files are really deleted, this cannot be undone. Those less than 12 hours old are kept, and the tab tells you in advance how much space it would free up.
- **RIG 800 headset:** reading its battery has not been tried on a real headset yet. The app offers to try it in **Batteries**, and only shows the level if you confirm it is right.
- **Customized Spotify:** Spicetify changes the files of the Spotify interface on your PC. It is not made by Spotify, and a Spotify update can remove it or require a few days of waiting. Spotify closes during the installation, and "Back to normal Spotify" puts the original files back.
- **BIOS:** the app never touches it, it only explains what to do.

If the app no longer opens while Gaming mode is on, double-click **2 - RESTAURER.bat** (it restores everything) or restart the PC.

## Internet and privacy

The app has no account and sends nothing about you. Once a day, it checks the websites of AMD or NVIDIA, Revo Uninstaller, GitHub and winget for a new version. Spicetify and Marketplace are also taken from GitHub, and Spotify from Spotify, only when you click "Install". If the PC is not online yet, it keeps what it knew and tries again a few minutes later. You can turn this check off in **Updates**, with "Check at startup".

Your profiles and settings stay on your PC, in the `Application\Donnees` folder.

## Limits

- It is tested by Monorxc on Windows 11, with an AMD processor and graphics card, and by other people with NVIDIA cards. Intel graphics cards, Windows 10 and laptops are planned for, but not tested yet.
- The taskbar size can only be changed on Windows 11.
- It was written in French first. The English version translates the whole app, including the windows opened by the `.bat` files; only the names of those files stay in French. If a sentence sounds wrong, tell us in an [issue](https://github.com/Monorxc/Opti-Monor/issues).
- It has no installer: it is a simple folder, which malware already on your PC could modify. Accept the Windows permission request only when you have just clicked something in the app.
- It is provided as is, without warranty. Create a restore point in **Settings** before changing a lot of things.

A problem? In the **Opti Monor** tab, "Report a problem" prepares a message with your version, your hardware and the latest errors. Your name, your PC's name and your folders are removed from it. You read it, delete what you want, then paste it in an [issue](https://github.com/Monorxc/Opti-Monor/issues) or elsewhere: nothing is sent by itself.

## Update or uninstall

- **Update:** when a version comes out, a button appears at the bottom of the menu. One click, and the app replaces itself and reopens. The file received is compared with the fingerprint given by GitHub, and your profiles are kept.
- **Do you have the very first version?** It is called 1.0 here, but it shows 2.0. It has no update button. Turn off the icons in **Batteries**, close Opti Monor, then extract the new version over the old one. Your profiles are kept. If you changed the Gaming mode list, `Config.psd1`, keep a copy of it first.
- **Changing PC, or reinstalling Windows:** in the **Opti Monor** tab, "Save a copy" puts your profiles, the look and the Windows settings you changed in a file. "Restore a copy" puts them back, and lets you choose. This file contains the names of your games and apps: keep it to yourself.
- **Uninstall:** in the **Opti Monor** tab, "Remove Opti Monor" shows everything that was changed and puts it back as before, with a single permission: Windows settings, services, devices, background program and taskbar size. You can keep what you want. It then shows you the folder, for you to delete.

## For developers

The app is written in PowerShell 5.1 and WPF. What has to be fast is in C#, in `Application\Lanceur`: opening, reading the registry and the profiles, the building blocks of the window and the colors. `Fabriquer.ps1` rebuilds them with the compiler already in Windows. The Battery Hub battery drivers are in JavaScript and run in the Windows engine: `Pilotes.cs` and the `Pilotes` folder. TrayCompact is in C++, with its sources in `Application\Lanceur\TrayCompact\source`. `Lecture.exe`, which reads the graphics card and the devices, and `Carte.exe`, which changes the settings of the graphics card, are in Rust: their sources are in [`Rust/lecture`](https://github.com/Monorxc/Opti-Monor/tree/rust/Rust/lecture) and [`Rust/carte`](https://github.com/Monorxc/Opti-Monor/tree/rust/Rust/carte), on the `rust` branch. The tests are in `Application\Tests*.ps1`. A version is published by itself when its tag is pushed: `.github/workflows/publier.yml`.

The source code is in French. The English version is a table, `Application\Langues\en.tsv`, applied in memory when the app opens: one line per text, French on the left, English on the right. `Tests-Langue.ps1` finds the texts that have no translation.

## Contributors

1. [Monorxc](https://github.com/Monorxc): the idea, the choices, TrayCompact and the testing.
2. [Claude](https://claude.com/claude-code), Anthropic's AI: the code.

Thanks to the people who test it on their PC with an NVIDIA card.

## Credits

The batteries of many devices are read with the drivers of [Battery Hub](https://github.com/battery-hub/battery-hub) (MIT license, in `Application\Lanceur\Pilotes.js`). Opti Monor only keeps the parts that read: those that would have changed a mode of the device are left out.

Customized Spotify relies on [Spicetify](https://github.com/spicetify/cli) and [Marketplace](https://github.com/spicetify/marketplace), two open-source projects. They are not included in Opti Monor: they are taken from their official page when you install them.

The messages of HyperX headsets are described by [HyperX-Cloud-2-Battery-Monitor](https://github.com/auto94/HyperX-Cloud-2-Battery-Monitor) and [HyperHeadset](https://github.com/LennardKittner/HyperHeadset). Those of the RIG 800 headset resemble those of Razer headsets, described by [razer-barracuda](https://github.com/leag/razer-barracuda), [barracuda-x-battery](https://github.com/nightdevx/barracuda-x-battery) and [HeadsetControl](https://github.com/Sapd/HeadsetControl). The brands mentioned belong to their owners, and Opti Monor has no connection with them.
