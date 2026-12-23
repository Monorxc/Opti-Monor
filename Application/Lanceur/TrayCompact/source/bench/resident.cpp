// Vérifie le programme résident sur le banc : resident.exe <banc.exe> <TrayCompact.exe (banc)>
#include <windows.h>
#include <cstdio>
#include <string>
#include "../src/shared.h"
static int g_fail = 0; static std::wstring g_bench, g_exe; static PROCESS_INFORMATION g_shell{}, g_app{}; static UINT g_created;
static void Check(const wchar_t* what, bool ok) { wprintf(L"  [%s] %s\n", ok ? L"OK" : L"ECHEC", what); if (!ok) g_fail++; }
static PROCESS_INFORMATION Run(std::wstring c) { STARTUPINFOW si{ sizeof si }; PROCESS_INFORMATION pi{}; CreateProcessW(nullptr, c.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi); return pi; }
static HWND Bench() { HWND h = nullptr; while ((h = FindWindowExW(nullptr, h, L"TrayBenchShell", nullptr))) { DWORD p; GetWindowThreadProcessId(h, &p); if (p == g_shell.dwProcessId) return h; } return nullptr; }
static double Icons() { DWORD_PTR r = 0; SendMessageTimeoutW(Bench(), WM_APP + 3, 0, 0, SMTO_ABORTIFHUNG, 2000, &r); return r / 10.0; }
static bool WaitIcons(double w, int ms) { for (int t = 0; t < ms; t += 50, Sleep(50)) if (fabs(Icons() - w) < 1) return true; return false; }
static HWND App() { return FindWindowW(tc::kMainClass, nullptr); }
static void StartShell() { g_shell = Run(L"\"" + g_bench + L"\" TrayBenchShell"); for (int i = 0; i < 200 && !Bench(); i++) Sleep(20); Sleep(250); if (App()) PostMessageW(App(), g_created, 0, 0); }   // comme Windows : annonce la nouvelle barre
static void KillShell() { TerminateProcess(g_shell.hProcess, 1); WaitForSingleObject(g_shell.hProcess, 3000); }
int wmain(int, wchar_t** a) {
    g_bench = a[1]; g_exe = a[2]; g_created = RegisterWindowMessageW(L"TaskbarCreated");
    std::wstring ini = g_exe.substr(0, g_exe.find_last_of(L"\\/") + 1) + L"TrayCompact.ini"; DeleteFileW(ini.c_str());
    auto cell = [&] { return GetPrivateProfileIntW(L"TrayCompact", L"Ecart", 24, ini.c_str()); };
    StartShell(); { const DWORD t = GetTickCount(); const double first = Icons(); const bool ok = WaitIcons(384, 4000); wprintf(L"  banc pret : %g px a la premiere lecture, 384 px apres %lu ms de plus\n", first, GetTickCount() - t); Check(L"depart : 384 px (Windows d'origine)", ok); }
    g_app = Run(L"\"" + g_exe + L"\" --background"); Check(L"lancement en arriere-plan : resserre tout seul", WaitIcons(288, 9000));
    PROCESS_INFORMATION second = Run(L"\"" + g_exe + L"\" --background"); Check(L"second lancement : ne fait pas doublon", WaitForSingleObject(second.hProcess, 3000) == WAIT_OBJECT_0);
    Sleep(2900); KillShell(); StartShell(); Check(L"explorateur redemarre : resserre de nouveau", WaitIcons(288, 9000));
    KillShell(); StartShell(); bool once = WaitIcons(288, 9000); Check(L"1 arret juste apres activation : on reessaie", once);
    KillShell(); HWND box = nullptr; for (int i = 0; i < 100 && !box; i++, Sleep(50)) { HWND h = nullptr; while ((h = FindWindowExW(nullptr, h, L"#32770", L"TrayCompact"))) { DWORD p; GetWindowThreadProcessId(h, &p); if (p == g_app.dwProcessId) box = h; } }
    Check(L"2 arrets de suite : l'utilisateur est prevenu", box != nullptr); if (box) SendMessageW(box, WM_CLOSE, 0, 0);
    StartShell(); Sleep(3200); Check(L"2 arrets de suite : desactive, la barre reste d'origine", fabs(Icons() - 384) < 1); Check(L"2 arrets de suite : memorise", cell() == 32);
    WritePrivateProfileStringW(L"TrayCompact", L"Ecart", L"24", ini.c_str()); { auto q = Run(L"\"" + g_exe + L"\" --quit"); WaitForSingleObject(q.hProcess, 5000); } Check(L"--quit : le programme s'arrete", WaitForSingleObject(g_app.hProcess, 3000) == WAIT_OBJECT_0);
    g_app = Run(L"\"" + g_exe + L"\" --background"); Check(L"relance : resserre", WaitIcons(288, 9000));
    { wchar_t t[64]{}; HWND h = nullptr; while ((h = FindWindowExW(HWND_MESSAGE, h, tc::kHostClass, nullptr))) { DWORD p; GetWindowThreadProcessId(h, &p); if (p == g_shell.dwProcessId) break; } for (int i = 0; i < 40; i++, Sleep(50)) { GetWindowTextW(h, t, 64); if (!wcscmp(t, L"TC2 24 48 16 0")) break; }
      wprintf(L"  annonce : %s\n", t); Check(L"ancien fichier de reglages : seule l'ecart change, barre a 48 et icones a 16", !wcscmp(t, L"TC2 24 48 16 0")); }
    { auto q = Run(L"\"" + g_exe + L"\" --quit"); WaitForSingleObject(q.hProcess, 5000); } Check(L"--quit : affichage d'origine retabli", WaitIcons(384, 2000) && WaitForSingleObject(g_app.hProcess, 3000) == WAIT_OBJECT_0);
    g_app = Run(L"\"" + g_exe + L"\" --background"); Check(L"relance dans le meme explorateur : se reveille sans rebrancher", WaitIcons(288, 5000));
    { auto q = Run(L"\"" + g_exe + L"\" --leave"); WaitForSingleObject(q.hProcess, 6000); } Check(L"--leave : le programme s'arrete", WaitForSingleObject(g_app.hProcess, 1000) == WAIT_OBJECT_0); Check(L"--leave : l'affichage reste resserre", fabs(Icons() - 288) < 1);
    KillShell(); wprintf(g_fail ? L"\nRESULTAT resident : %d echec(s)\n" : L"\nRESULTAT resident : tout est bon\n", g_fail); return g_fail;
}
