// Vérifications automatiques sur le banc : test.exe <banc.exe> <TrayCompact.exe>
#include <windows.h>
#include <cstdio>
#include <string>
#include <random>
#include "../src/shared.h"
static int g_fail = 0; static HWND B; static DWORD P; static std::wstring g_exe;
static const wchar_t* Z[] = { L"icones", L"micro", L"langue", L"reseau+son", L"heure", L"bureau", L"TOTAL", L"menu masque" };
static LRESULT S(HWND h, UINT m, WPARAM w = 0) { DWORD_PTR r = 0; if (!SendMessageTimeoutW(h, m, w, 0, SMTO_ABORTIFHUNG, 4000, &r)) { wprintf(L"  !! pas de reponse (%lu)\n", GetLastError()); g_fail++; return -1; } return (LRESULT)r; }
static double W(int z) { return S(B, WM_APP + 3, z) / 10.0; }
static HWND Host() { HWND h = nullptr; while ((h = FindWindowExW(HWND_MESSAGE, h, tc::kHostClass, nullptr))) { DWORD p; GetWindowThreadProcessId(h, &p); if (p == P) return h; } return nullptr; }
static LRESULT Set(tc::Look look) { return S(Host(), tc::kMsgSet, WPARAM(tc::Pack(look))); }
static double M(int what) { return S(B, WM_APP + 20, what) / 10.0; }
static void Check(const wchar_t* what, bool ok) { wprintf(L"  [%s] %s\n", ok ? L"OK" : L"ECHEC", what); if (!ok) g_fail++; }
static void Settle() { for (int i = 0; i < 3; i++) { S(B, WM_NULL); Sleep(15); } }
static bool Widths(const wchar_t* what, std::initializer_list<double> want) {
    Settle(); bool ok = true; int z = 0; std::wstring got; for (double w : want) { double g = W(z); if (w >= 0 && fabs(g - w) > 1.05) ok = false; wchar_t b[64]; swprintf_s(b, L"%s=%g ", Z[z], g); got += b; z++; }
    Check((std::wstring(what) + L"  ->  " + got).c_str(), ok); return ok;
}
static bool Wait(const wchar_t* what, auto&& ok, int ms = 4000) { const DWORD t = GetTickCount(); while (GetTickCount() - t < DWORD(ms)) { if (ok()) { wchar_t b[200]; swprintf_s(b, L"%s (%lu ms)", what, GetTickCount() - t); Check(b, true); return true; } Sleep(20); } Check(what, false); return false; }
static LRESULT Alive() { return S(B, WM_APP + 7, 1); }
static DWORD InjectCode(int cell) {
    std::wstring c = L"\"" + g_exe + L"\" --inject " + std::to_wstring(P) + L" " + std::to_wstring(tc::Pack({ cell })); STARTUPINFOW si{ sizeof si }; PROCESS_INFORMATION pi{};
    if (!CreateProcessW(nullptr, c.data(), nullptr, nullptr, FALSE, CREATE_NO_WINDOW, nullptr, nullptr, &si, &pi)) return 98;
    WaitForSingleObject(pi.hProcess, 15000); DWORD code = 99; GetExitCodeProcess(pi.hProcess, &code); CloseHandle(pi.hProcess); CloseHandle(pi.hThread); return code;
}
static bool Inject(int cell) {
    const DWORD code = InjectCode(cell);
    for (int i = 0; i < 100 && !Host(); i++) Sleep(20); wprintf(L"  injection : code=%lu hote=%s\n", code, Host() ? L"oui" : L"non"); return code == 0 && Host();
}
// Hauteur de la fenêtre, des deux zones et du contenu, puis icônes d'applications et symboles
static bool Bar(const wchar_t* what, double bar, double app, double glyph) {
    Settle(); wchar_t b[300]; const double w = M(100), t = M(0), k = M(1), c = M(2), z = M(5), a1 = M(3), a2 = M(8), an = M(4), g = M(6);
    swprintf_s(b, L"%s  ->  fenetre=%g zones=%g/%g/%g contenu=%g applis=%g/%g/%g symbole=%g", what, w, t, k, z, c, a1, a2, an, g);
    const bool ok = w == bar && t == bar && k == bar && z == bar && c == bar && fabs(a1 - app) < .6 && fabs(a2 - app) < .6 && fabs(an - app) < .6 && g == glyph; Check(b, ok); return ok;
}
static void Heights(const wchar_t* layout) {
    wprintf(L"  -- hauteur, contenu %s\n", layout);
    Bar(L"depart", 48, 24, 16);
    Set({ 24, 40, 16, false }); Bar(L"barre a 40", 40, 20, 16);
    Set({ 24, 32, 16, false }); Bar(L"barre a 32", 32, 16, 16);
    Set({ 24, 64, 16, false }); Bar(L"barre a 64", 64, 32, 16);
    Set({ 24, 56, 20, true }); Bar(L"barre a 56, tout a 20", 56, 20, 20);
    Widths(L"icones a 20, ecart 24 : cases de 28", { 336, 28, 29.5, 56, 74, 4, 527.5, 40 });
    Set({ 24, 36, 20, true }); Bar(L"barre a 36, tout a 20", 36, 20, 20);
    Check(L"application ouverte : icone a 20 avant le premier dessin", S(B, WM_APP + 21) == 200);
    Check(L"une fermee, une ouverte : pareil", S(B, WM_APP + 22) == 200);
    S(B, WM_APP + 23); Bar(L"Windows remet ses tailles : les notres reviennent", 36, 20, 20);
    S(B, WM_APP + 10, 1); Wait(L"second ecran : sa barre aussi", [] { return M(101) == 36; }); S(B, WM_APP + 10, 0);
    S(B, WM_APP + 4); Wait(L"barre reconstruite : hauteur retrouvee", [] { return M(100) == 36 && M(3) == 20; });
    Set({ 32, 48, 20, false }); Bar(L"seulement les icones du coin a 20", 48, 24, 20); Widths(L"ecart de Windows, icones a 20", { 432, 36, 44, 64, 78, 12, 666, 40 });
    Set({ 24, 32, 32, true }); Bar(L"icone trop grande pour la barre : limitee a 20", 32, 20, 20);
    Set(tc::kWindows); Bar(L"desactive depuis 32", 48, 24, 16); Sleep(1200); Bar(L"  et une seconde plus tard", 48, 24, 16); Check(L"  plus rien d'impose au contenu", M(7) == 0);
    Set({ 24, 64, 16, false }); Bar(L"barre a 64", 64, 32, 16); Set(tc::kWindows); Bar(L"desactive depuis 64", 48, 24, 16); Sleep(1200); Bar(L"  et une seconde plus tard", 48, 24, 16); Check(L"  plus rien d'impose au contenu", M(7) == 0);
}
int wmain(int, wchar_t** a) {
    g_exe = a[2]; STARTUPINFOW si{ sizeof si }; PROCESS_INFORMATION pi{}; std::wstring c = a[1];
    if (!CreateProcessW(nullptr, c.data(), nullptr, nullptr, FALSE, 0, nullptr, nullptr, &si, &pi)) return 9;
    P = pi.dwProcessId; for (int i = 0; i < 200 && !(B = FindWindowW(L"TrayBench", nullptr)); i++) Sleep(20); Sleep(400);
    auto alive = [&] { return WaitForSingleObject(pi.hProcess, 0) == WAIT_TIMEOUT; };
    Widths(L"depart = Windows d'origine", { 384, 32, 44, 56, 78, 12, 606, 40 });
    const double lang = W(2); const LRESULT atStart = Alive();
    Check(L"injection a 24 px", Inject(24)); 
    Widths(L"24 px (2022)", { 288, 24, 29.5, 48, 74, 4, 467.5, 40 });
    S(B, WM_APP + 1); Settle(); Check(L"nouvelle icone : prend 24 px toute seule", fabs(W(0) - 13 * 24) < 1);
    S(B, WM_APP + 2); Settle(); Check(L"icone fermee", fabs(W(0) - 12 * 24) < 1);
    Set({ 20 }); Widths(L"20 px (plus serre)", { 240, 20, 25.5, 40, 74, 4, 403.5, 40 });
    Set({ 28 }); Widths(L"28 px (intermediaire)", { 336, 28, 33.5, 52, 76, 8, 533.5, 40 });
    S(B, WM_APP + 5, 1); Settle(); double wide = W(2); S(B, WM_APP + 5, 0); Settle(); Check(L"texte de langue plus long : la case s'elargit", wide > W(2) + 10);
    Set({ 24 }); S(B, WM_APP + 4); Wait(L"barre reconstruite par Windows : retrouvee", [] { return fabs(W(6) - 467.5) < 1.1; }); Widths(L"barre reconstruite : tout est a 24", { 288, 24, 29.5, 48, 74, 4, 467.5, 40 });
    Check(L"icone ajoutee : deja a 24 px avant le premier dessin", fabs(S(B, WM_APP + 12) / 10.0 - 288) < 1);
    S(B, WM_APP + 10, 1); Wait(L"second ecran branche : sa barre est resserree", [] { return S(B, WM_APP + 11) == 780; });
    S(B, WM_APP + 10, 0); S(B, WM_APP + 10, 1); Wait(L"second ecran debranche puis rebranche", [] { return S(B, WM_APP + 11) == 780; });
    Set(tc::kWindows); Settle(); Check(L"desactive : le second ecran aussi", S(B, WM_APP + 11) == 900); S(B, WM_APP + 10, 0);
    S(B, WM_APP + 4); Sleep(500); Check(L"en sommeil : une barre reconstruite reste d'origine", fabs(W(6) - 606) < 1.1); Set({ 24 }); Widths(L"reveil : tout est a 24", { 288, 24, 29.5, 48, 74, 4, 467.5, 40 });
    Set(tc::kWindows); Widths(L"desactive = identique au depart", { 384, 32, lang, 56, 78, 12, 606, 40 });
    Set(tc::kWindows); Settle(); Heights(L"qui suit ses zones");
    S(B, WM_APP + 25, 1); S(B, WM_APP + 4); Sleep(400); Heights(L"etire a la fenetre"); S(B, WM_APP + 25, 0);
    for (int kind = 1; kind <= 2; kind++) {   // Windows réécrit 48 : pendant la mise en page, ou un instant après comme la vraie barre
        wprintf(L"  -- Windows remet 48 %s\n", kind == 1 ? L"pendant la mise en page" : L"juste apres chaque changement");
        S(B, WM_APP + 24, kind); S(B, WM_APP + 4); Sleep(500); S(B, WM_APP + 10, 1); Sleep(400);
        for (int h : { 40, 32, 64, 56 }) { S(B, WM_APP + 26, 1); Set({ 24, h, 16, false }); Sleep(400); const auto n = S(B, WM_APP + 26); wchar_t b[120]; swprintf_s(b, L"barre a %d : tenue, sans va-et-vient (%lld changements pour deux barres)", h, (long long)n); Check(b, n == 2 && M(101) == h); Bar(L"  tout suit", h, h / 2, 16); }
        Check(L"  rien a signaler", !(S(Host(), tc::kMsgQuery) & tc::kRefused));
        Set(tc::kWindows); Sleep(1300); Bar(L"desactive", 48, 24, 16); S(B, WM_APP + 10, 0); S(B, WM_APP + 24, 0);
    }
    S(B, WM_APP + 24, 3); Set({ 24, 40, 16, false }); Sleep(4000); { const DWORD t = GetTickCount(); S(B, WM_NULL); S(B, WM_NULL); Check(L"Windows remet 48 sans arret : on renonce, la barre repond", GetTickCount() - t < 200 && M(0) == 48 && M(100) == 48); Check(L"  et le programme le sait", S(Host(), tc::kMsgQuery) & tc::kRefused); } S(B, WM_APP + 24, 0); Set(tc::kWindows);
    S(B, WM_APP + 4); Set({ 24 }); Wait(L"retour a 24", [] { return fabs(W(6) - 467.5) < 1.1; });
    Set({ 24 }); Check(L"nombre d'icones ajustees = 12", S(Host(), tc::kMsgQuery) == 12);
    { std::mt19937 r(7); DWORD t = GetTickCount(); int ops = 0; while (GetTickCount() - t < 6000) { int k = r() % 12; if (k < 5) S(B, WM_APP + 1); else if (k < 10) S(B, WM_APP + 2); else if (k == 10) Set({ int(18 + r() % 15), int(32 + r() % 33), int(14 + r() % 19), r() % 2 != 0 }); else { S(B, WM_APP + 4); if (r() % 6 == 0) S(B, WM_APP + 10, r() % 2); } ops++; if (!alive()) break; }
      wprintf(L"  usure : %d operations aleatoires en 6 s\n", ops); Check(L"toujours en vie apres usure", alive()); }
    S(B, WM_APP + 10, 0); S(B, WM_APP + 4); Set({ 24 }); Wait(L"barre retrouvee apres usure", [] { return fabs(W(6) - 467.5) < 1.1; }); Settle(); wprintf(L"  composants d'affichage en memoire : %lld au depart, %lld apres usure\n", (long long)atStart, (long long)Alive()); Check(L"aucun composant retenu en memoire", Alive() <= atStart); Widths(L"resultat correct apres usure", { 288, 24, 29.5, 48, 74, 4, 467.5, 40 });
    Set(tc::kWindows); Widths(L"arret : tout est revenu", { 384, 32, lang, 56, 78, 12, 606, 40 });
    S(B, WM_APP + 1); Settle(); Check(L"arret : une nouvelle icone garde 32 px", fabs(W(0) - 13 * 32) < 1);
    Check(L"second branchement dans le meme processus : refuse", InjectCode(24) == 5); Settle(); Check(L"second branchement refuse : rien n'a bouge", fabs(W(0) - 13 * 32) < 1);
    Set({ 24 }); Settle(); Check(L"reactivation sans rebrancher", fabs(W(0) - 13 * 24) < 1);
    Check(L"banc toujours en vie", alive()); TerminateProcess(pi.hProcess, 0);
    wprintf(g_fail ? L"\nRESULTAT : %d echec(s)\n" : L"\nRESULTAT : tout est bon\n", g_fail); return g_fail;
}
