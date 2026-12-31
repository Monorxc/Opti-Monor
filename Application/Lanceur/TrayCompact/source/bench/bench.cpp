// Banc d'essai : réplique XAML de la zone de notification (mêmes classes, noms, styles et dimensions que
// Windows 11 build 26200.9457), dans un processus isolé et hors écran.
#include "pch.h"
#include <winrt/Windows.UI.Xaml.Interop.h>
#include <winrt/Windows.UI.Xaml.Hosting.h>
#include <winrt/Windows.UI.Composition.h>
#include <windows.ui.xaml.hosting.desktopwindowxamlsource.h>
using namespace winrt;
using namespace winrt::Windows::UI::Xaml;
using namespace winrt::Windows::UI::Xaml::Controls;

// Les vrais composants de la barre ne supportent pas d'être détruits hors de leur fil d'affichage : on compte ces cas
static std::atomic<int> g_wrongThread{ 0 }, g_alive{ 0 };
struct ThreadGuard { DWORD owner = GetCurrentThreadId(); ThreadGuard() { ++g_alive; } ~ThreadGuard() { --g_alive; if (GetCurrentThreadId() != owner) ++g_wrongThread; } };

#define FAKE(NAME, BASE) struct NAME : BASE##T<NAME> { ThreadGuard guard; hstring GetRuntimeClassName() const { return L"SystemTray." L#NAME; } };
FAKE(SystemTrayFrame, ContentControl) FAKE(NotificationAreaIcons, ContentControl) FAKE(NotificationAreaOverflow, ContentControl)
FAKE(Stack, ContentControl) FAKE(OmniButton, ContentControl) FAKE(NotifyIconView, ContentControl) FAKE(IconView, ContentControl)
FAKE(ImageIconContent, UserControl) FAKE(TextIconContent, UserControl) FAKE(LanguageTextIconContent, UserControl)
FAKE(DateTimeIconContent, UserControl) FAKE(AdaptiveTextBlock, UserControl)
#define FAKE_TASK(NAME, BASE) struct NAME : BASE##T<NAME> { ThreadGuard guard; hstring GetRuntimeClassName() const { return L"Taskbar." L#NAME; } };
FAKE_TASK(TaskbarFrame, ContentControl) FAKE_TASK(TaskListButton, ContentControl) FAKE_TASK(ExperienceToggleButton, ContentControl)

static Style MakeStyle(Interop::TypeName const& t, DependencyProperty const& p, Windows::Foundation::IInspectable const& v) {
    Style s(t); s.Setters().Append(Setter(p, v)); return s;
}
static const auto kCC = [] { return xaml_typename<ContentControl>(); };
static StackPanel Row() { StackPanel s; s.Orientation(Orientation::Horizontal); return s; }
static Grid Padded(UIElement const& child) { Grid g; g.Name(L"ContainerGrid"); g.Padding({ 4, 0, 4, 0 }); g.Children().Append(child); return g; }

static FrameworkElement Icon(double minW = 32) {
    auto v = make<NotifyIconView>(); v.Name(L"NotifyItemIcon"); v.VerticalContentAlignment(VerticalAlignment::Stretch);
    v.Style(MakeStyle(kCC(), FrameworkElement::MinWidthProperty(), box_value(minW)));
    Image im; im.Width(16); im.Height(16); auto c = make<ImageIconContent>(); c.Content(Padded(im)); v.Content(c); return v;
}
static TextBlock g_glyph{ nullptr };
static FrameworkElement Glyph() {   // un symbole de 16 px, dans une case de 16 px
    TextBlock t; t.Name(L"InnerTextBlock"); t.FontSize(16); t.Text(L"\xE767"); t.FontFamily(Media::FontFamily(L"Segoe Fluent Icons")); g_glyph = t;
    auto c = make<TextIconContent>(); c.Content(Padded(t)); return c;
}
static FrameworkElement View(FrameworkElement const& content, DependencyProperty const& p, Windows::Foundation::IInspectable const& v) {
    auto i = make<IconView>(); i.Name(L"SystemTrayIcon"); i.Style(MakeStyle(kCC(), p, v)); i.Content(content); return i;
}
template<class T> static FrameworkElement Named(wchar_t const* name, UIElement const& content) { auto s = make<T>(); s.Name(name); s.VerticalContentAlignment(VerticalAlignment::Stretch); s.Content(content); return s; }

