// TrayCompact.exe : garde la barre des tâches à la taille choisie et propose les curseurs de réglage.
//
//   TrayCompact.exe                 ouvre le réglage
//   TrayCompact.exe --background    démarre sans fenêtre (utilisé au démarrage de Windows)
//   TrayCompact.exe --quit          remet l'affichage d'origine et s'arrête
//   TrayCompact.exe --leave         s'arrête sans rien changer à l'affichage (mise à jour du programme)
//   TrayCompact.exe --regler E B I M   change l'écart, la barre, les icônes et « tout à la même taille » (0 ou 1), comme les curseurs
//   TrayCompact.exe --profil N         prend le profil N, ou « Windows d'origine » avec 0, comme le menu de l'icône
//                                   Ces deux-là servent à Opti Monor. Ils démarrent le programme, sans fenêtre, s'il ne tourne pas.
//   TrayCompact.exe --inject P C    usage interne : charge la DLL dans le processus P, réglages C (tc::Pack)
#define WIN32_LEAN_AND_MEAN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <windowsx.h>
#include <commctrl.h>
#include <dwmapi.h>
#include <objidl.h>
#include <shellapi.h>
#include <tlhelp32.h>
#include <algorithm>
#include <string>
#include <thread>
#include <utility>
#include <vector>
using std::max;
using std::min;
#include <gdiplus.h>
#include "desktop.h"
#include "resource.h"
#include "shared.h"

namespace gp = Gdiplus;

