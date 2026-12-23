// TrayCompact-<version>.dll : règle la taille de la barre des tâches de Windows 11, de ses icônes et leur écart.
//
// Chargée dans explorer.exe par l'API de diagnostic XAML de Microsoft. Elle ne modifie aucun fichier ni aucun
// code de Windows : elle pose des tailles sur les éléments d'affichage. Revenir en arrière consiste à effacer ces
// valeurs, ou à remettre celle que Windows avait posée lui-même (Changed).
// La hauteur : Windows écoute celle du contenu de la barre et y ajuste la fenêtre et la place laissée aux applications.
//
// Le moteur de diagnostic est prévu pour déboguer, pas pour rester actif : abonné en permanence, il garde en mémoire
// ce qui s'affiche et suit les calques graphiques sans verrou entre les fils. On s'y abonne donc quelques
// millisecondes, le temps de trouver les zones de notification, puis tout passe par les événements XAML ordinaires.
//   - fil de service : fenêtre « Host » qui reçoit les ordres du programme, et recherches ;
//   - fil d'affichage de l'explorateur : fenêtre « Ui », seul endroit où l'on touche aux éléments.
// Rien n'est jamais démonté : libérer le moteur puis en rebrancher un autre dans le même explorateur n'est pas sûr.
#include "pch.h"
#include "shared.h"
#include <map>
#include <unordered_map>

namespace wf = winrt::Windows::Foundation;
namespace wux = winrt::Windows::UI::Xaml;
using wux::DependencyObject;
using wux::DependencyProperty;
using wux::FrameworkElement;
using wux::Media::VisualTreeHelper;
using Control = wux::Controls::Control;
using wux::Controls::TextBlock;

namespace {

// Parties de la zone de notification
enum class Zone { None, Icons, Language, Omni, Clock, Desktop };

struct Frame {   // par écran : une zone de notification et une zone d'applications
    winrt::weak_ref<FrameworkElement> element;
    bool tray = true;
    bool gone = false;   // retirée de l'affichage
};
enum class Size { Width, Height, Font };
struct Changed {   // taille posée par-dessus celle de Windows
    winrt::weak_ref<DependencyObject> element;
    double before;     // valeur de Windows...
    bool local;        // ... posée directement par lui, ou venue d'un style
    double value;      // la nôtre
};
struct Tally {   // combien de fois en cinq secondes
    int count = 0;
    ULONGLONG since = 0;
    bool Reached(int limit) {
        const auto now = GetTickCount64();
        if (now - since > 5000) { since = now; count = 0; }
        return ++count >= limit;
    }
};
struct SavedPadding {
    winrt::weak_ref<Control> element;
    wux::Thickness original;
};

struct State {
    // Moteur de diagnostic : gardé tel quel jusqu'à l'arrêt de l'explorateur, comme le fait Visual Studio
    winrt::com_ptr<IXamlDiagnostics> diagnostics;
    winrt::com_ptr<IVisualTreeService3> service;
    winrt::com_ptr<IVisualTreeServiceCallback2> watcher;
    std::atomic<HWND> host{ nullptr };
    std::atomic<HWND> ui{ nullptr };
    std::atomic<DWORD> uiThread{ 0 };

    // Fil de service uniquement
    tc::Look wanted;
    int retries = 0;
    DWORD hookedThread = 0;
    HWINEVENTHOOK hook = nullptr;