static StackPanel g_icons{ nullptr }; static TextBlock g_lang{ nullptr }; static Border g_root{ nullptr };
static std::vector<FrameworkElement> g_zones; static FrameworkElement g_overflowIcon{ nullptr };

// Côté applications : boutons de 44 px, icône de 24 px posée par Windows (une sur deux par un style, pour couvrir les deux cas)
static StackPanel g_tasks{ nullptr }; static FrameworkElement g_tasksFrame{ nullptr }, g_trayFrame{ nullptr }, g_content{ nullptr }; static int g_made, g_stubborn;
static FrameworkElement App() {
    Image im; im.Name(L"Icon"); if (g_made++ % 2) { im.Width(24); im.Height(24); }
    else { Style s(xaml_typename<Image>()); s.Setters().Append(Setter(FrameworkElement::WidthProperty(), box_value(24.0))); s.Setters().Append(Setter(FrameworkElement::HeightProperty(), box_value(24.0))); im.Style(s); }
    Grid panel; panel.Name(L"IconPanel"); panel.Width(44); panel.Children().Append(im); auto b = make<TaskListButton>(); b.Content(panel); return b;
}
static FrameworkElement IconOf(uint32_t i) { return g_tasks.Children().GetAt(i).as<ContentControl>().Content().as<Grid>().Children().GetAt(0).as<FrameworkElement>(); }
static FrameworkElement TasksFrame(StackPanel const& list) {
    Grid root; root.Name(L"RootGrid"); root.Children().Append(list); auto f = make<TaskbarFrame>(); f.Name(L"TaskbarFrame"); f.Height(48); f.MaxHeight(72); f.Content(root); return f;
}
static int g_moves;   // changements de hauteur de la fenêtre
static bool g_stretch;   // le contenu suit ses zones, ou s'étire à la fenêtre : les deux dispositions possibles de Windows
static FrameworkElement Content(FrameworkElement const& tasks, FrameworkElement const& tray) {
    Grid g; g.Children().Append(tasks); g.Children().Append(tray); if (!g_stretch) g.VerticalAlignment(VerticalAlignment::Top); return g;
}
static HWND g_window; static FrameworkElement g_secondFrame{ nullptr };
// Comme Taskbar.dll : la fenêtre prend la hauteur du contenu dès qu'elle change
static void Follow(FrameworkElement const& content, HWND window) {
    content.SizeChanged([window](auto const&, SizeChangedEventArgs const& e) {
        if (e.NewSize().Height == e.PreviousSize().Height) return;
        const int h = int(e.NewSize().Height); SetWindowPos(window, nullptr, 0, 0, 1400, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        SetWindowPos(GetWindow(window, GW_CHILD), nullptr, 0, 0, 1400, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        ++g_moves; if (g_stubborn == 2) SetTimer(g_window, 2, 55, nullptr);   // comme la vraie barre : 48 est réécrit un instant après chaque changement
    });
}
static void SecondBar(bool);

static void Build() {
    g_zones.clear(); g_icons = Row(); for (int i = 0; i < 12; i++) g_icons.Children().Append(Icon());
    auto icons = Named<NotificationAreaIcons>(L"NotificationAreaIcons", g_icons);
    auto main = Named<Stack>(L"MainStack", View(Glyph(), FrameworkElement::MinWidthProperty(), box_value(32.0)));
    g_lang = TextBlock(); g_lang.Text(L"FRA"); g_lang.FontSize(12);
    auto atb = make<AdaptiveTextBlock>(); atb.Name(L"LanguageInnerTextBlock"); atb.HorizontalAlignment(HorizontalAlignment::Center); atb.Content(g_lang);
    auto lt = make<LanguageTextIconContent>(); lt.Style(MakeStyle(xaml_typename<UserControl>(), FrameworkElement::WidthProperty(), box_value(44.0))); lt.Content(atb);
    auto lang = Named<Stack>(L"NonActivatableStack", View(lt, FrameworkElement::MinWidthProperty(), box_value(32.0)));
    auto om = Row(); om.Children().Append(View(Glyph(), Control::PaddingProperty(), box_value(Thickness{ 4,0,0,0 }))); om.Children().Append(View(Glyph(), Control::PaddingProperty(), box_value(Thickness{ 0,0,4,0 })));
    auto omni = Named<OmniButton>(L"ControlCenterButton", om);
    Border date; date.Width(62); date.Height(32); auto dt = make<DateTimeIconContent>(); dt.Content(Padded(date));
    auto clock = Named<OmniButton>(L"NotificationCenterButton", View(dt, Control::PaddingProperty(), box_value(Thickness{ 4,0,4,0 })));
    auto sd = Named<Stack>(L"ShowDesktopStack", View(Border(), FrameworkElement::WidthProperty(), box_value(12.0))); sd.Width(12);
    auto row = Row(); for (auto const& z : { icons, main, lang, omni, clock, sd }) { row.Children().Append(z); g_zones.push_back(z); }
    auto frame = make<SystemTrayFrame>(); frame.VerticalContentAlignment(VerticalAlignment::Stretch); frame.Content(row); frame.HorizontalAlignment(HorizontalAlignment::Left); g_zones.push_back(frame);
    // menu des icônes masquées : cases de 40 px qui ne doivent JAMAIS bouger
    g_overflowIcon = Icon(40); auto over = Named<NotificationAreaOverflow>(L"Overflow", g_overflowIcon);
    frame.Height(48); g_trayFrame = frame; if (g_stubborn == 1) frame.SizeChanged([](Windows::Foundation::IInspectable const& f, auto const&) { f.as<FrameworkElement>().Height(48); });
    g_tasks = Row(); g_tasks.Name(L"TaskbarFrameRepeater"); g_tasks.Children().Append([] { auto s = make<ExperienceToggleButton>(); s.Content(App().as<ContentControl>()); return s; }());
    for (int i = 0; i < 6; i++) g_tasks.Children().Append(App());
    g_tasksFrame = TasksFrame(g_tasks); g_content = Content(g_tasksFrame, frame); Follow(g_content, g_window);
    auto both = Row(); both.Children().Append(g_content); both.Children().Append(over); g_root.Child(both);
}

// En cas d'erreur du banc lui-même : on l'écrit au lieu de le confondre avec un défaut de la DLL
static void Try(char const* what, auto&& f) {
    try { f(); } catch (winrt::hresult_error const& e) {
        char b[256]; const int n = sprintf_s(b, "BANC : %s a echoue, 0x%08X (fil %lu)\r\n", what, unsigned(e.code()), GetCurrentThreadId());
        HANDLE o = CreateFileW((L"bench_err_" + std::to_wstring(GetCurrentProcessId()) + L".txt").c_str(), FILE_APPEND_DATA, FILE_SHARE_READ, nullptr, OPEN_ALWAYS, 0, nullptr); DWORD d; WriteFile(o, b, n, &d, nullptr); CloseHandle(o); TerminateProcess(GetCurrentProcess(), 77);
    }
}
// Agitation : éléments animés et calques graphiques créés et détruits en continu, comme dans le vrai explorateur
static thread_local StackPanel t_busy{ nullptr };
static void Agitate() {
    auto dot = [] { Border b; b.Width(4); b.Height(4); b.Background(Media::SolidColorBrush(Windows::UI::Colors::Red())); return b; };
    const Border fade = dot(), layer = dot();
    fade.OpacityTransition(ScalarTransition());
    const auto comp = Hosting::ElementCompositionPreview::GetElementVisual(layer).Compositor();
    const auto v = comp.CreateSpriteVisual(); v.Size({ 4, 4 }); v.Brush(comp.CreateColorBrush(Windows::UI::Colors::Blue()));
    Hosting::ElementCompositionPreview::SetElementChildVisual(layer, v);
    t_busy.Children().Append(fade); t_busy.Children().Append(layer); fade.Opacity(0.3);
    while (t_busy.Children().Size() > 24) t_busy.Children().RemoveAt(rand() % 24);
}
static void Island(HWND h, Hosting::DesktopWindowXamlSource const& source, UIElement const& content) {
    auto native = source.as<IDesktopWindowXamlSourceNative>(); check_hresult(native->AttachToWindow(h)); HWND island{}; check_hresult(native->get_WindowHandle(&island));
    SetWindowPos(island, nullptr, 0, 0, 1400, 48, SWP_SHOWWINDOW); source.Content(content); ShowWindow(h, SW_SHOWNOACTIVATE);
}
static void Pump() { MSG msg; while (GetMessageW(&msg, nullptr, 0, 0)) { TranslateMessage(&msg); DispatchMessageW(&msg); } }
static std::atomic<bool> g_flatOut{ false }; static std::atomic<long long> g_drawn{ 0 };
static LRESULT CALLBACK BusyProc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_APP) { Try("agitation", [] { for (int i = 0; i < 4; i++) Agitate(); }); g_drawn += 4; if (g_flatOut) PostMessageW(h, WM_APP, 0, 0); else SetTimer(h, 1, 1, nullptr); return 0; }
    if (m == WM_TIMER && g_flatOut) { KillTimer(h, w); PostMessageW(h, WM_APP, 0, 0); return 0; }
    if (m == WM_TIMER) { Try("agitation", [] { for (int i = 0; i < 3; i++) Agitate(); }); return 0; }
    return DefWindowProcW(h, m, w, l);
}
static HWND BusyWindow(HINSTANCE hi) {
    WNDCLASSW wc{}; wc.lpfnWndProc = BusyProc; wc.hInstance = hi; wc.lpszClassName = L"TrayBenchBusy"; RegisterClassW(&wc);
    HWND h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wc.lpszClassName, L"", WS_POPUP, -6000, -5000, 1400, 48, nullptr, nullptr, hi, nullptr); t_busy = Row(); return h;
}