namespace {

constexpr wchar_t kName[] = L"TrayCompact";
constexpr wchar_t kUiClass[] = L"TrayCompact.Settings";
constexpr wchar_t kRunKey[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
constexpr wchar_t kThemeKey[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
constexpr wchar_t kTrayKey[] = L"Control Panel\\NotifyIconSettings";   // les icônes près de l'heure, et celles qui restent visibles
constexpr wchar_t kApprovedKey[] = L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

constexpr UINT kMsgShowUi = WM_APP + 1;
constexpr UINT kMsgQuit = WM_APP + 2;
constexpr UINT kMsgInjected = WM_APP + 3;     // wParam : Outcome, lParam : processus
constexpr UINT kMsgWatched = WM_APP + 4;      // wParam : l'explorateur s'est arrêté pendant la surveillance
constexpr UINT kMsgMoved = WM_APP + 5;        // la hauteur est changée et le bureau remis en ordre
constexpr UINT kMsgTray = WM_APP + 6;         // l'icône près de l'heure
constexpr UINT kMsgLook = WM_APP + 7;         // --regler. wParam : écart | barre << 8 | icônes << 16 | même taille << 24

enum : UINT_PTR { kTimerEnsure = 1, kTimerSave = 2, kTimerApply = 3, kTimerStatus = 4, kTimerPromote = 5 };
enum : int { kIdSame = 105, kIdWindows, kIdAuto, kIdStatus = 109, kIdOpen, kIdQuit,
    kIdProfiles = 120, kIdNew, kIdRename, kIdDelete, kIdName, kIdProfile = 130,   // un par profil
    kIdTitle = 200, kIdValue = 210, kIdSlider = 220, kIdMin = 230, kIdMax = 240, kIdMiddle = 250 };   // un de chaque par curseur

#ifdef TC_BENCH
constexpr DWORD kWatchMs = 2500;
#else
constexpr DWORD kWatchMs = 30000;   // l'explorateur doit tenir ce délai après l'activation
#endif
constexpr int kMaxFailures = 2;
constexpr int kMaxProfiles = 6, kMaxName = 24;

struct Profile {
    std::wstring name;
    tc::Look look;
    int icon = tc::kIconWindows, iconSame = tc::kIconSame;
};

struct {
    HINSTANCE instance;
    HWND main, ui;
    UINT taskbarCreated;
    tc::Look look = tc::k2022;      // tc::kWindows = désactivé
    int icon = tc::kIconWindows, iconSame = tc::kIconSame;   // taille des icônes, retenue à part pour « tout à la même taille »
    std::vector<Profile> profiles;
    int profile = -1;               // celui qui est utilisé ; ce qu'on règle s'y garde. -1 : aucun
    int failures;                   // arrêts de l'explorateur juste après l'activation
    int attempts;
    bool injecting;
    HANDLE moving = nullptr;        // un changement de hauteur est en cours
    bool again = false;             // ... et le réglage a encore changé depuis
    std::wstring status;
} g;

// ---------------------------------------------------------------- fichiers et réglages

std::wstring ExePath() {
    std::wstring path(MAX_PATH, L'\0');
    while (true) {
        const DWORD n = GetModuleFileNameW(nullptr, path.data(), DWORD(path.size()));
        if (n < path.size()) { path.resize(n); return path; }
        path.resize(path.size() * 2);
    }
}
std::wstring Beside(const wchar_t* file) {
    auto path = ExePath();
    return path.substr(0, path.find_last_of(L'\\') + 1) + file;
}
void SaveInt(const wchar_t* key, int value, const wchar_t* section = kName) {
    WritePrivateProfileStringW(section, key, std::to_wstring(value).c_str(), Beside(L"TrayCompact.ini").c_str());
}
int LoadInt(const wchar_t* key, int fallback, const wchar_t* section = kName) {
    return GetPrivateProfileIntW(section, key, fallback, Beside(L"TrayCompact.ini").c_str());
}
int WantedIcon() { return g.look.same ? g.iconSame : g.icon; }

// Le fichier passe en Unicode, sinon Windows y perdrait certaines lettres des noms de profils
void PrepareSettings() {
    const auto path = Beside(L"TrayCompact.ini"), fresh = path + L".tmp";
    std::string old;
    if (const HANDLE file = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ, nullptr, OPEN_EXISTING, 0, nullptr); file != INVALID_HANDLE_VALUE) {
        old.resize(min<DWORD>(GetFileSize(file, nullptr), 1 << 20));
        DWORD read = 0;
        const bool ok = ReadFile(file, old.data(), DWORD(old.size()), &read, nullptr) && read == old.size();
        CloseHandle(file);
        if (!ok || old.starts_with("\xFF\xFE")) return;
    } else if (GetLastError() != ERROR_FILE_NOT_FOUND) return;
    std::wstring text(1, L'\xFEFF');
    text.resize(1 + old.size());
    text.resize(1 + MultiByteToWideChar(CP_ACP, 0, old.data(), int(old.size()), text.data() + 1, int(old.size())));
    const HANDLE file = CreateFileW(fresh.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    if (file == INVALID_HANDLE_VALUE) return;
    DWORD written = 0;
    const bool ok = WriteFile(file, text.data(), DWORD(text.size() * sizeof(wchar_t)), &written, nullptr);
    CloseHandle(file);
    if (!ok || !MoveFileExW(fresh.c_str(), path.c_str(), MOVEFILE_REPLACE_EXISTING)) DeleteFileW(fresh.c_str());
}
std::wstring Section(int profile) { return L"Profil " + std::to_wstring(profile + 1); }

void SaveLook(const wchar_t* section, tc::Look const& look, int icon, int iconSame) {
    SaveInt(L"Ecart", look.cell, section);
    SaveInt(L"Barre", look.bar, section);
    SaveInt(L"Icones", icon, section);
    SaveInt(L"IconesEgales", iconSame, section);
    SaveInt(L"MemeTaille", look.same, section);
}
Profile LoadLook(const wchar_t* section, int cell) {
    Profile p;
    p.icon = tc::Clamp(LoadInt(L"Icones", tc::kIconWindows, section), tc::kIconMin, tc::kIconMax);
    p.iconSame = tc::Clamp(LoadInt(L"IconesEgales", tc::kIconSame, section), tc::kIconMin, tc::kIconMax);
    const bool same = LoadInt(L"MemeTaille", 0, section) != 0;
    p.look = tc::Valid({ LoadInt(L"Ecart", cell, section), LoadInt(L"Barre", tc::kBarWindows, section), same ? p.iconSame : p.icon, same });
    return p;
}
void SaveSettings() {
    const auto path = Beside(L"TrayCompact.ini");
    SaveLook(kName, g.look, g.icon, g.iconSame);
    SaveInt(L"Profils", int(g.profiles.size()));
    SaveInt(L"Profil", g.profile + 1);
    for (int i = 0; i < kMaxProfiles; ++i) {
        const auto section = Section(i);
        if (i >= int(g.profiles.size())) { WritePrivateProfileStringW(section.c_str(), nullptr, nullptr, path.c_str()); continue; }
        const auto& p = g.profiles[i];
        WritePrivateProfileStringW(section.c_str(), L"Nom", (L"\"" + p.name + L"\"").c_str(), path.c_str());   // entre guillemets : les espaces sont gardés
        SaveLook(section.c_str(), p.look, p.icon, p.iconSame);
    }
}
void LoadSettings() {
    PrepareSettings();
    const auto now = LoadLook(kName, tc::kCell2022);
    g.look = now.look;
    g.icon = now.icon;
    g.iconSame = now.iconSame;
    g.failures = LoadInt(L"Echecs", 0);
    const int count = LoadInt(L"Profils", -1);
    const Profile old{ L"2022", tc::k2022 };   // Windows 11 à sa sortie
    if (count < 0) {   // première fois : le réglage en place, et trois exemples
        g.profiles = { now, old, { L"Petite barre", { tc::kCell2022, 40, 16 } }, { L"Grande barre", { 28, 56, 20 }, 20 } };
        g.profiles[0].name = L"Normal";
        g.profile = 0;
        SaveInt(L"Profil2022", 1);
        return SaveSettings();
    }
    for (int i = 0; i < min(count, kMaxProfiles); ++i) {
        const auto section = Section(i);
        auto p = LoadLook(section.c_str(), tc::kCell2022);
        wchar_t name[kMaxName + 1]{};
        GetPrivateProfileStringW(section.c_str(), L"Nom", section.c_str(), name, kMaxName + 1, Beside(L"TrayCompact.ini").c_str());
        p.name = name;
        g.profiles.push_back(std::move(p));
    }
    g.profile = tc::Clamp(LoadInt(L"Profil", 0), 0, int(g.profiles.size())) - 1;
    if (LoadInt(L"Profil2022", 0)) return;
    // Avant, 2022 était un bouton à part : il devient un profil, une seule fois, et reste choisi s'il l'était
    SaveInt(L"Profil2022", 1);
    if (g.profiles.size() >= kMaxProfiles) return;
    const int at = min(1, int(g.profiles.size()));
    g.profiles.insert(g.profiles.begin() + at, old);
    if (g.profile >= at) ++g.profile;
    else if (g.profile < 0 && g.look == old.look) g.profile = at;
    SaveSettings();
}
bool Active() { return g.look != tc::kWindows; }

bool AutostartEnabled() {
    wchar_t command[1024];
    DWORD size = sizeof command;
    if (RegGetValueW(HKEY_CURRENT_USER, kRunKey, kName, RRF_RT_REG_SZ, nullptr, command, &size)) return false;
    BYTE state[16]{};
    size = sizeof state;   // bit 0 : désactivé depuis le Gestionnaire des tâches
    return RegGetValueW(HKEY_CURRENT_USER, kApprovedKey, kName, RRF_RT_REG_BINARY, nullptr, state, &size) || !(state[0] & 1);
}
void SetAutostart(bool on) {
    if (on) {
        const auto command = L"\"" + ExePath() + L"\" --background";
        RegSetKeyValueW(HKEY_CURRENT_USER, kRunKey, kName, REG_SZ, command.c_str(), DWORD((command.size() + 1) * sizeof(wchar_t)));
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, kRunKey, kName);
    }
    RegDeleteKeyValueW(HKEY_CURRENT_USER, kApprovedKey, kName);
}

// ---------------------------------------------------------------- liaison avec l'explorateur

DWORD ShellProcess() {
#ifdef TC_BENCH
    HWND window = FindWindowW(L"TrayBenchShell", nullptr);
#else
    HWND window = GetShellWindow();
    if (!window) window = FindWindowW(L"Shell_TrayWnd", nullptr);
#endif
    DWORD pid = 0;
    if (window) GetWindowThreadProcessId(window, &pid);
    return pid;
}
HWND FindHost(DWORD process) {
    HWND host = nullptr;
    while ((host = FindWindowExW(HWND_MESSAGE, host, tc::kHostClass, nullptr))) {
        DWORD pid = 0;
        GetWindowThreadProcessId(host, &pid);
        if (pid == process) return host;
    }
    return nullptr;
}
LRESULT Ask(HWND host, UINT message, WPARAM w = 0) {
    DWORD_PTR result = 0;
    SendMessageTimeoutW(host, message, w, 0, SMTO_ABORTIFHUNG, 1500, &result);
    return LRESULT(result);
}

// Une version 1.0.x, encore chargée jusqu'au prochain démarrage de l'explorateur, ne sait régler que l'écart
bool OldHost(HWND host) {
    wchar_t title[64]{};
    GetWindowTextW(host, title, 64);
    return wcsncmp(title, tc::kTitlePrefix, wcslen(tc::kTitlePrefix)) != 0;
}
WPARAM Order(HWND host, tc::Look const& look) {
    if (OldHost(host)) return look.cell == tc::kCellWindows ? 0 : look.cell;
    return WPARAM(tc::Pack(look));
}

// Une de nos DLL, de n'importe quelle version, est-elle déjà dans ce processus ?
bool AlreadyInside(DWORD process) {
    HANDLE list = INVALID_HANDLE_VALUE;
    for (int i = 0; i < 20 && list == INVALID_HANDLE_VALUE; ++i) {
        list = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, process);
        if (list == INVALID_HANDLE_VALUE && GetLastError() != ERROR_BAD_LENGTH) break;
    }
    if (list == INVALID_HANDLE_VALUE) return true;   // dans le doute, on s'abstient
    MODULEENTRY32W m{ sizeof m };
    bool found = false;
    for (BOOL more = Module32FirstW(list, &m); more && !found; more = Module32NextW(list, &m))
        found = !_wcsnicmp(m.szModule, tc::kDllPrefix, wcslen(tc::kDllPrefix)) && wcsstr(m.szModule, L".dll");
    CloseHandle(list);
    return found;
}

constexpr int kCodeAlreadyInside = 5;

// Exécuté dans un processus séparé et bref : le moteur XAML ne reste pas chargé dans le programme principal.
int Inject(DWORD process, const wchar_t* data) {
    using Initialize = HRESULT(WINAPI*)(LPCWSTR, DWORD, LPCWSTR, LPCWSTR, CLSID, LPCWSTR);
    if (AlreadyInside(process)) return kCodeAlreadyInside;   // un seul branchement par explorateur, sans exception
    const HMODULE xaml = LoadLibraryExW(L"Windows.UI.Xaml.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    const auto initialize = xaml ? reinterpret_cast<Initialize>(GetProcAddress(xaml, "InitializeXamlDiagnosticsEx")) : nullptr;
    if (!initialize) return 2;
    const auto dll = Beside(tc::kDllFile);
    for (int i = 1; i <= 200; ++i) {   // un point de connexion par fil d'affichage : on prend le premier qui existe
        const auto connection = L"VisualDiagConnection" + std::to_wstring(i);
        const HRESULT hr = initialize(connection.c_str(), process, nullptr, dll.c_str(), tc::kTapClsid, data);
        if (hr != HRESULT_FROM_WIN32(ERROR_NOT_FOUND)) return SUCCEEDED(hr) ? 0 : 3;
    }
    return 4;
}

enum class Outcome : WPARAM { Failed, Ok, ShellStopped, NextStart };

Outcome RunInjector(DWORD process, tc::Look look) {
    const HANDLE shell = OpenProcess(SYNCHRONIZE, FALSE, process);
    if (!shell) return Outcome::Failed;
    std::wstring command = L"\"" + ExePath() + L"\" --inject " + std::to_wstring(process) + L" " + std::to_wstring(tc::Pack(look));
    STARTUPINFOW si{ sizeof si };
    PROCESS_INFORMATION pi{};
    DWORD code = 1;
    if (CreateProcessW(nullptr, command.data(), nullptr, nullptr, FALSE, CREATE_NO_WINDOW, nullptr, nullptr, &si, &pi)) {
        const HANDLE both[] = { pi.hProcess, shell };
        if (WaitForMultipleObjects(2, both, FALSE, 20000) == WAIT_OBJECT_0) GetExitCodeProcess(pi.hProcess, &code);
        else TerminateProcess(pi.hProcess, 1);   // bloqué, ou l'explorateur s'est arrêté entre-temps
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    auto outcome = Outcome::Failed;
    const int tries = code == 0 ? 150 : code == kCodeAlreadyInside ? 30 : 0;
    for (int i = 0; i < tries && outcome == Outcome::Failed; ++i) {
        if (FindHost(process)) outcome = Outcome::Ok;
        else if (WaitForSingleObject(shell, 100) == WAIT_OBJECT_0) break;
    }
    if (outcome != Outcome::Ok && WaitForSingleObject(shell, 0) == WAIT_OBJECT_0) outcome = Outcome::ShellStopped;
    else if (outcome == Outcome::Failed && AlreadyInside(process)) outcome = Outcome::NextStart;
    CloseHandle(shell);
    return outcome;
}

void SetStatus(std::wstring text) {
    g.status = std::move(text);
    if (g.ui) SetDlgItemTextW(g.ui, kIdStatus, g.status.c_str());
}
void RefreshStatus(HWND host) {
    if (!Active()) return SetStatus(L"Désactivé : affichage d'origine de Windows");
    const auto answer = Ask(host, tc::kMsgQuery), icons = answer & (tc::kRefused - 1);
    auto newer = g.look;
    newer.cell = tc::kCellWindows;
    if (OldHost(host) && newer != tc::kWindows) return SetStatus(L"Taille de la barre et des icônes : au prochain démarrage de Windows");
    if (answer & tc::kRefused) return SetStatus(L"Windows refuse cette taille de barre : elle garde la sienne");
    SetStatus(L"Actif : " + std::to_wstring(icons) + (icons > 1 ? L" icônes réglées" : L" icône réglée"));
}

// Hauteur en cours, d'après la DLL ; -1 pour une version 1.0.x
int BarNow(HWND host) {
    wchar_t title[64]{};
    int cell, bar;
    GetWindowTextW(host, title, 64);
    return swscanf_s(title, L"TC2 %d %d", &cell, &bar) == 2 ? bar : -1;
}
// Sur un fil à part : change la hauteur en gardant les icônes du bureau à leur place
DWORD WINAPI MoveBar(void* order) {
    const HWND host = FindHost(ShellProcess());
#ifdef TC_BENCH   // le banc ne touche jamais au vrai bureau
    if (host) Ask(host, tc::kMsgSet, WPARAM(order));
    Sleep(150);
#else
    const bool com = SUCCEEDED(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE));
    {
        desk::Desktop desktop;
        const bool keep = com && desktop.Remember();
        if (host) Ask(host, tc::kMsgSet, WPARAM(order));
        if (keep) desktop.Keep();
    }
    if (com) CoUninitialize();
#endif
    PostMessageW(g.main, kMsgMoved, 0, 0);
    return 0;
}
void SetLook(HWND host, WPARAM order, int bar) {
    if (const int now = BarNow(host); now > 0 && now != bar) g.moving = CreateThread(nullptr, 0, MoveBar, reinterpret_cast<void*>(order), 0, nullptr);
    if (!g.moving) Ask(host, tc::kMsgSet, order);
}
// Avant de s'arrêter : ne pas laisser le bureau en désordre
void FinishMove() {
    const HANDLE moving = std::exchange(g.moving, nullptr);
    if (!moving) return;
    const auto end = GetTickCount64() + 4000;
    for (auto now = GetTickCount64(); now < end; now = GetTickCount64()) {   // l'explorateur prévient toutes les fenêtres et attend leur réponse
        if (MsgWaitForMultipleObjects(1, &moving, FALSE, DWORD(end - now), QS_SENDMESSAGE) != WAIT_OBJECT_0 + 1) break;
        MSG msg;
        PeekMessageW(&msg, nullptr, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
    }
    CloseHandle(moving);
}

void Ensure() {
    if (g.injecting) return;
    if (g.moving) { g.again = true; return; }
    const DWORD shell = ShellProcess();
    if (const HWND host = shell ? FindHost(shell) : nullptr) {
        SetLook(host, Order(host, g.look), g.look.bar);
        return RefreshStatus(host);
    }
    if (!Active()) return RefreshStatus(nullptr);
    if (!shell) {   // l'explorateur est arrêté ou en train de redémarrer
        SetStatus(L"En attente de la barre des tâches…");
        SetTimer(g.main, kTimerEnsure, 1500, nullptr);
        return;
    }
    g.injecting = true;
    SetStatus(L"Activation…");
    std::thread([shell, look = g.look] {
        PostMessageW(g.main, kMsgInjected, WPARAM(RunInjector(shell, look)), shell);
    }).detach();
}

// Garde-fou : si l'explorateur s'arrête deux fois de suite juste après l'activation, on n'insiste pas.
void WatchShell(DWORD process) {
    std::thread([process] {
        const HANDLE shell = OpenProcess(SYNCHRONIZE, FALSE, process);
        const bool stopped = !shell || WaitForSingleObject(shell, kWatchMs) == WAIT_OBJECT_0;
        if (shell) CloseHandle(shell);
        PostMessageW(g.main, kMsgWatched, stopped, 0);
    }).detach();
}

void Change(tc::Look look) {
    const bool tall = tc::Valid(look).bar != g.look.bar;
    g.look = tc::Valid(look);
    if (Active()) g.attempts = 0;
    // Changer la hauteur fait bouger toutes les fenêtres agrandies : on attend que le curseur marque une pause
    if (tall) SetTimer(g.main, kTimerApply, 120, nullptr);
    else Ensure();
    SetTimer(g.main, kTimerSave, 400, nullptr);
}

// ---------------------------------------------------------------- profils

void ShowUi();
void ShowLook();

// Ce qu'on vient de régler se garde dans le profil utilisé
void KeepInProfile() {
    if (g.profile < 0) return;
    auto& p = g.profiles[g.profile];
    p.look = g.look;
    p.icon = g.icon;
    p.iconSame = g.iconSame;
    SetTimer(g.main, kTimerSave, 400, nullptr);
}
void UseProfile(int index) {
    const auto& p = g.profiles[index];
    g.profile = index;
    g.icon = p.icon;
    g.iconSame = p.iconSame;
    Change(p.look);
}
void NewProfile() {   // part du réglage en cours
    if (g.profiles.size() >= kMaxProfiles) return;
    std::wstring name;
    for (int n = 1; name.empty(); ++n) {
        name = L"Profil " + std::to_wstring(n);
        for (const auto& p : g.profiles) if (p.name == name) { name.clear(); break; }
    }
    g.profiles.push_back({ name, g.look, g.icon, g.iconSame });
    g.profile = int(g.profiles.size()) - 1;
    SetTimer(g.main, kTimerSave, 400, nullptr);
}
void DeleteProfile() {   // l'affichage ne change pas
    if (g.profile < 0) return;
    g.profiles.erase(g.profiles.begin() + g.profile);
    g.profile = -1;
    SetTimer(g.main, kTimerSave, 400, nullptr);
}

// Commandes communes à la fenêtre et au menu de l'icône
bool Command(int id) {
    if (id >= kIdProfile && id < kIdProfile + int(g.profiles.size())) {
        UseProfile(id - kIdProfile);
    } else if (id == kIdWindows) {   // ne touche à aucun profil
        g.profile = -1;
        g.icon = tc::kIconWindows;
        Change(tc::kWindows);
    } else if (id == kIdOpen) {
        ShowUi();
    } else if (id == kIdQuit) {
        SendMessageW(g.main, kMsgQuit, 0, 0);
        return true;
    } else {
        return false;
    }
    ShowLook();
    return true;
}

// ---------------------------------------------------------------- icône près de l'heure

// Une petite barre des tâches avec trois icônes, claire ou foncée selon la barre
HICON DrawTrayIcon(int size) {
    DWORD light = 0, bytes = sizeof light;
    RegGetValueW(HKEY_CURRENT_USER, kThemeKey, L"SystemUsesLightTheme", RRF_RT_REG_DWORD, nullptr, &light, &bytes);
    const COLORREF bar = light ? RGB(56, 56, 56) : RGB(255, 255, 255), first = light ? RGB(0, 95, 184) : RGB(96, 205, 255);
    BITMAPINFO info{};
    info.bmiHeader = { sizeof info.bmiHeader, size, -size, 1, 32, BI_RGB };
    DWORD* pixels = nullptr;
    const HBITMAP color = CreateDIBSection(nullptr, &info, DIB_RGB_COLORS, reinterpret_cast<void**>(&pixels), nullptr, 0);
    if (!color) return nullptr;
    constexpr int kFine = 8;   // points par côté de pixel, pour des bords doux
    for (int y = 0; y < size; ++y) for (int x = 0; x < size; ++x) {
        int hits = 0, red = 0, green = 0, blue = 0;
        for (int k = 0; k < kFine * kFine; ++k) {
            // Dessin sur une grille de 16 : la barre fait 15 x 9, chaque icône 3 x 3
            const float u = (x + (k % kFine + .5f) / kFine) * 16 / size, v = (y + (k / kFine + .5f) / kFine) * 16 / size;
            const float cx = std::clamp(u, 2.f, 13.f) - u, cy = std::clamp(v, 5.f, 10.f) - v;
            if (cx * cx + cy * cy > 4) continue;   // coins arrondis de 2
            COLORREF c = bar;
            if (v >= 6 && v < 9 && u >= 1 && u < 14 && int(u - 1) % 5 < 3) {
                if (u >= 4) continue;   // les deux autres sont évidées
                c = first;
            }
            ++hits;
            red += GetRValue(c); green += GetGValue(c); blue += GetBValue(c);
        }
        if (hits) pixels[y * size + x] = DWORD(hits * 255 / (kFine * kFine)) << 24 | DWORD(red / hits) << 16 | DWORD(green / hits) << 8 | DWORD(blue / hits);
    }
    const std::vector<BYTE> none(size_t((size + 15) / 16 * 2) * size);
    const HBITMAP mask = CreateBitmap(size, size, 1, 1, none.data());
    ICONINFO icon{ TRUE, 0, 0, mask, color };
    const HICON result = CreateIconIndirect(&icon);
    DeleteObject(mask);
    DeleteObject(color);
    return result;
}
void ShowTray() {
#ifndef TC_BENCH   // le banc ne met rien dans la vraie barre
    NOTIFYICONDATAW n{ sizeof n };
    n.hWnd = g.main;
    n.uID = 1;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    n.uCallbackMessage = kMsgTray;
    n.hIcon = DrawTrayIcon(MulDiv(max(tc::kIconWindows, g.look.icon), GetDpiForSystem(), 96));
    wcsncpy_s(n.szTip, (g.profile < 0 ? std::wstring(kName) : kName + std::wstring(L" : ") + g.profiles[g.profile].name).c_str(), _TRUNCATE);
    if (!Shell_NotifyIconW(NIM_MODIFY, &n) && Shell_NotifyIconW(NIM_ADD, &n)) {
        n.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &n);
        SetTimer(g.main, kTimerPromote, 1500, nullptr);
    }
    if (n.hIcon) DestroyIcon(n.hIcon);
#endif
}
void HideTray() {
    NOTIFYICONDATAW n{ sizeof n };
    n.hWnd = g.main;
    n.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &n);
}
// Windows 11 range les nouvelles icônes derrière la flèche ^. On sort la nôtre une seule fois : après, l'utilisateur en fait ce qu'il veut.
void PromoteTray() {
    if (LoadInt(L"IconeSortie", 0)) return;
    HKEY root = nullptr;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, kTrayKey, 0, KEY_READ, &root)) return;
    const auto exe = ExePath();
    wchar_t name[256], path[1024];
    for (DWORD i = 0, length = 256; !RegEnumKeyExW(root, i, name, &length, nullptr, nullptr, nullptr, nullptr); ++i, length = 256) {
        DWORD size = sizeof path;
        if (RegGetValueW(root, name, L"ExecutablePath", RRF_RT_REG_SZ, nullptr, path, &size) || _wcsicmp(path, exe.c_str())) continue;
        const DWORD on = 1;
        if (!RegSetKeyValueW(root, name, L"IsPromoted", REG_DWORD, &on, sizeof on)) SaveInt(L"IconeSortie", 1);
    }
    RegCloseKey(root);
}
void TrayMenu(int x, int y) {
    const HMENU menu = CreatePopupMenu();
    for (int i = 0; i < int(g.profiles.size()); ++i) {
        std::wstring text;
        for (const wchar_t c : g.profiles[i].name) text += c == L'&' ? L"&&" : std::wstring(1, c);
        AppendMenuW(menu, MF_STRING, kIdProfile + i, text.c_str());
    }
    if (g.profile >= 0) CheckMenuRadioItem(menu, kIdProfile, kIdProfile + kMaxProfiles - 1, kIdProfile + g.profile, MF_BYCOMMAND);
    if (!g.profiles.empty()) AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, kIdWindows, L"Windows d'origine");
    if (g.profile < 0 && !Active()) CheckMenuRadioItem(menu, kIdWindows, kIdWindows, kIdWindows, MF_BYCOMMAND);
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, kIdOpen, L"Régler…");
    AppendMenuW(menu, MF_STRING, kIdQuit, L"Quitter (remet Windows d'origine)");
    SetMenuDefaultItem(menu, kIdOpen, FALSE);
    SetForegroundWindow(g.main);   // sans quoi le menu resterait ouvert quand on clique ailleurs
    const int id = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | GetSystemMetrics(SM_MENUDROPALIGNMENT) * TPM_RIGHTALIGN, x, y, g.main, nullptr);
    PostMessageW(g.main, WM_NULL, 0, 0);
    DestroyMenu(menu);
    if (id) Command(id);
}

