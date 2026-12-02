# Fluent UI and custom title bar — design

Date: 2026-12-02. Status: draft, waiting for the user's approval.

## Intent

Make 3DViewer look and feel like a standard Windows 11 app (the user pointed at the Photos app):
the File / View / Help menus and the model name move into the window title bar, the icon toolbar
stays as its own row below, and everything else follows Microsoft's Fluent design guidelines for
Windows 11 (https://learn.microsoft.com/windows/apps/design/).

## Goals

- **Custom title bar** (one row): app icon and File / View / Help menus on the left, the model name
  centred on the window, minimize / maximize / close on the right.
- **Native window behaviour is kept:** drag by the title bar, double-click to maximize, right-click
  for the system menu, Aero Snap by dragging, resize from every edge and corner, the Windows 11
  snap-layouts flyout on hovering the maximize button, the DWM shadow and rounded corners.
- **Fluent look for the rest:** Segoe UI text, WinUI colour tokens, light and dark themes that follow
  the system, the system accent colour, 4 px / 8 px corner radii, a 4 px spacing grid, Fluent-style
  menus, buttons, toggles, dialogs, scrollbars, info panel, tool panels, timeline and status bar.

## Non-goals

- Mica / Acrylic translucency (needs a transparent wgpu surface). The solid colours Windows itself
  uses when those effects are off are used instead.
- Pixel-exact WinUI controls. egui widgets are restyled through `egui::Style`; custom widgets only
  where the stock one clearly breaks the look (decided while building).
- Changing the 3D viewport itself: background settings, gizmo and overlays stay as they are.
- Alt-key menu navigation (egui has none).

## Anti-goals

- Slower start-up. Today the first frame comes in ~250 ms; fonts must not add a noticeable delay.
- Losing any window behaviour listed above, or breaking Windows 10 (it simply has no snap layouts
  and no rounded corners).
- A bigger exe: fonts come from `C:\Windows\Fonts` at run time, nothing is embedded.

## Approaches

The user chose the title-bar layout (menus and name in the title bar, toolbar as the next row) and
Fluent styling for everything else. For the title bar itself:

1. **Undecorated window + own `WM_NCHITTEST` (chosen).** `with_decorations(false)`; winit then
   keeps `WS_CAPTION | WS_SIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU`, extends the client area over the
   frame in `WM_NCCALCSIZE`, clamps the maximized window to the work area and egui-winit turns on the
   undecorated shadow. A window subclass (`SetWindowSubclass`) answers `WM_NCHITTEST`: edges and
   corners → `HTLEFT`/`HTTOPRIGHT`/…, empty title-bar space → `HTCAPTION`, the maximize button →
   `HTMAXBUTTON` (this is what shows the snap-layouts flyout). Everything stays native.
2. **Undecorated window driven only from egui** (`ViewportCommand::StartDrag` / `BeginResize`):
   no WinAPI, but no snap layouts, no system menu, hand-made resize cursors. Rejected: loses
   native behaviour the user expects from a Windows app.
3. **Keep the system title bar**, put menus in the toolbar row: simplest, but it is not what the
   user asked for.

## Design

### Title bar (`src/titlebar.rs`, new)

- Drawn in egui as the topmost panel, 40 px high (my call; Windows' minimum is 32 px, 40 px fits
  menu buttons comfortably).
- Left: the 16 px app icon, then the menus as Fluent text buttons (hover = subtle fill, 4 px radius).
- Centre: the model file name (or "3DViewer" with nothing open, "Loading …" while loading),
  centred on the window; if it would hit the menus or buttons it shifts and is cut with "…".
  Secondary text colour while the window is inactive. The OS window title (taskbar, Alt+Tab)
  stays "name — 3DViewer".
- Right: three 46 px wide caption buttons. Glyphs are painted with lines (like Windows' 10 px
  glyphs), so there is no dependency on Segoe Fluent Icons. Close hovers red `#C42B1C` with a white
  glyph; maximize shows the restore glyph when maximized.
- Each frame egui publishes, in physical client pixels, the title-bar rect, the maximize-button
  rect and the rects of interactive items in the title bar (icon, menus, minimize, close) to a
  shared state read by the subclass. Hit test, in order: resize border (not when maximized) →
  maximize button → interactive rects (`HTCLIENT`, egui handles them) → rest of the title bar
  (`HTCAPTION`) → `HTCLIENT`. The hit-test function is pure and unit-tested.
- The maximize button gets non-client mouse messages, not egui events: the subclass handles
  `WM_NCMOUSEMOVE` / `WM_NCMOUSELEAVE` (hover flag for egui to paint, with repaint request) and
  `WM_NCLBUTTONDOWN` / `WM_NCLBUTTONUP` (toggle maximize).
- egui windows (help, settings, dialogs) are kept below the title bar so a click on them never
  falls into the `HTCAPTION` area.

### Fluent theme (`src/theme.rs`, new)

- **Fonts:** `segoeui.ttf` as the proportional font (exists on Windows 10 and 11; the static file
  avoids variable-font issues), `seguisb.ttf` as a semibold family for titles and section headers.
  egui's built-in fonts stay as the fallback, Phosphor stays for icons. Read on a side thread
  started early in `main`, like the model preload, and checked with `VIEWER3D_PROFILE=1`.
- **Type ramp:** body 14 px, caption 12 px (status bar, secondary info), subtitle 20 px semibold
  (dialog titles), monospace for numbers where it is used today.
- **Colours:** WinUI theme resource values for dark and light (`Common_themeresources_any.xaml` in
  microsoft/microsoft-ui-xaml): solid background base (`#202020` / `#F3F3F3`), layer and card fills,
  control fills (default / hover / pressed / disabled), subtle fills for transparent buttons, text
  primary / secondary / tertiary / disabled, control and divider strokes, flyout fallback fill
  (`#2C2C2C` / `#F9F9F9`).
- **Accent:** read from `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent\AccentPalette`
  (dark theme uses Light2, light theme uses Dark1, as WinUI does), fallback to the default Windows
  blue. Used for checked toggles, selection, focus, slider and progress fills, links.
- **Theme:** both egui styles are set (`set_style_of(Theme::Dark | Light)`) and egui follows the
  system theme live. View → Settings gets "Theme: System / Light / Dark" (my call), stored in
  `Settings`.
- **Shapes:** 4 px radius for controls, 8 px for menus, popups, dialogs and tool panels, Fluent
  flyout shadow, 1 px strokes from the stroke tokens, thin floating scrollbars, spacing on a 4 px
  grid.

### Rest of the UI

- **Menus:** Fluent menu flyouts (8 px radius, 4 px inner padding, item hover with 4 px radius);
  shortcuts right-aligned in secondary text via `Button::shortcut_text` instead of being appended
  to the label.
- **Toolbar row:** same buttons and order; transparent buttons with subtle hover / pressed fills,
  checked toggles in accent fill with on-accent icon colour, thin dividers instead of egui
  separators. Phosphor stays (Segoe Fluent Icons has no 3D-specific glyphs and mixing sets looks
  worse); the Light variant is tried and kept only if it reads better at 18 px.
- **Info panel, timeline, status bar, tool panels, dialogs:** restyled through the theme
  (semibold section headers, secondary text for keys, caption text in the status bar, flyout look
  for floating tool panels). Content stays the same.

## Left to the builder

- Exact token values (copy from the WinUI XAML), exact sizes of menu items and toolbar buttons.
- Whether a stock egui widget (checkbox, slider, combo) needs a custom paint to look right.
- How the shared hit-test state is stored (a `Mutex`/atomics static keyed by HWND is enough; there
  is one window).

## Testing

- Unit tests: hit-test function (edges, corners, maximized, buttons, caption), accent palette
  parsing, theme token sanity (text/background contrast).
- Manual, with screenshots: dark and light theme, active and inactive window, restored and
  maximized, long file name, no model, menus open, every dialog; drag, double-click, Snap, snap
  layouts, resize from all edges; start-up time with `VIEWER3D_PROFILE=1` before and after.