// Une deuxième barre (nouvel écran) : heure et coin « Afficher le Bureau » seulement
static HWND g_second; static Hosting::DesktopWindowXamlSource g_secondSource{ nullptr };
static void SecondBar(bool on) {
    if (g_second) { g_secondSource.Close(); g_secondSource = nullptr; g_secondFrame = nullptr; DestroyWindow(g_second); g_second = nullptr; }
    if (!on) return;
    WNDCLASSW wc{}; wc.lpfnWndProc = DefWindowProcW; wc.hInstance = GetModuleHandleW(nullptr); wc.lpszClassName = L"TrayBenchSecond"; RegisterClassW(&wc);
    g_second = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wc.lpszClassName, L"", WS_POPUP, -6000, -4000, 1400, 48, nullptr, nullptr, wc.hInstance, nullptr);
    Border date; date.Width(62); date.Height(32); auto dt = make<DateTimeIconContent>(); dt.Content(Padded(date));
    auto clock = Named<OmniButton>(L"NotificationCenterButton", View(dt, Control::PaddingProperty(), box_value(Thickness{ 4,0,4,0 })));
    auto sd = Named<Stack>(L"ShowDesktopStack", View(Border(), FrameworkElement::WidthProperty(), box_value(12.0))); sd.Width(12);
    auto row = Row(); row.Children().Append(clock); row.Children().Append(sd);
    auto frame = make<SystemTrayFrame>(); frame.VerticalContentAlignment(VerticalAlignment::Stretch); frame.Content(row); frame.HorizontalAlignment(HorizontalAlignment::Left); frame.Height(48); g_secondFrame = frame; const auto content = Content(TasksFrame(Row()), frame); Follow(content, g_second);
    g_secondSource = Hosting::DesktopWindowXamlSource(); Island(g_second, g_secondSource, content);
}

