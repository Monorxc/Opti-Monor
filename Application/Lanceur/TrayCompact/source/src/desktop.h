// Garde les icônes du bureau dans leur case quand la hauteur de la barre des tâches change.
//
// Windows retient une disposition par taille de grille (« 27x16 », « 27x17 »...). Une barre plus basse laisse la place d'une
// ligne de plus : il ressort alors la disposition retenue pour cette grille-là, parfois très ancienne, et tout le bureau bouge.
#pragma once
#include <windows.h>
#include <exdisp.h>
#include <shlobj.h>
#include <servprov.h>
#include <algorithm>
#include <cmath>
#include <set>
#include <vector>

namespace desk {

inline bool Same(std::vector<POINT> const& a, std::vector<POINT> const& b) {
    return std::equal(a.begin(), a.end(), b.begin(), b.end(), [](POINT const& p, POINT const& q) { return p.x == q.x && p.y == q.y; });
}

// Où mettre les icônes sur la nouvelle grille. areas : la place libre de chaque écran, dans le repère du bureau.
inline std::vector<POINT> Plan(std::vector<POINT> const& icons, POINT before, POINT now, std::vector<RECT> const& areas, bool grid) {
    auto out = icons;
    if (areas.empty() || before.x <= 0 || before.y <= 0 || now.x <= 0 || now.y <= 0) return out;
    struct Cell { size_t area; int col, row, dx, dy; };
    std::vector<Cell> cells;
    std::set<std::pair<size_t, std::pair<int, int>>> taken;
    const auto fits = [&](RECT const& r) { return POINT{ (std::max)(1L, (r.right - r.left) / now.x), (std::max)(1L, (r.bottom - r.top) / now.y) }; };
    for (size_t i = 0; i < icons.size(); ++i) {
        const POINT middle{ icons[i].x + before.x / 4, icons[i].y + before.y / 4 };
        size_t area = 0;
        long long best = -1;
        for (size_t a = 0; a < areas.size(); ++a) {
            const long long dx = middle.x - std::clamp(middle.x, areas[a].left, areas[a].right - 1), dy = middle.y - std::clamp(middle.y, areas[a].top, areas[a].bottom - 1);
            if (const auto gap = dx * dx + dy * dy; best < 0 || gap < best) { best = gap; area = a; }
        }
        const auto& r = areas[area];
        if (!grid) {   // placement libre : rien ne bouge, sauf ce qui passerait sous la barre
            out[i].y = (std::min)(icons[i].y, (std::max)(r.top, r.bottom - now.y));
            cells.push_back({});
            continue;
        }
        // Une icône commence dans le premier quart de sa case en hauteur, avant sa moitié en largeur
        Cell c{ area, int(std::floor((icons[i].x - r.left) / double(before.x) + 0.25)), int(std::floor((icons[i].y - r.top) / double(before.y) + 0.25)) };
        c.dx = icons[i].x - r.left - c.col * before.x;
        c.dy = icons[i].y - r.top - c.row * before.y;
        cells.push_back(c);
        const auto room = fits(r);
        if (c.col < room.x && c.row < room.y) taken.insert({ area, { c.col, c.row } });
    }
    if (!grid) return out;
    for (size_t i = 0; i < icons.size(); ++i) {
        auto& c = cells[i];
        const auto& r = areas[c.area];
        const auto room = fits(r);
        if (c.col >= room.x || c.row >= room.y) {   // sa case n'existe plus : la case libre la plus proche, en bas de colonne
            const int from = std::clamp(c.col, 0, int(room.x) - 1);
            bool found = false;
            for (int gap = 0; gap < room.x && !found; ++gap)
                for (const int col : { from + gap, from - gap })
                    for (int row = room.y - 1; row >= 0 && !found && col >= 0 && col < room.x; --row)
                        if (taken.insert({ c.area, { col, row } }).second) { c.col = col; c.row = row; found = true; }
            if (!found) { c.col = from; c.row = std::clamp(c.row, 0, int(room.y) - 1); }
        }
        out[i] = { r.left + c.col * now.x + c.dx, r.top + c.row * now.y + c.dy };
    }
    return out;
}

template <class T> struct Ref {
    T* p = nullptr;
    Ref() = default;
    Ref(Ref const&) = delete;
    ~Ref() { if (p) p->Release(); }
    T* operator->() const { return p; }
    void** out() { return reinterpret_cast<void**>(&p); }
};

// Le bureau de l'explorateur, par ses interfaces publiques. À utiliser depuis un fil à part : l'explorateur peut tarder à répondre.
class Desktop {
    Ref<IFolderView2> view;
    HWND window = nullptr;
    std::vector<LPITEMIDLIST> items;
    std::vector<POINT> before;
    POINT step{};
    bool grid = false;