    // Fil d'affichage uniquement
    tc::Look look;
    int iconCount = 0;
    bool resized = false;   // la hauteur de la barre est la nôtre
    bool holding = false;   // une hauteur est en cours d'écriture par nous
    bool gaveUp = false;    // Windows insiste trop : on lui laisse sa hauteur jusqu'au prochain réglage
    Tally held, refused;    // hauteurs de Windows remplacées aussitôt / vues seulement après la mise en page
    int inLayout = 0;
    bool passQueued = false;
    std::vector<Frame> frames;
    std::unordered_map<void*, winrt::weak_ref<DependencyObject>> watched;
    std::map<std::pair<void*, Size>, Changed> changed;
    std::vector<SavedPadding> paddings;
};

constexpr wchar_t kUiClass[] = TC_NAME(L"Ui");
constexpr UINT kUiPass = WM_APP + 1;       // passe complète différée, regroupe les changements
constexpr UINT kUiSet = WM_APP + 2;        // wParam = tc::Pack(réglages)
constexpr UINT kUiUnadvise = WM_APP + 3;
constexpr UINT kUiMissing = WM_APP + 4;    // renvoie 1 s'il reste des barres dont la zone n'est pas connue
constexpr UINT kUiCount = WM_APP + 5;
constexpr UINT kHostSearch = WM_APP + 0x100;
constexpr UINT_PTR kTimerSearch = 1;
constexpr UINT_PTR kTimerRelease = 2;
constexpr int kMaxHeld = 300, kMaxRefused = 20;
constexpr UINT kSearchDelays[] = { 300, 1000, 3000, 10000, 30000 };

HMODULE g_module;
State& S = *new State;   // volontairement jamais détruit : rien à libérer pendant l'arrêt d'explorer

bool Asleep() { return S.look == tc::kWindows; }

bool Is(std::wstring_view a, std::wstring_view b) { return a == b; }

// Zone délimitée par cet élément, ou None s'il n'en délimite aucune
Zone ZoneRoot(FrameworkElement const& fe, std::wstring_view cls) {
    if (Is(cls, L"SystemTray.NotificationAreaIcons")) return Zone::Icons;
    if (!Is(cls, L"SystemTray.Stack") && !Is(cls, L"SystemTray.OmniButton")) return Zone::None;
    const auto name = fe.Name();
    if (name == L"NotifyIconStack" || name == L"MainStack") return Zone::Icons;   // flèche ^, micro...
    if (name == L"NonActivatableStack") return Zone::Language;
    if (name == L"ControlCenterButton") return Zone::Omni;                        // réseau, son, batterie
    if (name == L"NotificationCenterButton") return Zone::Clock;
    if (name == L"ShowDesktopStack") return Zone::Desktop;
    return Zone::None;
}

// N'écrit que ce qui change : ces fonctions tournent aussi pendant la mise en page, où réécrire la même valeur la relancerait
bool Same(wf::IInspectable const& current, double value) {
    const auto boxed = current.try_as<wf::IReference<double>>();
    return boxed && (boxed.Value() == value || (std::isnan(boxed.Value()) && std::isnan(value)));
}
bool Same(wf::IInspectable const& current, wux::Thickness const& value) {
    const auto boxed = current.try_as<wf::IReference<wux::Thickness>>();
    return boxed && boxed.Value() == value;
}
template <class T>
void Put(FrameworkElement const& fe, DependencyProperty const& prop, T const& value, bool active) {
    const auto current = fe.ReadLocalValue(prop);
    if (!active) {
        if (current != DependencyProperty::UnsetValue()) fe.ClearValue(prop);
    } else if (!Same(current, value)) {
        fe.SetValue(prop, winrt::box_value(value));
    }
}

void* Identity(DependencyObject const& o) { return winrt::get_abi(o.as<winrt::Windows::Foundation::IUnknown>()); }

DependencyProperty PropertyOf(Size size) {
    return size == Size::Width ? FrameworkElement::WidthProperty() : size == Size::Height ? FrameworkElement::HeightProperty() : TextBlock::FontSizeProperty();
}
Changed* FindChanged(DependencyObject const& o, Size size) {
    const auto it = S.changed.find({ Identity(o), size });
    if (it == S.changed.end()) return nullptr;
    if (it->second.element.get()) return &it->second;
    S.changed.erase(it);   // l'adresse a resservi pour un autre élément
    return nullptr;
}
double Number(wf::IInspectable const& value) {
    const auto boxed = value.try_as<wf::IReference<double>>();
    return boxed ? boxed.Value() : std::numeric_limits<double>::quiet_NaN();
}
// Taille que Windows donnerait à cet élément sans nous
double WindowsSize(DependencyObject const& o, Size size) {
    const auto prop = PropertyOf(size);
    if (const auto c = FindChanged(o, size); c && Same(o.ReadLocalValue(prop), c->value)) return c->before;
    return Number(o.GetValue(prop));
}
// Renvoie vrai si Windows avait remis sa propre valeur par-dessus la nôtre
bool Resize(DependencyObject const& o, Size size, double value, bool active) {
    auto c = FindChanged(o, size);
    if (!c && !active) return false;
    const auto prop = PropertyOf(size);
    const auto local = o.ReadLocalValue(prop);
    const bool ours = c && Same(local, c->value);
    if (!active) {
        const Changed old = *c;
        S.changed.erase({ Identity(o), size });
        if (ours && old.local) o.SetValue(prop, winrt::box_value(old.before));
        else if (ours) o.ClearValue(prop);
        return false;
    }
    const bool refused = c && !ours;
    if (!ours) {
        auto& entry = S.changed[{ Identity(o), size }];
        entry = { winrt::make_weak(o), Number(o.GetValue(prop)), local != DependencyProperty::UnsetValue(), value };
        o.SetValue(prop, winrt::box_value(value));
    } else if (c->value != value) {
        c->value = value;
        o.SetValue(prop, winrt::box_value(value));
    }
    return refused;
}
// Vrai une seule fois par élément : sert à ne brancher qu'un événement
bool FirstSight(DependencyObject const& o) {
    auto& known = S.watched[Identity(o)];
    if (known && known.get()) return false;
    known = winrt::make_weak(o);
    return true;
}

// Marge intérieure voulue par Windows, relevée avant d'y toucher
wux::Thickness OriginalPadding(Control const& control) {
    std::erase_if(S.paddings, [](auto const& p) { return !p.element.get(); });
    for (const auto& p : S.paddings) if (p.element.get() == control) return p.original;
    return S.paddings.emplace_back(winrt::make_weak(control), control.Padding()).original;
}

bool IsIconCell(std::wstring_view cls) {
    return Is(cls, L"SystemTray.NotifyIconView") || Is(cls, L"SystemTray.IconView") || Is(cls, L"SystemTray.ChevronIconView");
}
bool IsIconContent(std::wstring_view cls) {
    return Is(cls, L"SystemTray.ImageIconContent") || Is(cls, L"SystemTray.TextIconContent");
}

void ApplyTo(FrameworkElement const& fe, std::wstring_view cls, Zone zone) {
    const int cell = S.look.cell;
    const bool on = cell != tc::kCellWindows;
    const int extra = S.look.icon - tc::kIconWindows;
    // Part des marges extérieures conservée : 1 = Windows actuel (32 px), 0 = 2022 (24 px) et en dessous
    const double keep = std::clamp((cell - tc::kCell2022) / double(tc::kCellWindows - tc::kCell2022), 0.0, 1.0);
    // Sous 24 px, les marges internes de deux icônes voisines se recouvrent (elles sont transparentes)
    const double overlap = std::max(0, tc::kCell2022 - cell) / 2.0;

    const bool iconZone = zone == Zone::Icons || zone == Zone::Language || zone == Zone::Omni;
    if (iconZone && IsIconContent(cls)) {
        Put(fe, FrameworkElement::MarginProperty(), wux::Thickness{ -overlap, 0, -overlap, 0 }, on && overlap > 0);
        return;
    }
    switch (zone) {
    case Zone::Icons:
    case Zone::Language:
        if (IsIconCell(cls)) {
            Put(fe, FrameworkElement::MinWidthProperty(), double(cell + extra), on || extra);
        } else if (Is(cls, L"SystemTray.LanguageTextIconContent")) {
            // 44 px imposés pour un texte de ~21 px : on suit la largeur du texte
            Put(fe, FrameworkElement::WidthProperty(), std::numeric_limits<double>::quiet_NaN(), on);
        } else if (zone == Zone::Language && Is(cls, L"SystemTray.AdaptiveTextBlock") && fe.Name() == L"LanguageInnerTextBlock") {
            const double side = (cell - 16) / 2.0;
            Put(fe, FrameworkElement::MarginProperty(), wux::Thickness{ side, 0, side, 0 }, on);
        }
        break;
    case Zone::Omni:
    case Zone::Clock:
        if (Is(cls, L"SystemTray.IconView")) {
            const auto control = fe.as<Control>();
            if (!on) {
                Put(fe, Control::PaddingProperty(), wux::Thickness{}, false);
                std::erase_if(S.paddings, [&](auto const& p) { return p.element.get() == control; });
                break;
            }
            auto p = OriginalPadding(control);
            if (zone == Zone::Omni) p.Left *= keep;   // l'heure garde son air à gauche, comme en 2022
            p.Right *= keep;
            Put(fe, Control::PaddingProperty(), p, true);
        }
        break;
    case Zone::Desktop:
        // Coin « Afficher le Bureau » : 12 px aujourd'hui, 4 px en 2022
        if (Is(cls, L"SystemTray.Stack") || Is(cls, L"SystemTray.IconView"))
            Put(fe, FrameworkElement::MaxWidthProperty(), 4.0 + 8.0 * keep, on);
        break;
    default:
        break;
    }
}

void OnZoneResized(wf::IInspectable const& sender) noexcept;
void QueuePass();

// L'image ou le symbole d'une icône du coin de droite : 16 px chez Windows, dans les deux cas
void ApplyIconSize(FrameworkElement const& fe) {
    const bool on = S.look.icon != tc::kIconWindows;
    if (const auto text = fe.try_as<TextBlock>()) {
        if (WindowsSize(text, Size::Font) == tc::kIconWindows) Resize(text, Size::Font, S.look.icon, on);
    } else if (fe.try_as<wux::Controls::Image>()) {
        if (WindowsSize(fe, Size::Width) != tc::kIconWindows || WindowsSize(fe, Size::Height) != tc::kIconWindows) return;
        Resize(fe, Size::Width, S.look.icon, on);
        Resize(fe, Size::Height, S.look.icon, on);
    }
}

void Walk(FrameworkElement const& fe, Zone zone, int& icons, bool inIcon = false) {
    const auto cls = winrt::get_class_name(fe);
    if (std::wstring_view(cls).starts_with(L"SystemTray.")) {
        if (const Zone z = ZoneRoot(fe, cls); z != Zone::None) {
            zone = z;
            if (FirstSight(fe)) fe.SizeChanged([](wf::IInspectable const& sender, auto const&) { OnZoneResized(sender); });
        }
        ApplyTo(fe, cls, zone);
        if (cls == L"SystemTray.NotifyIconView") ++icons;
        inIcon = inIcon || ((zone == Zone::Icons || zone == Zone::Omni || zone == Zone::Clock) && IsIconContent(cls));
    } else if (inIcon) {
        ApplyIconSize(fe);
    }
    const int count = VisualTreeHelper::GetChildrenCount(fe);
    for (int i = 0; i < count; ++i)
        if (const auto child = VisualTreeHelper::GetChild(fe, i).try_as<FrameworkElement>()) Walk(child, zone, icons, inIcon);
}

// ---------------------------------------------------------------- applications

// Taille des icônes d'applications : la même que les autres, ou à défaut la moitié de la barre (24 pour 48, comme Windows)
double AppIcon() { return S.look.same ? S.look.icon : S.look.bar / 2.0; }

void ApplyAppIcon(FrameworkElement const& fe) {
    const bool on = S.look.same || S.look.bar != tc::kBarWindows;
    if (!on && !FindChanged(fe, Size::Width)) return;
    double w = WindowsSize(fe, Size::Width), h = WindowsSize(fe, Size::Height);
    if (std::isnan(w)) w = fe.ActualWidth();
    if (std::isnan(h)) h = fe.ActualHeight();
    if (on && !(w >= 12 && w <= 40 && std::abs(w - h) < 1)) return;   // pas une icône carrée ordinaire : on n'y touche pas
    Resize(fe, Size::Width, AppIcon(), on);
    Resize(fe, Size::Height, AppIcon(), on);
    if (FirstSight(fe)) fe.SizeChanged([](auto const&, auto const&) { if (!Asleep()) QueuePass(); });
}

void WatchTasks(FrameworkElement const& list);

void WalkTasks(FrameworkElement const& fe) {
    const auto name = fe.Name();
    if (name == L"Icon" || name == L"DefaultIcon") return ApplyAppIcon(fe);
    if (name == L"TaskbarFrameRepeater") WatchTasks(fe);
    const int count = VisualTreeHelper::GetChildrenCount(fe);
    for (int i = 0; i < count; ++i)
        if (const auto child = VisualTreeHelper::GetChild(fe, i).try_as<FrameworkElement>()) WalkTasks(child);
}

// Une application s'ouvre : son bouton prend la bonne taille avant d'être dessiné
void WatchTasks(FrameworkElement const& list) {
    if (!FirstSight(list)) return;
    list.LayoutUpdated([weak = winrt::make_weak(list), last = std::make_shared<size_t>(0)](auto const&, auto const&) {
        if (Asleep()) return;
        try {
            const auto list = weak.get();
            if (!list) return;
            const int count = VisualTreeHelper::GetChildrenCount(list);
            size_t mark = count;
            for (int i = 0; i < count; ++i) mark = mark * 31 + reinterpret_cast<size_t>(winrt::get_abi(VisualTreeHelper::GetChild(list, i)));
            if (mark == *last) return;
            *last = mark;
            if (++S.inLayout > 40) return QueuePass();
            WalkTasks(list);
        } catch (...) {}
    });
}

// ---------------------------------------------------------------- hauteur

// Contenu commun aux deux zones : c'est lui dont Windows écoute la hauteur
FrameworkElement ContentOf(FrameworkElement const& frame) {
    return VisualTreeHelper::GetParent(frame).try_as<wux::Controls::Panel>();
}
void ReleaseContents() {
    for (const auto& f : S.frames)
        if (const auto frame = f.element.get(); frame && f.tray)
            if (const auto content = ContentOf(frame)) Resize(content, Size::Height, 0, false);
}
void GiveUpHeight() {
    S.gaveUp = true;
    QueuePass();
}
// Windows réécrit sa hauteur chaque fois que la barre change de taille. La nôtre est remise dans le même geste, avant la
// mise en page : sans quoi la fenêtre ferait l'aller-retour, et Windows recommencerait.
void OnHeightWritten(DependencyObject const& frame) noexcept {
    if (S.holding || !S.resized || S.gaveUp) return;
    S.holding = true;
    try {
        if (FindChanged(frame, Size::Height) && Resize(frame, Size::Height, S.look.bar, true) && S.held.Reached(kMaxHeld)) GiveUpHeight();
    } catch (...) {}
    S.holding = false;
}
void ApplyHeight() {
    const bool on = S.look.bar != tc::kBarWindows && !S.gaveUp;
    if (!on && !S.resized) return;   // hauteur jamais réglée ici : on n'y touche pas
    S.resized = on;
    bool settling = false;
    for (const auto& f : S.frames)
        if (const auto frame = f.element.get(); frame && !f.gone && Resize(frame, Size::Height, S.look.bar, on) && S.refused.Reached(kMaxRefused)) GiveUpHeight();
    for (const auto& f : S.frames) {
        const auto frame = f.element.get();
        if (!frame || !f.tray || f.gone) continue;
        const auto content = ContentOf(frame);
        const double target = on ? S.look.bar : frame.Height();
        if (!content || std::isnan(target)) continue;
        content.UpdateLayout();
        // S'il s'étire à la taille de la fenêtre au lieu de suivre ses deux zones, on lui donne la hauteur directement
        if (FindChanged(content, Size::Height) || std::abs(content.ActualHeight() - target) > 0.5) {
            Resize(content, Size::Height, target, true);
            content.UpdateLayout();
            settling = settling || !on;
        }
    }
    if (settling) SetTimer(S.ui, kTimerRelease, 1000, nullptr);   // la fenêtre a repris sa taille : plus rien à imposer
    else KillTimer(S.ui, kTimerRelease);
}

void ApplyAll() {
    std::erase_if(S.frames, [](Frame const& f) { return !f.element.get(); });
    std::erase_if(S.watched, [](auto const& w) { return !w.second.get(); });
    std::erase_if(S.changed, [](auto const& c) { return !c.second.element.get(); });
    try { ApplyHeight(); } catch (...) {}
    int icons = 0;
    const auto frames = S.frames;
    for (const auto& f : frames)
        if (const auto frame = f.element.get()) try { f.tray ? Walk(frame, Zone::None, icons) : WalkTasks(frame); } catch (...) {}
    S.iconCount = icons;
}

void QueuePass() {
    if (!S.passQueued) S.passQueued = PostMessageW(S.ui, kUiPass, 0, 0) != 0;
}

// Appelé pendant la mise en page, avant le dessin : une icône qui apparaît prend tout de suite la bonne largeur
void OnZoneResized(wf::IInspectable const& sender) noexcept {
    if (Asleep()) return;
    QueuePass();
    if (++S.inLayout > 40) return;   // jamais de boucle de mise en page, quoi que fasse Windows : la passe différée suffira
    try {
        int icons = 0;
        Walk(sender.as<FrameworkElement>(), Zone::None, icons);
    } catch (...) {}
}

int BarCount() {
    int count = 0;
    EnumThreadWindows(S.uiThread, [](HWND window, LPARAM total) -> BOOL {
        if (tc::IsBarWindow(window)) ++*reinterpret_cast<int*>(total);
        return TRUE;
    }, LPARAM(&count));
    return count;
}

LRESULT CALLBACK UiProc(HWND hwnd, UINT msg, WPARAM w, LPARAM l) noexcept {
    try {
        switch (msg) {
        case kUiPass:
            S.passQueued = false;
            S.inLayout = 0;
            ApplyAll();
            return 0;
        case kUiSet:
            S.look = tc::Unpack(w);
            S.inLayout = 0;
            S.gaveUp = false;
            S.held = S.refused = {};
            ApplyAll();
            return 1;
        case WM_TIMER:
            KillTimer(hwnd, w);
            if (w == kTimerRelease && S.look.bar == tc::kBarWindows) ReleaseContents();
            return 0;
        case kUiCount:
            return S.iconCount | (S.gaveUp ? tc::kRefused : 0);
        case kUiMissing:
            return BarCount() > std::ranges::count_if(S.frames, [](Frame const& f) { return f.tray && !f.gone && f.element.get(); });
        case kUiUnadvise:
            // Ici et nulle part ailleurs : le moteur libère sans verrou des objets que ce fil utilise
            S.service->UnadviseVisualTreeChange(S.watcher.get());
            return 1;
        }
    } catch (...) {
        return 0;
    }
    return DefWindowProcW(hwnd, msg, w, l);
}

void CreateUiWindow() {
    WNDCLASSW wc{};
    wc.lpfnWndProc = UiProc;
    wc.hInstance = g_module;
    wc.lpszClassName = kUiClass;
    RegisterClassW(&wc);
    S.ui = CreateWindowExW(0, kUiClass, nullptr, 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, g_module, nullptr);
    S.uiThread = GetCurrentThreadId();
}

void OnFrameFound(FrameworkElement const& fe, bool tray) {
    if (GetCurrentThreadId() != S.uiThread) {
        if (!S.frames.empty()) return;
        CreateUiWindow();   // la barre vit sur un autre fil d'affichage que celui du branchement
    }
    for (const auto& f : S.frames) if (f.element.get() == fe) return;
    S.frames.push_back({ winrt::make_weak(fe), tray });
    fe.Loaded([](wf::IInspectable const& sender, auto const&) {
        for (auto& f : S.frames) if (f.element.get() == sender) f.gone = false;
        if (!Asleep()) QueuePass();
    });
    fe.SizeChanged([](auto const&, auto const&) {   // Windows a peut-être remis sa hauteur
        if (S.look.bar != tc::kBarWindows) QueuePass();
    });
    fe.RegisterPropertyChangedCallback(FrameworkElement::HeightProperty(), [](DependencyObject const& frame, auto const&) { OnHeightWritten(frame); });
    fe.Unloaded([](wf::IInspectable const& sender, auto const&) {
        for (auto& f : S.frames) if (f.element.get() == sender) f.gone = true;
        PostMessageW(S.host, kHostSearch, 0, 0);   // Windows reconstruit la barre : chercher la nouvelle
    });
}

struct Watcher : winrt::implements<Watcher, IVisualTreeServiceCallback2, winrt::non_agile> {
    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(ParentChildRelation, VisualElement element, VisualMutationType mutation) noexcept override {
        try {
            if (mutation == Add && element.Type) Examine(element);
        } catch (...) {}
        // Ces textes nous appartiennent
        for (BSTR text : { element.Type, element.Name, element.SrcInfo.FileName, element.SrcInfo.Hash }) SysFreeString(text);
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override { return S_OK; }

    static void Examine(VisualElement const& element) {
#ifndef TC_BENCH
        if (!IsFrame(element.Type)) return;
#endif
        wf::IInspectable object;
        if (FAILED(S.diagnostics->GetIInspectableFromHandle(element.Handle, reinterpret_cast<::IInspectable**>(winrt::put_abi(object)))) || !object) return;
        const auto fe = object.try_as<FrameworkElement>();
        if (!fe) return;
        const auto cls = winrt::get_class_name(fe);   // sur le banc, seul l'objet connaît son vrai nom de classe
        if (IsFrame(cls)) OnFrameFound(fe, cls == L"SystemTray.SystemTrayFrame");
    }
    static bool IsFrame(std::wstring_view cls) { return cls == L"SystemTray.SystemTrayFrame" || cls == L"Taskbar.TaskbarFrame"; }
};

// ---------------------------------------------------------------- fil de service

// L'affichage en cours, annoncé aux autres programmes (voir shared.h)
std::wstring Title(tc::Look const& look) {
    wchar_t title[64];
    swprintf_s(title, tc::kTitleFormat, look.cell, look.bar, look.icon, int(look.same));
    return title;
}
void Announce() { SetWindowTextW(S.host, Title(S.wanted).c_str()); }

void CALLBACK OnWindowCreated(HWINEVENTHOOK, DWORD, HWND window, LONG object, LONG child, DWORD, DWORD) {
    if (object == OBJID_WINDOW && child == CHILDID_SELF && window && tc::IsBarWindow(window)) PostMessageW(S.host, kHostSearch, 0, 0);
}

// Trouve les zones de notification : l'abonnement parcourt tout l'affichage sur le fil d'affichage, puis s'arrête aussitôt
void Search() {
    S.service->AdviseVisualTreeChange(S.watcher.get());
    SendMessageW(S.ui, kUiUnadvise, 0, 0);
    if (S.hookedThread != S.uiThread) {   // une barre ajoutée plus tard (nouvel écran) relancera une recherche
        if (S.hook) UnhookWinEvent(S.hook);
        S.hookedThread = S.uiThread;
        S.hook = SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_CREATE, nullptr, OnWindowCreated, GetCurrentProcessId(), S.hookedThread, WINEVENT_OUTOFCONTEXT);
    }
    SendMessageW(S.ui, kUiSet, WPARAM(tc::Pack(S.wanted)), 0);
    Announce();
    if (SendMessageW(S.ui, kUiMissing, 0, 0) && S.retries < int(std::size(kSearchDelays))) SetTimer(S.host, kTimerSearch, kSearchDelays[S.retries++], nullptr);
    else S.retries = 0;
}

LRESULT CALLBACK HostProc(HWND hwnd, UINT msg, WPARAM w, LPARAM l) noexcept {
    switch (msg) {
    case tc::kMsgSet: {
        const bool waking = S.wanted == tc::kWindows && w;
        S.wanted = tc::Unpack(w);
        if (waking && SendMessageW(S.ui, kUiMissing, 0, 0)) return Search(), 1;
        SendMessageW(S.ui, kUiSet, w, 0);
        Announce();
        return 1;
    }
    case tc::kMsgQuery:
        return SendMessageW(S.ui, kUiCount, 0, 0);
    case kHostSearch:
        S.retries = 0;
        SetTimer(hwnd, kTimerSearch, kSearchDelays[S.retries++], nullptr);
        return 0;
    case WM_TIMER:
        KillTimer(hwnd, w);
        if (S.wanted != tc::kWindows && SendMessageW(S.ui, kUiMissing, 0, 0)) Search();   // en sommeil : on cherchera au réveil
        return 0;
    }
    return DefWindowProcW(hwnd, msg, w, l);
}

void Serve() {
    WNDCLASSW wc{};
    wc.lpfnWndProc = HostProc;
    wc.hInstance = g_module;
    wc.lpszClassName = tc::kHostClass;
    RegisterClassW(&wc);
    // Titrée dès sa création : le programme reconnaît ainsi une version 1.1, même avant la fin de la recherche
    S.host = CreateWindowExW(0, tc::kHostClass, Title(tc::kWindows).c_str(), 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, g_module, nullptr);
    Search();
    MSG msg;
    while (GetMessageW(&msg, nullptr, 0, 0) > 0) DispatchMessageW(&msg);
}

struct Tap : winrt::implements<Tap, IObjectWithSite, winrt::non_agile> {
    winrt::com_ptr<IUnknown> site;

    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* unknown) noexcept override {
        try {
            site.copy_from(unknown);
            if (!unknown || S.service) return S_OK;
            S.diagnostics = site.as<IXamlDiagnostics>();
            BSTR data = nullptr;
            if (SUCCEEDED(S.diagnostics->GetInitializationData(&data)) && data) {
                S.wanted = tc::Unpack(_wcstoui64(data, nullptr, 10));
                SysFreeString(data);
            }
            S.watcher = winrt::make<Watcher>();
            CreateUiWindow();
            S.service = site.as<IVisualTreeService3>();
            std::thread(Serve).detach();   // l'abonnement attend le fil d'affichage : il doit partir d'un autre fil
        } catch (...) {
            return winrt::to_hresult();
        }
        return S_OK;
    }
    HRESULT STDMETHODCALLTYPE GetSite(REFIID iid, void** out) noexcept override {
        *out = nullptr;
        return site ? site->QueryInterface(iid, out) : E_FAIL;
    }
};

