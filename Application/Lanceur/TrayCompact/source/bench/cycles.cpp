// Enchaîne sommeils, réveils, barres reconstruites et écrans ajoutés dans le même processus : cycles.exe <banc.exe> <TrayCompact.exe> <nombre> <pause en ms> [agite]
#include <windows.h>
#include <cstdio>
#include <string>
#include <random>
#include "../src/shared.h"
static HWND B; static DWORD P; static std::wstring g_exe; static HANDLE g_bench;
static bool Alive() { return WaitForSingleObject(g_bench, 0) == WAIT_TIMEOUT; }
static LRESULT S(HWND h, UINT m, WPARAM w = 0) { DWORD_PTR r = 0; if (!SendMessageTimeoutW(h, m, w, 0, SMTO_ABORTIFHUNG, 4000, &r)) return -1; return (LRESULT)r; }
static double Icons() { return S(B, WM_APP + 3, 0) / 10.0; }
static HWND Host() { HWND h = nullptr; while ((h = FindWindowExW(HWND_MESSAGE, h, tc::kHostClass, nullptr))) { DWORD p; GetWindowThreadProcessId(h, &p); if (p == P) return h; } return nullptr; }
static void Set(tc::Look look) { S(Host(), tc::kMsgSet, WPARAM(tc::Pack(look))); }
static DWORD Inject(int cell) {
    std::wstring c = L"\"" + g_exe + L"\" --inject " + std::to_wstring(P) + L" " + std::to_wstring(tc::Pack({ cell })); STARTUPINFOW si{ sizeof si }; PROCESS_INFORMATION pi{};
    if (!CreateProcessW(nullptr, c.data(), nullptr, nullptr, FALSE, CREATE_NO_WINDOW, nullptr, nullptr, &si, &pi)) return 98;
    WaitForSingleObject(pi.hProcess, 15000); DWORD code = 99; GetExitCodeProcess(pi.hProcess, &code); CloseHandle(pi.hProcess); CloseHandle(pi.hThread);
    for (int i = 0; i < 150 && !Host() && Alive(); i++) Sleep(10); return code;
}
int wmain(int n, wchar_t** a) {
    if (n < 5) return 2;
    g_exe = a[2]; const int cycles = _wtoi(a[3]), pause = _wtoi(a[4]); STARTUPINFOW si{ sizeof si }; PROCESS_INFORMATION pi{};
    const std::wstring cls = L"TrayBenchCycles" + std::to_wstring(GetCurrentProcessId()); std::wstring c = std::wstring(L"\"") + a[1] + L"\" " + cls + (n > 5 ? L" agite" : L"");
    if (!CreateProcessW(nullptr, c.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) return 9;
    g_bench = pi.hProcess; P = pi.dwProcessId; for (int i = 0; i < 300 && !(B = FindWindowW(cls.c_str(), nullptr)); i++) Sleep(20); Sleep(400);
    std::mt19937 r(GetCurrentProcessId()); int bad = 0, searches = 0; const wchar_t* phase = L"branchement";
    auto dead = [&](int k) { DWORD code = 0; WaitForSingleObject(pi.hProcess, 500); GetExitCodeProcess(pi.hProcess, &code); wprintf(L"  [ECHEC] banc arrete au cycle %d, pendant : %s, code 0x%08lX\n", k, phase, code); return 1; };
    auto wait = [&](auto&& ok) { for (int i = 0; i < 500 && Alive(); i++, Sleep(10)) if (ok()) return true; return false; };
    const DWORD code = Inject(24); if (!Alive()) return dead(0); if (code || !Host()) { wprintf(L"  [ECHEC] injection code=%lu\n", code); TerminateProcess(pi.hProcess, 0); return 1; }
    for (int k = 1; k <= cycles; k++) {
        phase = L"utilisation"; for (int i = 0, m = r() % 30; i < m && Alive(); i++) { const int o = r() % 7; if (o < 3) S(B, WM_APP + 1); else if (o < 6) S(B, WM_APP + 2); else Set({ int(18 + r() % 15), int(32 + r() % 33), int(14 + r() % 19), r() % 2 != 0 }); }
        if (!Alive()) return dead(k);
        phase = L"sommeil"; Set(tc::kWindows); for (int i = 0; i < 3; i++) S(B, WM_NULL);
        if (fabs(Icons() - 32.0 * S(B, WM_APP + 6)) > 1) { wprintf(L"  [ECHEC] cycle %d : sommeil, largeur %g pour %lld icones\n", k, Icons(), (long long)S(B, WM_APP + 6)); bad++; }
        phase = L"barre reconstruite"; const bool rebuilt = r() % 2; if (rebuilt) S(B, WM_APP + 4); const bool second = r() % 2; S(B, WM_APP + 10, second); searches += rebuilt || second; Sleep(r() % (pause + 1)); if (!Alive()) return dead(k);
        phase = L"reveil"; Set({ 24 });
        if (!wait([&] { return fabs(Icons() - 24.0 * S(B, WM_APP + 6)) < 1 && (!second || S(B, WM_APP + 11) == 780); })) { if (!Alive()) return dead(k); wprintf(L"  [ECHEC] cycle %d : reveil, largeur %g pour %lld icones, second ecran %lld\n", k, Icons(), (long long)S(B, WM_APP + 6), (long long)S(B, WM_APP + 11)); if (++bad > 3) break; }
    }
    phase = L"fin"; Sleep(300); if (!Alive()) return dead(cycles); const LRESULT wrong = S(B, WM_APP + 7); if (wrong) { wprintf(L"  [ECHEC] %lld composants detruits sur le mauvais fil\n", (long long)wrong); bad++; }
    TerminateProcess(pi.hProcess, 0); wprintf(bad ? L"RESULTAT cycles : %d echec(s)\n" : L"RESULTAT cycles : tout est bon (%d cycles, %d recherches)\n", bad ? bad : cycles, searches); return bad;
}