// ---------------------------------------------------------------- fenêtre de réglage

struct {
    bool dark;
    COLORREF back, text, soft, line, face, faceHot, faceDown, accent, onAccent;
    HBRUSH brush, faceBrush;
    HFONT body, strong, small_;
    UINT dpi = 96;
    int renaming = -1, deleting = -1;   // profil dont on change le nom, ou dont la suppression attend un second clic
    ULONG_PTR gdiplus;
} ui;

int Px(int dip) { return MulDiv(dip, ui.dpi, 96); }
gp::Color C(COLORREF c) { return gp::Color(GetRValue(c), GetGValue(c), GetBValue(c)); }

void LoadTheme() {
    DWORD light = 1, size = sizeof light;
    RegGetValueW(HKEY_CURRENT_USER, kThemeKey, L"AppsUseLightTheme", RRF_RT_REG_DWORD, nullptr, &light, &size);
    ui.dark = !light;
    if (ui.dark) {
        ui.back = RGB(32, 32, 32); ui.text = RGB(255, 255, 255); ui.soft = RGB(176, 176, 176); ui.line = RGB(58, 58, 58);
        ui.face = RGB(45, 45, 45); ui.faceHot = RGB(54, 54, 54); ui.faceDown = RGB(40, 40, 40); ui.accent = RGB(96, 205, 255); ui.onAccent = RGB(0, 0, 0);
    } else {
        ui.back = RGB(243, 243, 243); ui.text = RGB(26, 26, 26); ui.soft = RGB(95, 95, 95); ui.line = RGB(222, 222, 222);
        ui.face = RGB(253, 253, 253); ui.faceHot = RGB(247, 247, 247); ui.faceDown = RGB(240, 240, 240); ui.accent = RGB(0, 95, 184); ui.onAccent = RGB(255, 255, 255);
    }
    BYTE palette[32];
    size = sizeof palette;
    if (!RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent", L"AccentPalette", RRF_RT_REG_BINARY, nullptr, palette, &size) && size == 32) {
        const BYTE* c = palette + (ui.dark ? 1 : 4) * 4;   // même nuance que les contrôles de Windows 11
        ui.accent = RGB(c[0], c[1], c[2]);
        ui.onAccent = (c[0] * 299 + c[1] * 587 + c[2] * 114) / 1000 > 140 ? RGB(0, 0, 0) : RGB(255, 255, 255);
    }
    for (const HBRUSH b : { ui.brush, ui.faceBrush }) if (b) DeleteObject(b);
    ui.brush = CreateSolidBrush(ui.back);
    ui.faceBrush = CreateSolidBrush(ui.face);
}
HFONT MakeFont(int size, int weight) {
    return CreateFontW(-Px(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI Variable Text");
}

// Les trois curseurs, de haut en bas
enum { kBar, kIcon, kCell, kSliders };
constexpr struct { const wchar_t *title, *low, *middle, *high; int min, max; } kSlider[kSliders] = {
    { L"Taille de la barre", L"Petite", L"Normale", L"Grande", tc::kBarMin, tc::kBarMax },
    { L"Taille des icônes", L"Petites", nullptr, L"Grandes", tc::kIconMin, tc::kIconMax },
    { L"Écart entre les icônes", L"Collées", nullptr, L"Espacées", tc::kCellMin, tc::kCellWindows },
};
constexpr int kWidth = 396, kEdge = 20, kRight = kWidth - kEdge, kInner = kRight - kEdge;
constexpr int kChipWidth = 114, kChipHeight = 32, kChipStep = 7, kProfiles = 113;   // les profils occupent le haut de la fenêtre
constexpr int kSliderStep = 84, kBelow = kProfiles + 18 + kSliders * kSliderStep, kHeight = kBelow + 152;

// Trois profils par ligne ; « + Nouveau » suit le dernier
void PlaceChip(int id, int cell, bool shown) {
    SetWindowPos(GetDlgItem(g.ui, id), nullptr, Px(kEdge + cell % 3 * (kChipWidth + kChipStep)), Px(42 + cell / 3 * (kChipHeight + kChipStep)), Px(kChipWidth), Px(kChipHeight),
        SWP_NOZORDER | SWP_NOACTIVATE | (shown ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
}
void ShowProfiles() {
    const int count = int(g.profiles.size());
    for (int i = 0; i < kMaxProfiles; ++i) {
        const HWND chip = GetDlgItem(g.ui, kIdProfile + i);
        wchar_t text[64];
        GetWindowTextW(chip, text, 64);
        if (i < count && g.profiles[i].name != text) SetWindowTextW(chip, g.profiles[i].name.c_str());
        PlaceChip(kIdProfile + i, i, i < count);
        InvalidateRect(chip, nullptr, FALSE);
    }
    PlaceChip(kIdNew, min(count, kMaxProfiles - 1), count < kMaxProfiles);
    if (ui.deleting != g.profile) ui.deleting = -1;
    SetDlgItemTextW(g.ui, kIdDelete, ui.deleting < 0 ? L"Supprimer" : L"Confirmer ?");
    SetDlgItemTextW(g.ui, kIdProfiles, g.profile < 0 ? L"Profil : aucun" : L"Profil");
    for (const int id : { kIdRename, kIdDelete }) {
        const HWND link = GetDlgItem(g.ui, id);
        if (g.profile < 0 && GetFocus() == link) SetFocus(GetDlgItem(g.ui, kIdSlider));
        EnableWindow(link, g.profile >= 0);
        InvalidateRect(link, nullptr, FALSE);
    }
}
// Le nom se change sur place, dans la case du profil
void BeginRename() {
    if (g.profile < 0) return;
    const HWND chip = GetDlgItem(g.ui, kIdProfile + g.profile), edit = GetDlgItem(g.ui, kIdName);
    RECT r;
    GetWindowRect(chip, &r);
    MapWindowPoints(nullptr, g.ui, reinterpret_cast<POINT*>(&r), 2);
    ui.renaming = g.profile;
    SetWindowTextW(edit, g.profiles[g.profile].name.c_str());
    SetWindowPos(edit, HWND_TOP, r.left + Px(8), (r.top + r.bottom - Px(20)) / 2, r.right - r.left - Px(16), Px(20), SWP_SHOWWINDOW);
    SendMessageW(edit, EM_SETSEL, 0, -1);
    SetFocus(edit);
    InvalidateRect(chip, nullptr, FALSE);
}
void EndRename(bool keep) {
    const int index = std::exchange(ui.renaming, -1);   // cacher la case rappelle cette fonction
    if (index < 0) return;
    const HWND edit = GetDlgItem(g.ui, kIdName);
    wchar_t text[kMaxName + 1]{};
    GetWindowTextW(edit, text, kMaxName + 1);
    std::wstring name = text;
    std::erase(name, L'"');   // sert de limite dans le fichier
    name.erase(0, name.find_first_not_of(L' '));
    name.erase(name.find_last_not_of(L' ') + 1);
    if (keep && !name.empty() && index < int(g.profiles.size())) {
        g.profiles[index].name = name;
        SetTimer(g.main, kTimerSave, 400, nullptr);
    }
    if (GetFocus() == edit) SetFocus(GetDlgItem(g.ui, kIdProfile + index));
    ShowWindow(edit, SW_HIDE);
    ShowProfiles();
}

void Layout(HWND w) {
    for (HFONT* f : { &ui.body, &ui.strong, &ui.small_ }) if (*f) DeleteObject(*f);
    ui.body = MakeFont(14, FW_NORMAL);
    ui.strong = MakeFont(14, FW_SEMIBOLD);
    ui.small_ = MakeFont(12, FW_NORMAL);
    auto place = [&](int id, int x, int y, int cx, int cy, HFONT font) {
        const HWND c = GetDlgItem(w, id);
        SetWindowPos(c, nullptr, Px(x), Px(y), Px(cx), Px(cy), SWP_NOZORDER | SWP_NOACTIVATE);
        SendMessageW(c, WM_SETFONT, WPARAM(font), FALSE);
    };
    place(kIdProfiles, kEdge, 16, 180, 20, ui.strong);
    place(kIdRename, kRight - 150, 14, 74, 24, ui.small_);
    place(kIdDelete, kRight - 74, 14, 74, 24, ui.small_);
    SendDlgItemMessageW(w, kIdName, WM_SETFONT, WPARAM(ui.body), FALSE);
    for (int i = 0; i < kSliders; ++i) {
        const int y = kProfiles + 18 + i * kSliderStep;
        place(kIdTitle + i, kEdge, y, 240, 20, ui.strong);
        place(kIdValue + i, kRight - 110, y, 110, 20, ui.strong);
        place(kIdSlider + i, kEdge - 8, y + 21, kInner + 16, 32, ui.body);
        place(kIdMin + i, kEdge, y + 52, 118, 16, ui.small_);
        if (kSlider[i].middle) place(kIdMiddle + i, kWidth / 2 - 59, y + 52, 118, 16, ui.small_);
        place(kIdMax + i, kRight - 118, y + 52, 118, 16, ui.small_);
        SendDlgItemMessageW(w, kIdSlider + i, TBM_SETTHUMBLENGTH, Px(20), 0);
    }
    place(kIdWindows, kEdge, kBelow, kInner, 32, ui.body);
    place(kIdSame, kEdge, kBelow + 54, kInner, 30, ui.body);
    place(kIdAuto, kEdge, kBelow + 87, kInner, 30, ui.body);
    place(kIdStatus, kEdge, kBelow + 124, kInner, 18, ui.small_);
    if (g.ui) { EndRename(true); ShowProfiles(); }
    InvalidateRect(w, nullptr, TRUE);
}

void ShowLook() {
    if (!g.ui) return;
    const int shown[] = { g.look.bar, g.look.icon, g.look.cell };
    for (int i = 0; i < kSliders; ++i) {
        SetDlgItemTextW(g.ui, kIdValue + i, (std::to_wstring(shown[i]) + L" px").c_str());
        const HWND slider = GetDlgItem(g.ui, kIdSlider + i);
        if (GetCapture() != slider) SendMessageW(slider, TBM_SETPOS, TRUE, shown[i]);
        InvalidateRect(slider, nullptr, FALSE);   // entier : Windows ne redessinerait que le curseur standard, plus étroit que le nôtre
    }
    Button_SetCheck(GetDlgItem(g.ui, kIdSame), g.look.same ? BST_CHECKED : BST_UNCHECKED);
    for (int id : { kIdWindows, kIdSame }) InvalidateRect(GetDlgItem(g.ui, id), nullptr, FALSE);
    ShowProfiles();
}

void Rounded(gp::GraphicsPath& path, gp::RectF r, float radius) {
    const float d = radius * 2;
    path.AddArc(r.X, r.Y, d, d, 180, 90);
    path.AddArc(r.GetRight() - d, r.Y, d, d, 270, 90);
    path.AddArc(r.GetRight() - d, r.GetBottom() - d, d, d, 0, 90);
    path.AddArc(r.X, r.GetBottom() - d, d, d, 90, 90);
    path.CloseFigure();
}
bool ShowsFocus(HWND control) {
    return GetFocus() == control && !(SendMessageW(control, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS);
}

// Dessiné en entier à chaque fois : Windows garde une image du curseur et n'en efface que son propre repère, plus petit que le nôtre
LRESULT DrawSlider(const NMCUSTOMDRAW* d) {
    if (d->dwDrawStage != CDDS_PREPAINT) return CDRF_DODEFAULT;
    const HWND control = d->hdr.hwndFrom;
    RECT all{}, channel{}, thumb{};
    GetClientRect(control, &all);
    SendMessageW(control, TBM_GETCHANNELRECT, 0, LPARAM(&channel));
    SendMessageW(control, TBM_GETTHUMBRECT, 0, LPARAM(&thumb));
    const float cx = (thumb.left + thumb.right) / 2.0f, cy = (thumb.top + thumb.bottom) / 2.0f;
    FillRect(d->hdc, &all, ui.brush);
    gp::Graphics gfx(d->hdc);
    gfx.SetSmoothingMode(gp::SmoothingModeAntiAlias);

    gp::Pen rest(C(ui.dark ? RGB(154, 154, 154) : RGB(134, 134, 134)), float(Px(4))), done(C(ui.accent), float(Px(4)));
    for (gp::Pen* p : { &rest, &done }) { p->SetStartCap(gp::LineCapRound); p->SetEndCap(gp::LineCapRound); }
    gfx.DrawLine(&rest, cx, cy, float(channel.right) - Px(2), cy);
    gfx.DrawLine(&done, float(channel.left) + Px(2), cy, cx, cy);

    const bool focus = ShowsFocus(control);
    const float outer = Px(20) / 2.0f, inner = Px(GetCapture() == control ? 10 : 12) / 2.0f;
    gp::SolidBrush ring(C(ui.dark ? RGB(69, 69, 69) : RGB(255, 255, 255))), dot(C(ui.accent));
    gp::Pen edge(C(focus ? ui.text : (ui.dark ? RGB(80, 80, 80) : RGB(205, 205, 205))), focus ? 2.0f : 1.0f);
    gfx.FillEllipse(&ring, cx - outer, cy - outer, outer * 2, outer * 2);
    gfx.DrawEllipse(&edge, cx - outer + .5f, cy - outer + .5f, outer * 2 - 1, outer * 2 - 1);
    gfx.FillEllipse(&dot, cx - inner, cy - inner, inner * 2, inner * 2);
    return CDRF_SKIPDEFAULT;
}

LRESULT DrawButton(const NMCUSTOMDRAW* d) {
    if (d->dwDrawStage != CDDS_PREPAINT) return CDRF_DODEFAULT;
    const HWND control = d->hdr.hwndFrom;
    RECT rc = d->rc;
    FillRect(d->hdc, &rc, ui.brush);
    gp::Graphics gfx(d->hdc);
    gfx.SetSmoothingMode(gp::SmoothingModeAntiAlias);
    wchar_t text[128];
    GetWindowTextW(control, text, 128);
    SetBkMode(d->hdc, TRANSPARENT);
    SelectObject(d->hdc, ui.body);

    if (d->hdr.idFrom == kIdAuto || d->hdr.idFrom == kIdSame) {   // interrupteur
        SetTextColor(d->hdc, ui.text);
        DrawTextW(d->hdc, text, -1, &rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        const bool on = Button_GetCheck(control) == BST_CHECKED;
        const float w = float(Px(40)), h = float(Px(20)), x = rc.right - w - 1, y = (rc.top + rc.bottom - h) / 2.0f;
        gp::GraphicsPath track;
        Rounded(track, { x, y, w, h - 1 }, (h - 1) / 2);
        if (on) { gp::SolidBrush fill(C(ui.accent)); gfx.FillPath(&fill, &track); }
        else { gp::Pen edge(C(ui.soft), 1.0f); gfx.DrawPath(&edge, &track); }
        const float k = float(Px(12)), kx = on ? x + w - k - Px(4) : x + Px(4), ky = y + (h - 1 - k) / 2;
        gp::SolidBrush knob(C(on ? ui.onAccent : ui.soft));
        gfx.FillEllipse(&knob, kx, ky, k, k);
        if (ShowsFocus(control)) { SetTextColor(d->hdc, ui.text); SetBkColor(d->hdc, ui.back); DrawFocusRect(d->hdc, &rc); }
        return CDRF_SKIPDEFAULT;
    }
    const int id = int(d->hdr.idFrom), chip = id - kIdProfile;
    const bool hot = d->uItemState & CDIS_HOT, down = d->uItemState & CDIS_SELECTED;
    if (id == kIdRename || id == kIdDelete) {   // simple texte
        SelectObject(d->hdc, ui.small_);
        SetTextColor(d->hdc, !IsWindowEnabled(control) ? ui.line : hot || down || ui.deleting >= 0 && id == kIdDelete ? ui.text : ui.soft);
        DrawTextW(d->hdc, text, -1, &rc, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        if (ShowsFocus(control)) { SetTextColor(d->hdc, ui.text); SetBkColor(d->hdc, ui.back); DrawFocusRect(d->hdc, &rc); }
        return CDRF_SKIPDEFAULT;
    }
    const bool renaming = chip >= 0 && chip == ui.renaming;
    const bool chosen = !renaming && (chip >= 0 ? chip == g.profile : id == kIdWindows && g.profile < 0 && !Active());
    gp::GraphicsPath shape;
    Rounded(shape, { rc.left + .5f, rc.top + .5f, float(rc.right - rc.left - 1), float(rc.bottom - rc.top - 1) }, float(Px(4)));
    gp::SolidBrush fill(C(chosen ? ui.accent : renaming ? ui.face : down ? ui.faceDown : hot ? ui.faceHot : ui.face));
    gp::Pen edge(C(ShowsFocus(control) ? ui.text : chosen || renaming ? ui.accent : ui.line), ShowsFocus(control) ? 2.0f : 1.0f);
    gfx.FillPath(&fill, &shape);
    gfx.DrawPath(&edge, &shape);
    if (renaming) return CDRF_SKIPDEFAULT;
    SetTextColor(d->hdc, chosen ? ui.onAccent : ui.text);
    InflateRect(&rc, -Px(6), 0);
    DrawTextW(d->hdc, text, -1, &rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    return CDRF_SKIPDEFAULT;
}

void DecorateFrame(HWND w) {
    const BOOL dark = ui.dark;
    DwmSetWindowAttribute(w, 20 /*DWMWA_USE_IMMERSIVE_DARK_MODE*/, &dark, sizeof dark);
    DwmSetWindowAttribute(w, 35 /*DWMWA_CAPTION_COLOR*/, &ui.back, sizeof ui.back);
}

LRESULT CALLBACK UiProc(HWND w, UINT m, WPARAM wp, LPARAM lp) {
    switch (m) {
    case WM_CREATE: {
        ui.dpi = GetDpiForWindow(w);
        auto add = [&](const wchar_t* cls, const wchar_t* text, DWORD style, int id) {
            return CreateWindowExW(0, cls, text, WS_CHILD | WS_VISIBLE | style, 0, 0, 0, 0, w, HMENU(INT_PTR(id)), g.instance, nullptr);
        };
        add(L"STATIC", L"Profil", SS_NOPREFIX, kIdProfiles);
        add(L"BUTTON", L"Renommer", WS_TABSTOP, kIdRename);
        add(L"BUTTON", L"Supprimer", WS_TABSTOP, kIdDelete);
        for (int i = 0; i < kMaxProfiles; ++i) add(L"BUTTON", L"", WS_TABSTOP | WS_CLIPSIBLINGS, kIdProfile + i);
        add(L"BUTTON", L"+ Nouveau", WS_TABSTOP, kIdNew);
        SendMessageW(add(L"EDIT", L"", WS_TABSTOP | ES_AUTOHSCROLL | ES_CENTER, kIdName), EM_SETLIMITTEXT, kMaxName, 0);
        ShowWindow(GetDlgItem(w, kIdName), SW_HIDE);
        for (int i = 0; i < kSliders; ++i) {
            const auto& k = kSlider[i];
            add(L"STATIC", k.title, SS_NOPREFIX, kIdTitle + i);
            add(L"STATIC", L"", SS_RIGHT | SS_NOPREFIX, kIdValue + i);
            const HWND slider = add(TRACKBAR_CLASSW, k.title, WS_TABSTOP | TBS_HORZ | TBS_NOTICKS | TBS_BOTH | TBS_FIXEDLENGTH, kIdSlider + i);
            SendMessageW(slider, TBM_SETRANGE, FALSE, MAKELPARAM(k.min, k.max));
            SendMessageW(slider, TBM_SETPAGESIZE, 0, 2);
            add(L"STATIC", k.low, SS_NOPREFIX, kIdMin + i);
            if (k.middle) add(L"STATIC", k.middle, SS_CENTER | SS_NOPREFIX, kIdMiddle + i);
            add(L"STATIC", k.high, SS_RIGHT | SS_NOPREFIX, kIdMax + i);
        }
        add(L"BUTTON", L"Windows d'origine", WS_TABSTOP, kIdWindows);
        add(L"BUTTON", L"Tout à la même taille", WS_TABSTOP | BS_AUTOCHECKBOX, kIdSame);
        Button_SetCheck(add(L"BUTTON", L"Lancer au démarrage de Windows", WS_TABSTOP | BS_AUTOCHECKBOX, kIdAuto), AutostartEnabled() ? BST_CHECKED : BST_UNCHECKED);
        add(L"STATIC", g.status.c_str(), SS_NOPREFIX | SS_ENDELLIPSIS, kIdStatus);
        Layout(w);
        return 0;
    }
    case WM_DPICHANGED: {
        ui.dpi = HIWORD(wp);
        const auto r = reinterpret_cast<const RECT*>(lp);
        SetWindowPos(w, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top, SWP_NOZORDER | SWP_NOACTIVATE);
        Layout(w);
        return 0;
    }
    case WM_SETTINGCHANGE:
        if (lp && !wcscmp(reinterpret_cast<const wchar_t*>(lp), L"ImmersiveColorSet")) {
            LoadTheme();
            DecorateFrame(w);
            RedrawWindow(w, nullptr, nullptr, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        }
        return 0;
    case WM_ERASEBKGND: {
        RECT rc;
        GetClientRect(w, &rc);
        FillRect(HDC(wp), &rc, ui.brush);
        rc = { Px(kEdge), Px(kBelow + 43), Px(kRight), Px(kBelow + 43) + max(1, Px(1)) };   // séparateur
        const HBRUSH line = CreateSolidBrush(ui.line);
        FillRect(HDC(wp), &rc, line);
        DeleteObject(line);
        return 1;
    }
    case WM_CTLCOLORSTATIC:
    case WM_CTLCOLORBTN: {
        const int id = GetDlgCtrlID(HWND(lp));
        SetTextColor(HDC(wp), id >= kIdMin || id == kIdStatus ? ui.soft : ui.text);
        SetBkColor(HDC(wp), ui.back);
        return LRESULT(ui.brush);
    }
    case WM_CTLCOLOREDIT:
        SetTextColor(HDC(wp), ui.text);
        SetBkColor(HDC(wp), ui.face);
        return LRESULT(ui.faceBrush);
    case WM_TIMER:   // la suppression n'a pas été confirmée
        KillTimer(w, wp);
        ui.deleting = -1;
        ShowProfiles();
        return 0;
    case WM_NOTIFY: {
        const auto h = reinterpret_cast<const NMHDR*>(lp);
        if (h->code != NM_CUSTOMDRAW) return 0;
        const auto d = reinterpret_cast<const NMCUSTOMDRAW*>(lp);
        return h->idFrom >= kIdSlider ? DrawSlider(d) : DrawButton(d);
    }
    case WM_HSCROLL: {
        const int value = int(SendMessageW(HWND(lp), TBM_GETPOS, 0, 0));
        auto look = g.look;
        switch (GetDlgCtrlID(HWND(lp)) - kIdSlider) {
        case kBar: look.bar = value; look.icon = WantedIcon(); break;   // l'icône reprend sa taille si la barre lui en laisse la place
        case kIcon: (look.same ? g.iconSame : g.icon) = look.icon = value; break;
        case kCell: look.cell = value; break;
        }
        if (tc::Valid(look) != g.look) Change(look);
        KeepInProfile();
        ShowLook();
        return 0;
    }
    case WM_COMMAND:
        switch (LOWORD(wp)) {
        case kIdNew:
            NewProfile();
            ShowLook();
            BeginRename();
            return 0;
        case kIdRename: BeginRename(); return 0;
        case kIdDelete:
            if (ui.deleting >= 0 && ui.deleting == g.profile) {
                KillTimer(w, 1);
                DeleteProfile();
                ShowLook();
            } else if (g.profile >= 0) {
                ui.deleting = g.profile;
                SetTimer(w, 1, 4000, nullptr);
                ShowProfiles();
            }
            return 0;
        case kIdName:
            if (HIWORD(wp) == EN_KILLFOCUS) EndRename(true);
            return 0;
        case IDOK: EndRename(true); return 0;   // Entrée
        case kIdSame: {
            auto look = g.look;
            look.same = g.look.same = Button_GetCheck(HWND(lp)) == BST_CHECKED;
            look.icon = WantedIcon();
            Change(look);
            KeepInProfile();
            ShowLook();
            return 0;
        }
        case kIdAuto:
            SetAutostart(Button_GetCheck(HWND(lp)) == BST_CHECKED);
            Button_SetCheck(HWND(lp), AutostartEnabled() ? BST_CHECKED : BST_UNCHECKED);
            return 0;
        case IDCANCEL:   // Échap
            if (ui.renaming >= 0) EndRename(false);
            else DestroyWindow(w);
            return 0;
        default: Command(LOWORD(wp)); return 0;
        }
    case WM_DESTROY:
        EndRename(true);
        g.ui = nullptr;
        ui.deleting = -1;
        KillTimer(g.main, kTimerSave);
        SaveSettings();
        gp::GdiplusShutdown(ui.gdiplus);   // le programme reste : son icône près de l'heure sert de raccourci
        return 0;
    }
    return DefWindowProcW(w, m, wp, lp);
}

void BringUp() {   // visible même si Windows refuse le premier plan au programme
    // Pas ShowWindow : dans un programme lancé « caché », Windows cacherait la première fenêtre affichée ainsi
    SetWindowPos(g.ui, nullptr, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
#ifndef TC_BENCH   // sur le banc, la fenêtre reste hors de l'écran et ne prend pas le clavier
    SetWindowPos(g.ui, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    SetWindowPos(g.ui, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    SetForegroundWindow(g.ui);
#endif
}

void ShowUi() {
    if (g.ui) {
        if (IsIconic(g.ui)) ShowWindow(g.ui, SW_RESTORE);
        BringUp();
        return;
    }
    INITCOMMONCONTROLSEX icc{ sizeof icc, ICC_BAR_CLASSES | ICC_STANDARD_CLASSES };
    InitCommonControlsEx(&icc);
    gp::GdiplusStartupInput input;
    gp::GdiplusStartup(&ui.gdiplus, &input, nullptr);
    LoadTheme();
    WNDCLASSEXW wc{ sizeof wc };
    wc.lpfnWndProc = UiProc;
    wc.hInstance = g.instance;
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.hIcon = LoadIconW(g.instance, MAKEINTRESOURCEW(IDI_APP));
    wc.lpszClassName = kUiClass;
    RegisterClassExW(&wc);
    // En bas à droite, juste au-dessus des icônes : on voit l'effet pendant qu'on règle
    RECT area{};
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &area, 0);
    const DWORD style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    ui.dpi = GetDpiForSystem();
    RECT r{ 0, 0, Px(kWidth), Px(kHeight) };
    AdjustWindowRectExForDpi(&r, style, FALSE, WS_EX_COMPOSITED, ui.dpi);
    const int cx = r.right - r.left, cy = r.bottom - r.top;
    g.ui = CreateWindowExW(WS_EX_COMPOSITED, kUiClass, kName, style, area.right - cx - Px(12), max(int(area.top), int(area.bottom) - cy - Px(12 + max(0, tc::kBarMax - g.look.bar))), cx, cy, nullptr, nullptr, g.instance, nullptr);
    DecorateFrame(g.ui);
    ShowLook();
    Ensure();
#ifdef TC_BENCH
    SetWindowPos(g.ui, nullptr, -9000, -9000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
#endif
    BringUp();
}

// ---------------------------------------------------------------- fenêtre principale invisible

void CountShellStop(bool stopped) {
    if (GetSystemMetrics(SM_SHUTTINGDOWN)) return;
    g.failures = stopped ? g.failures + 1 : 0;
    const bool giveUp = g.failures >= kMaxFailures && Active();
    if (giveUp) {
        g.failures = 0;
        g.profile = -1;   // les profils restent tels quels
        g.icon = tc::kIconWindows;
        g.look = tc::kWindows;
        SaveSettings();
    }
    SaveInt(L"Echecs", g.failures);
    if (!giveUp) return;
    ShowLook();
    SetStatus(L"Désactivé par sécurité");
    MessageBoxW(g.ui, L"L'explorateur Windows a redémarré deux fois juste après l'activation. TrayCompact s'est désactivé par sécurité.\n\n"
        L"Une mise à jour a peut-être changé la barre des tâches.", kName, MB_OK | MB_ICONWARNING | MB_SETFOREGROUND);
}

LRESULT CALLBACK MainProc(HWND w, UINT m, WPARAM wp, LPARAM lp) {
    if (m == g.taskbarCreated && m) {   // l'explorateur vient de (re)créer la barre
        SetTimer(w, kTimerEnsure, 2000, nullptr);
        ShowTray();
        return 0;
    }
    switch (m) {
    case WM_TIMER:
        KillTimer(w, wp);
        if (wp == kTimerEnsure || wp == kTimerApply) Ensure();
        if (wp == kTimerApply) SetTimer(w, kTimerStatus, 2500, nullptr);   // le temps de voir si Windows accepte la hauteur
        if (wp == kTimerSave) { SaveSettings(); ShowTray(); }
        if (wp == kTimerPromote) PromoteTray();
        if (wp == kTimerStatus && !g.injecting)
            if (const HWND host = FindHost(ShellProcess())) RefreshStatus(host);
        return 0;
    case kMsgInjected:
        g.injecting = false;
        if (Outcome(wp) == Outcome::Ok) {
            g.attempts = 0;
            WatchShell(DWORD(lp));
            Ensure();   // le réglage a pu changer entre-temps
        } else if (Outcome(wp) == Outcome::ShellStopped) {
            CountShellStop(true);
            SetTimer(w, kTimerEnsure, 2000, nullptr);
        } else if (Outcome(wp) == Outcome::NextStart) {
            SetStatus(L"Sera actif au prochain démarrage de Windows");
        } else if (++g.attempts < 10) {
            SetTimer(w, kTimerEnsure, 4000, nullptr);
        } else {
            SetStatus(L"Cette version de la barre des tâches n'est pas prise en charge");
        }
        return 0;
    case kMsgWatched:
        CountShellStop(wp != 0);
        return 0;
    case kMsgMoved:
        if (g.moving) CloseHandle(g.moving);
        g.moving = nullptr;
        if (std::exchange(g.again, false)) Ensure();
        return 0;
    case kMsgShowUi:
        ShowUi();
        return 0;
    case kMsgTray:
        if (LOWORD(lp) == NIN_SELECT || LOWORD(lp) == NIN_KEYSELECT) ShowUi();
        else if (LOWORD(lp) == WM_CONTEXTMENU) TrayMenu(GET_X_LPARAM(wp), GET_Y_LPARAM(wp));
        return 0;
    case kMsgLook: {
        const auto look = tc::Unpack(wp);
        // La taille demandée est retenue même si la barre est trop basse pour elle, comme avec les curseurs
        (look.same ? g.iconSame : g.icon) = tc::Clamp(int(wp >> 16 & 255), tc::kIconMin, tc::kIconMax);
        if (look != g.look) Change(look);
        KeepInProfile();
        ShowLook();
        return 1;
    }
    case WM_COMMAND:
        Command(LOWORD(wp));
        return 0;
    case WM_SETTINGCHANGE:
        if (lp && !wcscmp(reinterpret_cast<const wchar_t*>(lp), L"ImmersiveColorSet")) ShowTray();
        return 0;
    case kMsgQuit:
        KillTimer(w, kTimerApply);
        FinishMove();
        if (const HWND host = FindHost(ShellProcess())) SetLook(host, 0, tc::kBarWindows);
        DestroyWindow(w);
        return 1;
    case WM_CLOSE:
        if (!g.ui) DestroyWindow(w);
        return 0;
    case WM_DESTROY:
        HideTray();
        if (KillTimer(w, kTimerSave)) SaveSettings();
        FinishMove();
        if (KillTimer(w, kTimerApply) || std::exchange(g.again, false)) {   // un dernier réglage attendait
            Ensure();
            FinishMove();
        }
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProcW(w, m, wp, lp);
}

}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE, LPWSTR, int) {
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    g.instance = instance;
    const std::wstring first = __argc > 1 ? __wargv[1] : L"";
    if (first == L"--inject" && __argc > 3) return Inject(wcstoul(__wargv[2], nullptr, 10), __wargv[3]);

    if (first == L"--leave") {
        const HWND other = FindWindowW(tc::kMainClass, nullptr);
        if (!other) return 0;
        DWORD pid = 0, owner = 0;
        GetWindowThreadProcessId(other, &pid);
        const HANDLE process = OpenProcess(SYNCHRONIZE, FALSE, pid);
        for (HWND window = nullptr; (window = FindWindowExW(nullptr, window, kUiClass, nullptr)); ) {
            GetWindowThreadProcessId(window, &owner);
            if (owner == pid) { Ask(window, WM_CLOSE); break; }
        }
        PostMessageW(other, WM_CLOSE, 0, 0);
        const bool left = process && WaitForSingleObject(process, 5000) == WAIT_OBJECT_0;
        if (process) CloseHandle(process);
        return left ? 0 : 1;
    }

    UINT order = 0;
    WPARAM value = 0;
    const auto number = [](int i, int max) { return WPARAM(tc::Clamp(_wtoi(__wargv[i]), 0, max)); };
    if (first == L"--regler" && __argc > 5) {
        order = kMsgLook;
        value = max<WPARAM>(number(2, 255), 1) | number(3, 255) << 8 | number(4, 255) << 16 | number(5, 1) << 24;
    } else if (first == L"--profil" && __argc > 2) {
        order = WM_COMMAND;
        value = number(2, kMaxProfiles);
        value = value ? kIdProfile + value - 1 : kIdWindows;
    }

    const HANDLE single = CreateMutexW(nullptr, FALSE, L"Local\\" TC_NAME(L"Instance"));
    const bool running = GetLastError() == ERROR_ALREADY_EXISTS;
    if (running || first == L"--quit") {
        const HWND other = FindWindowW(tc::kMainClass, nullptr);
        if (first == L"--quit") {
            DWORD_PTR done = 0;
            if (other) SendMessageTimeoutW(other, kMsgQuit, 0, 0, SMTO_ABORTIFHUNG, 5000, &done);
            else if (const HWND host = FindHost(ShellProcess())) Ask(host, tc::kMsgSet, 0);
        } else if (order) {
            DWORD_PTR done = 0;
            return other && SendMessageTimeoutW(other, order, value, 0, SMTO_ABORTIFHUNG, 5000, &done) ? 0 : 1;
        } else if (other && first != L"--background") {
            DWORD pid = 0;
            GetWindowThreadProcessId(other, &pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(other, kMsgShowUi, 0, 0);
        }
        return 0;
    }

    LoadSettings();
    g.taskbarCreated = RegisterWindowMessageW(L"TaskbarCreated");
    WNDCLASSW wc{};
    wc.lpfnWndProc = MainProc;
    wc.hInstance = instance;
    wc.lpszClassName = tc::kMainClass;
    RegisterClassW(&wc);
    g.main = CreateWindowExW(WS_EX_TOOLWINDOW, tc::kMainClass, kName, WS_POPUP, 0, 0, 0, 0, nullptr, nullptr, instance, nullptr);
    // Menu sombre quand les applications le sont (fonction de Windows non documentée, utilisée par beaucoup de programmes)
    if (const HMODULE theme = LoadLibraryExW(L"uxtheme.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32))
        if (const auto prefer = reinterpret_cast<int(WINAPI*)(int)>(GetProcAddress(theme, MAKEINTRESOURCEA(135)))) prefer(1);
    ShowTray();
    if (order) PostMessageW(g.main, order, value, 0);
    if (order || first == L"--background") SetTimer(g.main, kTimerEnsure, 1500, nullptr);   // laisse la barre finir de se construire
    else ShowUi();

    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
        if (g.ui && IsDialogMessageW(g.ui, &msg)) continue;
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    CloseHandle(single);
    return 0;
}
