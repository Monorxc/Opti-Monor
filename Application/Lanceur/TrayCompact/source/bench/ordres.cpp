// Vérifie --regler et --profil sur le banc : ordres.exe <banc.exe> <TrayCompact.exe (banc)>
#include <windows.h>
#include <cstdio>
#include <string>
#include "../src/shared.h"
static int g_fail = 0;
static std::wstring g_exe, g_ini;
static PROCESS_INFORMATION g_shell{};
static void Check(const wchar_t* what, bool ok) { wprintf(L"  [%s] %s\n", ok ? L"OK" : L"ECHEC", what); if (!ok) g_fail++; }
static PROCESS_INFORMATION Run(std::wstring c) { STARTUPINFOW si{ sizeof si }; PROCESS_INFORMATION pi{}; CreateProcessW(nullptr, c.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi); return pi; }
static PROCESS_INFORMATION App(const wchar_t* arguments) { return Run(L"\"" + g_exe + L"\" " + arguments); }
static bool Done(PROCESS_INFORMATION const& p, DWORD wanted = 0) { DWORD code = 99; return WaitForSingleObject(p.hProcess, 6000) == WAIT_OBJECT_0 && GetExitCodeProcess(p.hProcess, &code) && code == wanted; }
static std::wstring Title() {
    for (HWND h = nullptr; (h = FindWindowExW(HWND_MESSAGE, h, tc::kHostClass, nullptr)); ) {
        DWORD p; GetWindowThreadProcessId(h, &p);
        wchar_t t[64]{};
        if (p == g_shell.dwProcessId) { GetWindowTextW(h, t, 64); return t; }
    }
    return L"";
}
static bool Shows(const wchar_t* wanted, int ms = 9000) { for (int t = 0; t < ms; t += 50, Sleep(50)) if (Title() == wanted) return true; wprintf(L"     affiche : %s, attendu : %s\n", Title().c_str(), wanted); return false; }
static int Saved(const wchar_t* section, const wchar_t* key) { return GetPrivateProfileIntW(section, key, -1, g_ini.c_str()); }
static int Windows() { int n = 0; for (HWND h = nullptr; (h = FindWindowExW(nullptr, h, L"TrayCompact.Settings", nullptr)); ) { DWORD p; GetWindowThreadProcessId(h, &p); wchar_t path[1024]{}; DWORD size = 1024;
    if (const HANDLE q = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, p)) { QueryFullProcessImageNameW(q, 0, path, &size); CloseHandle(q); } n += !_wcsicmp(path, g_exe.c_str()); } return n; }

int wmain(int, wchar_t** a) {
    wchar_t full[1024]; GetFullPathNameW(a[2], 1024, full, nullptr); g_exe = full;
    g_ini = g_exe.substr(0, g_exe.find_last_of(L"\\/") + 1) + L"TrayCompact.ini"; DeleteFileW(g_ini.c_str());
    g_shell = Run(L"\"" + std::wstring(a[1]) + L"\" TrayBenchShell");
    for (int i = 0; i < 200 && !FindWindowW(L"TrayBenchShell", nullptr); i++) Sleep(20);
    Sleep(600);
    const auto app = App(L"--regler 26 40 18 0");
    Check(L"--regler sans rien d'ouvert : demarre et applique", Shows(L"TC2 26 40 18 0"));
    Check(L"... et reste ouvert", WaitForSingleObject(app.hProcess, 0) == WAIT_TIMEOUT);
    Check(L"--regler pendant qu'il tourne : applique", Done(App(L"--regler 22 56 20 0")) && Shows(L"TC2 22 56 20 0"));
    Sleep(700);
    Check(L"garde dans le reglage et dans le profil utilise", Saved(L"TrayCompact", L"Barre") == 56 && Saved(L"Profil 1", L"Barre") == 56 && Saved(L"Profil 1", L"Icones") == 20 && Saved(L"Profil 2", L"Barre") == 48);
    Check(L"icones plus grandes que la barre : limitees", Done(App(L"--regler 32 32 32 0")) && Shows(L"TC2 32 32 20 0"));
    Sleep(700);
    Check(L"... mais la taille demandee est retenue", Saved(L"TrayCompact", L"Icones") == 32);
    Check(L"tout a la meme taille", Done(App(L"--regler 24 48 22 1")) && Shows(L"TC2 24 48 22 1"));
    Sleep(700);
    Check(L"... retenue a part", Saved(L"TrayCompact", L"IconesEgales") == 22 && Saved(L"TrayCompact", L"Icones") == 32);
    Check(L"valeurs folles : ramenees dans les limites", Done(App(L"--regler 999 -5 abc 7")) && Shows(L"TC2 32 32 14 1"));
    Check(L"--profil 2 : 2022", Done(App(L"--profil 2")) && Shows(L"TC2 24 48 16 0"));
    Sleep(700);
    Check(L"... profil 1 pas change", Saved(L"TrayCompact", L"Profil") == 2 && Saved(L"Profil 1", L"Barre") == 32);
    Check(L"--profil 0 : Windows d'origine", Done(App(L"--profil 0")) && Shows(L"TC2 32 48 16 0"));
    Sleep(700);
    Check(L"... sans profil", Saved(L"TrayCompact", L"Profil") == 0 && Saved(L"Profil 2", L"Ecart") == 24);
    Check(L"--profil 6 qui n'existe pas : rien ne change", Done(App(L"--profil 6")) && Shows(L"TC2 32 48 16 0", 500));
    Check(L"aucune fenetre de reglage ouverte", Windows() == 0);
    Check(L"--quit", Done(App(L"--quit")) && WaitForSingleObject(app.hProcess, 3000) == WAIT_OBJECT_0);
    const auto again = App(L"--profil 3");
    Check(L"--profil sans rien d'ouvert : demarre et applique", Shows(L"TC2 24 40 16 0"));
    Check(L"--leave", Done(App(L"--leave")) && WaitForSingleObject(again.hProcess, 3000) == WAIT_OBJECT_0 && Shows(L"TC2 24 40 16 0", 300));
    TerminateProcess(g_shell.hProcess, 1); DeleteFileW(g_ini.c_str());
    wprintf(g_fail ? L"\nRESULTAT ordres : %d echec(s)\n" : L"\nRESULTAT ordres : tout est bon\n", g_fail);
    return g_fail;
}
