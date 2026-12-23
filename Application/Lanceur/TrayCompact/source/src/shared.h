// Contrat partagé entre le programme (TrayCompact.exe) et la DLL chargée dans l'explorateur.
#pragma once
#include <windows.h>
#include <cwchar>

// La version « banc d'essai » vit à côté de la vraie sans jamais la toucher
#ifdef TC_BENCH
#define TC_NAME(x) L"TrayCompact." x L".Bench"
#else
#define TC_NAME(x) L"TrayCompact." x
#endif

namespace tc {

// Le nom change à chaque version. Une nouvelle DLL n'est chargée qu'au prochain démarrage de l'explorateur : on
// n'en branche jamais deux dans le même, le moteur de diagnostic XAML ne le supporte pas de façon fiable.
inline constexpr wchar_t kDllFile[] = L"TrayCompact-1.1.1.dll";
inline constexpr wchar_t kDllPrefix[] = L"TrayCompact-";

// {B7C0B0B4-5C1D-4B7E-9D0A-2E1F6C3A9D24}
inline constexpr CLSID kTapClsid = { 0xb7c0b0b4, 0x5c1d, 0x4b7e, { 0x9d, 0x0a, 0x2e, 0x1f, 0x6c, 0x3a, 0x9d, 0x24 } };

inline constexpr wchar_t kHostClass[] = TC_NAME(L"Host");   // fenêtre invisible créée par la DLL
inline constexpr wchar_t kMainClass[] = TC_NAME(L"Main");   // fenêtre invisible du programme

// Fenêtre d'une barre des tâches (une par écran)
inline bool IsBarWindow(HWND window) {
    wchar_t name[64];
    if (!GetClassNameW(window, name, 64)) return false;
#ifdef TC_BENCH
    return !wcsncmp(name, L"TrayBench", 9) && wcscmp(name, L"TrayBenchBusy");
#else
    return !wcscmp(name, L"Shell_TrayWnd") || !wcscmp(name, L"Shell_SecondaryTrayWnd");
#endif
}

// Réglages d'affichage, en pixels à 100 %
inline constexpr int kCellMin     = 18;   // case d'une icône de 16 px : l'icône plus son vide
inline constexpr int kCell2022    = 24;   // Windows 11 à sa sortie
inline constexpr int kCellWindows = 32;   // Windows 11 aujourd'hui
inline constexpr int kBarMin      = 32;   // en dessous, l'heure et la date ne tiennent plus sur deux lignes
inline constexpr int kBarWindows  = 48;
inline constexpr int kBarMax      = 64;   // Windows refuse au-delà de 72
inline constexpr int kIconMin     = 14;
inline constexpr int kIconWindows = 16;   // icônes du coin de droite ; celles des applications font 24
inline constexpr int kIconMax     = 32;
inline constexpr int kIconSame    = 20;   // point de départ de « tout à la même taille »

struct Look {
    int cell = kCellWindows;
    int bar = kBarWindows;
    int icon = kIconWindows;
    bool same = false;   // les icônes des applications prennent aussi la taille « icon »
    bool operator==(Look const&) const = default;
};
inline constexpr Look kWindows{};
inline constexpr Look k2022{ .cell = kCell2022 };

inline constexpr int Clamp(int v, int lo, int hi) { return v < lo ? lo : v > hi ? hi : v; }
inline constexpr Look Valid(Look l) {
    l.cell = Clamp(l.cell, kCellMin, kCellWindows);
    l.bar = Clamp(l.bar, kBarMin, kBarMax);
    l.icon = Clamp(l.icon, kIconMin, Clamp(l.bar - 12, kIconMin, kIconMax));   // une icône tient toujours dans la barre
    return l;
}
// Un réglage tient dans un seul nombre ; 0 = Windows d'origine
inline constexpr unsigned long long Pack(Look const& l) {
    return l == kWindows ? 0ull : unsigned(l.cell) | unsigned(l.bar) << 8 | unsigned(l.icon) << 16 | unsigned(l.same) << 24;
}
inline constexpr Look Unpack(unsigned long long v) {
    if (!v) return kWindows;
    if (v < 256) return Valid({ .cell = int(v) });   // une largeur de case seule, comme en 1.0.x
    return Valid({ int(v & 255), int(v >> 8 & 255), int(v >> 16 & 255), (v >> 24 & 1) != 0 });
}

// Messages acceptés par la DLL
inline constexpr UINT kMsgSet   = WM_APP + 1;   // wParam = Pack(réglages) ; 0 = remettre Windows d'origine et se mettre en sommeil
inline constexpr UINT kMsgQuery = WM_APP + 2;   // renvoie le nombre d'icônes ajustées, plus kRefused
inline constexpr int kRefused = 1 << 16;        // Windows remet sans arrêt sa hauteur de barre : on lui a laissé la sienne
// WM_APP + 3 : arrêt complet de la version 1.0.0, abandonné et à ne plus jamais envoyer (libérait le moteur hors du fil d'affichage)
//
// La fenêtre « Host » porte en titre l'affichage en cours : « TC2 case barre icône même ». D'autres programmes peuvent
// le lire pour s'y accorder (les batteries d'Opti Monor le font). Sans titre : version 1.0.x, qui ne règle que l'écart
// et attend dans kMsgSet la seule largeur d'une case.
inline constexpr wchar_t kTitleFormat[] = L"TC2 %d %d %d %d";
inline constexpr wchar_t kTitlePrefix[] = L"TC2 ";

}