    bool Positions(std::vector<POINT>& out) const {
        out.resize(items.size());
        for (size_t i = 0; i < items.size(); ++i) if (FAILED(view->GetItemPosition(items[i], &out[i]))) return false;
        return true;
    }
    std::vector<RECT> Areas() const {
        std::vector<RECT> areas;
        EnumDisplayMonitors(nullptr, nullptr, [](HMONITOR m, HDC, LPRECT, LPARAM list) -> BOOL {
            MONITORINFO info{ sizeof info };
            if (GetMonitorInfoW(m, &info)) reinterpret_cast<std::vector<RECT>*>(list)->push_back(info.rcWork);
            return TRUE;
        }, LPARAM(&areas));
        RECT origin{};
        GetWindowRect(window, &origin);
        for (auto& r : areas) OffsetRect(&r, -origin.left, -origin.top);
        return areas;
    }

public:
    ~Desktop() { for (auto item : items) CoTaskMemFree(item); }

    // Retient la place de chaque icône. Faux s'il n'y a rien à garder (rangement automatique, bureau vide ou introuvable).
    bool Remember() {
        Ref<IShellWindows> windows;
        Ref<IDispatch> dispatch;
        Ref<IServiceProvider> services;
        Ref<IShellBrowser> browser;
        Ref<IShellView> shown;
        VARIANT place{}, none{};
        place.vt = VT_I4;
        place.lVal = CSIDL_DESKTOP;
        long handle = 0;
        if (FAILED(CoCreateInstance(CLSID_ShellWindows, nullptr, CLSCTX_ALL, IID_IShellWindows, windows.out()))) return false;
        if (windows->FindWindowSW(&place, &none, SWC_DESKTOP, &handle, SWFO_NEEDDISPATCH, &dispatch.p) != S_OK || !dispatch.p) return false;
        if (FAILED(dispatch->QueryInterface(IID_IServiceProvider, services.out()))) return false;
        if (FAILED(services->QueryService(SID_STopLevelBrowser, IID_IShellBrowser, browser.out()))) return false;
        if (FAILED(browser->QueryActiveShellView(&shown.p)) || FAILED(shown->GetWindow(&window))) return false;
        if (FAILED(shown->QueryInterface(IID_IFolderView2, view.out()))) return false;
        DWORD flags = 0;
        int count = 0;
        if (FAILED(view->GetCurrentFolderFlags(&flags)) || flags & FWF_AUTOARRANGE) return false;
        grid = (flags & FWF_SNAPTOGRID) != 0;
        if (FAILED(view->GetSpacing(&step)) || FAILED(view->ItemCount(SVGIO_ALLVIEW, &count))) return false;
        for (int i = 0; i < count; ++i) {
            LPITEMIDLIST item = nullptr;
            if (FAILED(view->Item(i, &item))) return false;
            items.push_back(item);
        }
        return !items.empty() && Positions(before);
    }

    // Remet chaque icône dans sa case dès que Windows la déplace, jusqu'à ce que tout soit calme
    void Keep() {
        const auto start = GetTickCount64();
        auto moved = start;
        for (int writes = 0; writes < 12 && GetTickCount64() - start < 2000 && GetTickCount64() - moved < 500; Sleep(15)) {
            POINT now{};
            std::vector<POINT> places;
            if (FAILED(view->GetSpacing(&now)) || !Positions(places)) return;
            const auto wanted = Plan(before, step, now, Areas(), grid);
            if (Same(places, wanted)) continue;
            auto points = wanted;
            view->SelectAndPositionItems(UINT(items.size()), const_cast<LPCITEMIDLIST*>(items.data()), points.data(), SVSI_POSITIONITEM);
            moved = GetTickCount64();
            ++writes;
        }
    }
};

}