struct Factory : winrt::implements<Factory, IClassFactory> {
    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* outer, REFIID iid, void** out) noexcept override {
        *out = nullptr;
        if (outer) return CLASS_E_NOAGGREGATION;
        try { return winrt::make<Tap>()->QueryInterface(iid, out); } catch (...) { return winrt::to_hresult(); }
    }
    HRESULT STDMETHODCALLTYPE LockServer(BOOL) noexcept override { return S_OK; }
};

}

#pragma comment(linker, "/EXPORT:DllGetClassObject,PRIVATE")
#pragma comment(linker, "/EXPORT:DllCanUnloadNow,PRIVATE")

STDAPI DllGetClassObject(REFCLSID clsid, REFIID iid, void** out) {
    *out = nullptr;
    if (clsid != tc::kTapClsid) return CLASS_E_CLASSNOTAVAILABLE;
    try { return winrt::make<Factory>()->QueryInterface(iid, out); } catch (...) { return winrt::to_hresult(); }
}

STDAPI DllCanUnloadNow() { return S_FALSE; }

BOOL WINAPI DllMain(HMODULE module, DWORD reason, void*) {
    if (reason == DLL_PROCESS_ATTACH) {
        g_module = module;
        DisableThreadLibraryCalls(module);
    }
    return TRUE;
}