static LRESULT CALLBACK Proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_APP + 1: g_icons.Children().Append(Icon()); return 1;
    case WM_APP + 2: if (g_icons.Children().Size()) g_icons.Children().RemoveAt(g_icons.Children().Size() / 2); return 1;
    case WM_APP + 3: g_root.UpdateLayout(); return LRESULT(std::lround((w < g_zones.size() ? g_zones[w] : g_overflowIcon).ActualWidth() * 10));
    case WM_APP + 4: Build(); return 1;                                   // Windows reconstruit la barre
    case WM_APP + 5: g_lang.Text(w ? L"ENG INTL" : L"FRA"); return 1;     // changement de langue
    case WM_APP + 6: return g_icons.Children().Size();
    case WM_APP + 8: return LRESULT(g_drawn.load());
    case WM_APP + 10: Try("seconde barre", [&] { SecondBar(w != 0); }); return 1;
    case WM_APP + 11: if (!g_secondFrame) return -1; g_secondFrame.UpdateLayout(); return LRESULT(std::lround(g_secondFrame.ActualWidth() * 10));
    case WM_APP + 12: { auto old = g_icons.Children().GetAt(0); g_icons.Children().RemoveAt(0); g_icons.Children().Append(Icon()); g_icons.UpdateLayout(); return LRESULT(std::lround(g_zones[0].ActualWidth() * 10)); }   // largeur au moment même du changement
    case WM_APP + 20: {   // mesures de la barre, en dixièmes
        g_root.UpdateLayout(); const auto window = [](HWND x) { RECT r{}; GetWindowRect(x, &r); return (r.bottom - r.top) * 10; };
        const double v[] = { g_trayFrame.ActualHeight(), g_tasksFrame.ActualHeight(), g_content.ActualHeight(), IconOf(1).ActualWidth(), IconOf(g_tasks.Children().Size() - 1).ActualWidth(), g_zones[0].ActualHeight(), g_glyph.FontSize(), std::isnan(g_content.Height()) ? 0.0 : 1.0, IconOf(2).ActualHeight() };
        return w == 100 ? window(h) : w == 101 ? window(g_second) : w < std::size(v) ? LRESULT(std::lround(v[w] * 10)) : -1;
    }
    case WM_APP + 21: g_tasks.Children().Append(App()); g_tasks.UpdateLayout(); return LRESULT(std::lround(IconOf(g_tasks.Children().Size() - 1).ActualWidth() * 10));   // une application s'ouvre
    case WM_APP + 22: g_tasks.Children().RemoveAt(1); g_tasks.Children().Append(App()); g_tasks.UpdateLayout(); return LRESULT(std::lround(IconOf(g_tasks.Children().Size() - 1).ActualWidth() * 10));   // une se ferme, une autre s'ouvre
    case WM_APP + 23: g_trayFrame.Height(48); g_tasksFrame.Height(48); IconOf(1).Width(24); IconOf(1).Height(24); return 1;   // Windows remet ses tailles
    case WM_APP + 24: g_stubborn = int(w); KillTimer(h, 2); if (w == 3) SetTimer(h, 2, 10, nullptr); return 1;   // Windows remet 48 : 1 à chaque mise en page, 2 comme la vraie barre, 3 sans arrêt
    case WM_APP + 26: { const int n = g_moves; if (w) g_moves = 0; return n; }
    case WM_TIMER: if (w == 2) { if (g_stubborn != 3) KillTimer(h, 2); g_trayFrame.Height(48); g_tasksFrame.Height(48); if (g_secondFrame) g_secondFrame.Height(48); } return 0;
    case WM_APP + 25: g_stretch = w != 0; return 1;    // l'autre disposition (à la prochaine reconstruction)
    case WM_APP + 9: g_flatOut = w != 0; return 1;    // les fils agités dessinent sans pause
    case WM_APP + 7: return w ? g_alive.load() : g_wrongThread.load();    // composants détruits sur le mauvais fil / encore en mémoire
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, m, w, l);
}
int WINAPI wWinMain(HINSTANCE hi, HINSTANCE, LPWSTR cmd, int) {   // bench.exe [classe de fenêtre] [agite]
    std::wstring line = cmd, cls = line.substr(0, line.find(L' ')); const bool busy = line.find(L"agite") != std::wstring::npos;
    if (cls.empty()) cls = L"TrayBench";
    init_apartment(apartment_type::single_threaded);
    WNDCLASSW wc{}; wc.lpfnWndProc = Proc; wc.hInstance = hi; wc.lpszClassName = cls.c_str(); RegisterClassW(&wc);
    HWND h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls.c_str(), cls.c_str(), WS_POPUP, -6000, -6000, 1400, 48, nullptr, nullptr, hi, nullptr); g_window = h;
    auto manager = Hosting::WindowsXamlManager::InitializeForCurrentThread();
    Hosting::DesktopWindowXamlSource source, second{ nullptr }; g_root = Border(); Build(); Island(h, source, g_root);
    if (busy) {
        Try("second ilot", [&] { second = Hosting::DesktopWindowXamlSource(); HWND b = BusyWindow(hi); Island(b, second, t_busy); SetTimer(b, 1, 1, nullptr); });
        std::thread([hi] {   // un second fil d'affichage dans le même processus
            Try("second fil", [&] {
                init_apartment(apartment_type::single_threaded); auto m2 = Hosting::WindowsXamlManager::InitializeForCurrentThread();
                Hosting::DesktopWindowXamlSource s2; HWND b2 = BusyWindow(hi); Island(b2, s2, t_busy); SetTimer(b2, 1, 1, nullptr); Pump();
            });
        }).detach();
    }
    Pump(); return 0;
}
