// Vérifie où les icônes du bureau sont remises quand la grille change (sans toucher au vrai bureau) : bureau.exe
#include <cstdio>
#include "../src/desktop.h"
static int g_fail = 0;
static void Check(const wchar_t* what, std::vector<POINT> const& got, std::vector<POINT> const& want) {
    const bool ok = desk::Same(got, want); wprintf(L"  [%s] %s", ok ? L"OK" : L"ECHEC", what); if (!ok) { g_fail++; wprintf(L"  ->"); for (auto p : got) wprintf(L" %ld,%ld", p.x, p.y); } wprintf(L"\n");
}
// Deux écrans, comme mesuré : 1920x1080 à gauche, 2560x1440 à droite ; pas de 94x85 (barre de 48), 94x82 (40), 94x84 (64)
static std::vector<RECT> Areas(int bar) { return { { 0, 0, 1920, 1080 - bar }, { 1920, 0, 4480, 1440 - bar } }; }
int wmain() {
    const POINT s48{ 94, 85 }, s40{ 94, 82 }, s64{ 94, 84 };
    const std::vector<POINT> at48{ { 1951, 2 }, { 4395, 87 }, { 1951, 512 }, { 4395, 257 }, { 313, 87 }, { 1723, 937 }, { 2985, 1277 } }, at40{ { 1951, 2 }, { 4395, 84 }, { 1951, 494 }, { 4395, 248 }, { 313, 84 }, { 1723, 904 }, { 2985, 1232 } }, at64{ { 1951, 2 }, { 4395, 86 }, { 1951, 506 }, { 4395, 254 }, { 313, 86 }, { 1723, 926 }, { 2985, 1262 } };
    Check(L"48 vers 40 : meme case", desk::Plan(at48, s48, s40, Areas(40), true), at40);
    Check(L"40 vers 48 : retour exact", desk::Plan(at40, s40, s48, Areas(48), true), at48);
    Check(L"48 vers 64 : meme case", desk::Plan(at48, s48, s64, Areas(64), true), at64);
    Check(L"rien ne change : rien ne bouge", desk::Plan(at48, s48, s48, Areas(48), true), at48);
    // La 17e ligne disparait : case libre la plus proche, jamais par-dessus une autre icone
    Check(L"derniere ligne supprimee : au-dessus, dans la meme colonne", desk::Plan({ { 1951, 1314 }, { 1951, 1232 } }, s40, s48, Areas(48), true), { { 1951, 2 + 14 * 85 }, { 1951, 2 + 15 * 85 } });
    std::vector<POINT> full, moved; for (int r = 0; r < 17; r++) full.push_back({ 1951, 2 + r * 82 }); for (int r = 0; r < 16; r++) moved.push_back({ 1951, 2 + r * 85 }); moved.push_back({ 2045, 2 + 15 * 85 });
    Check(L"colonne pleine : la colonne d'a cote", desk::Plan(full, s40, s48, Areas(48), true), moved);
    full.clear(); for (int c = 0; c < 27; c++) for (int r = 0; r < 17; r++) full.push_back({ 1951 + c * 94, 2 + r * 82 });
    Check(L"bureau plein : pas de blocage", { { LONG(desk::Plan(full, s40, s48, Areas(48), true).size()), 0 } }, { { 27 * 17, 0 } });
    Check(L"placement libre : au pixel pres", desk::Plan({ { 2222, 333 }, { 77, 555 } }, s48, s40, Areas(40), false), { { 2222, 333 }, { 77, 555 } });
    Check(L"placement libre : rien sous la barre", desk::Plan({ { 2222, 1350 } }, s40, s64, Areas(64), false), { { 2222, 1376 - 84 } });
    Check(L"ecran place plus haut que l'autre", desk::Plan({ { 31, 300 + 2 + 85 * 3 } }, s48, s40, { { 0, 300, 1920, 1340 } }, true), { { 31, 300 + 2 + 82 * 3 } });
    Check(L"aucune icone, aucun ecran", desk::Plan({}, s48, s40, {}, true), {});
    wprintf(g_fail ? L"\nRESULTAT bureau : %d echec(s)\n" : L"\nRESULTAT bureau : tout est bon\n", g_fail); return g_fail;
}
