//! Fluent (Windows 11) look: colour tokens, the system accent, fonts and egui styles.
//!
//! Token values come from WinUI's `Common_themeresources_any.xaml` (microsoft/microsoft-ui-xaml).

use crate::settings::ThemePref;
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Shadow, Stroke, TextStyle, Theme};
use std::sync::OnceLock;

/// The system accent colour and its shades, as Windows computes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Accent {
    pub light3: Color32,
    pub light2: Color32,
    pub light1: Color32,
    pub base: Color32,
    pub dark1: Color32,
    pub dark2: Color32,
}

impl Default for Accent {
    /// Windows 11's default blue.
    fn default() -> Self {
        Self {
            light3: Color32::from_rgb(0x99, 0xEB, 0xFF),
            light2: Color32::from_rgb(0x60, 0xCD, 0xFF),
            light1: Color32::from_rgb(0x00, 0x93, 0xF9),
            base: Color32::from_rgb(0x00, 0x78, 0xD4),
            dark1: Color32::from_rgb(0x00, 0x5F, 0xB8),
            dark2: Color32::from_rgb(0x00, 0x3E, 0x92),
        }
    }
}

/// `AccentPalette` registry value: 8 colours of `R G B A`, from Light3 down to Dark3.
pub fn parse_accent_palette(bytes: &[u8]) -> Option<Accent> {
    if bytes.len() < 32 {
        return None;
    }
    let c = |i: usize| Color32::from_rgb(bytes[i * 4], bytes[i * 4 + 1], bytes[i * 4 + 2]);
    Some(Accent { light3: c(0), light2: c(1), light1: c(2), base: c(3), dark1: c(4), dark2: c(5) })
}

/// The user's accent colour, read once per run.
pub fn system_accent() -> Accent {
    static ACCENT: OnceLock<Accent> = OnceLock::new();
    *ACCENT.get_or_init(|| {
        let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
        key.and_then(|k| k.get_raw_value("AccentPalette")).ok().and_then(|v| parse_accent_palette(&v.bytes)).unwrap_or_default()
    })
}

/// Fluent colour tokens for one theme. Text colours are opaque (blended over `bg_base`).
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg_base: Color32,
    pub bg_secondary: Color32,
    pub flyout: Color32,
    pub control: Color32,
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub subtle_hover: Color32,
    pub subtle_pressed: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub text_disabled: Color32,
    pub stroke_control: Color32,
    pub stroke_divider: Color32,
    pub stroke_flyout: Color32,
    /// Slider rail and the inside of checkboxes and radio buttons. egui draws those with the
    /// same outline as buttons, so they stand out by their fill rather than WinUI's strong border.
    pub fill_rail: Color32,
    pub fill_rail_hover: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_pressed: Color32,
    pub on_accent: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub caution: Color32,
    pub critical: Color32,
    pub close_hover: Color32,
}

fn white(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, a)
}

fn black(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(0, 0, 0, a)
}

fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Paints a (premultiplied) colour over an opaque one.
fn over(top: Color32, base: Color32) -> Color32 {
    let k = 1.0 - top.a() as f32 / 255.0;
    let ch = |t: u8, b: u8| (t as f32 + b as f32 * k).round().min(255.0) as u8;
    Color32::from_rgb(ch(top.r(), base.r()), ch(top.g(), base.g()), ch(top.b(), base.b()))
}

/// Accent shade at a fraction of full opacity, as WinUI does for hover / pressed.
fn fade(c: Color32, opacity: f32, base: Color32) -> Color32 {
    over(c.gamma_multiply(opacity), base)
}

pub fn palette(theme: Theme, accent: &Accent) -> Palette {
    match theme {
        Theme::Dark => {
            let base = Color32::from_rgb(0x20, 0x20, 0x20);
            Palette {
                bg_base: base,
                bg_secondary: Color32::from_rgb(0x1C, 0x1C, 0x1C),
                flyout: Color32::from_rgb(0x2C, 0x2C, 0x2C),
                control: white(0x0F),
                control_hover: white(0x15),
                control_pressed: white(0x08),
                subtle_hover: white(0x0F),
                subtle_pressed: white(0x0A),
                text: Color32::WHITE,
                text_secondary: over(white(0xC5), base),
                text_tertiary: over(white(0x87), base),
                text_disabled: over(white(0x5D), base),
                stroke_control: white(0x12),
                stroke_divider: white(0x15),
                stroke_flyout: black(0x33),
                fill_rail: white(0x40),
                fill_rail_hover: white(0x4C),
                accent: accent.light2,
                accent_hover: fade(accent.light2, 0.9, base),
                accent_pressed: fade(accent.light2, 0.8, base),
                on_accent: Color32::BLACK,
                accent_text: accent.light3,
                success: Color32::from_rgb(0x6C, 0xCB, 0x5F),
                caution: Color32::from_rgb(0xFC, 0xE1, 0x00),
                critical: Color32::from_rgb(0xFF, 0x99, 0xA4),
                close_hover: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            }
        }
        Theme::Light => {
            let base = Color32::from_rgb(0xF3, 0xF3, 0xF3);
            Palette {
                bg_base: base,
                bg_secondary: Color32::from_rgb(0xEE, 0xEE, 0xEE),
                flyout: Color32::from_rgb(0xF9, 0xF9, 0xF9),
                control: white(0xB3),
                control_hover: rgba(0xF9, 0xF9, 0xF9, 0x80),
                control_pressed: rgba(0xF9, 0xF9, 0xF9, 0x4D),
                subtle_hover: black(0x09),
                subtle_pressed: black(0x06),
                text: over(black(0xE4), base),
                text_secondary: over(black(0x9E), base),
                text_tertiary: over(black(0x72), base),
                text_disabled: over(black(0x5C), base),
                stroke_control: black(0x0F),
                stroke_divider: black(0x0F),
                stroke_flyout: black(0x0F),
                fill_rail: black(0x40),
                fill_rail_hover: black(0x4C),
                accent: accent.dark1,
                accent_hover: fade(accent.dark1, 0.9, base),
                accent_pressed: fade(accent.dark1, 0.8, base),
                on_accent: Color32::WHITE,
                accent_text: accent.dark2,
                success: Color32::from_rgb(0x0F, 0x7B, 0x0F),
                caution: Color32::from_rgb(0x9D, 0x5D, 0x00),
                critical: Color32::from_rgb(0xC4, 0x2B, 0x1C),
                close_hover: Color32::from_rgb(0xC4, 0x2B, 0x1C),
            }
        }
    }
}

/// Palette of the theme egui shows right now.
pub fn palette_of(ctx: &egui::Context) -> Palette {
    palette(ctx.theme(), &system_accent())
}

pub fn style(theme: Theme, p: &Palette) -> egui::Style {
    let mut s = egui::Style::default();
    let mut v = match theme {
        Theme::Dark => egui::Visuals::dark(),
        Theme::Light => egui::Visuals::light(),
    };
    let small = CornerRadius::same(4);
    let big = CornerRadius::same(8);
    // egui paints buttons with `weak_bg_fill`, checkboxes, radio buttons and slider rails with
    // `bg_fill`; all of them share `bg_stroke`.
    let widget = |weak: Color32, fill: Color32, stroke: Color32, fg: Color32| egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: weak,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: small,
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    };
    v.widgets.noninteractive = widget(p.bg_base, p.bg_base, p.stroke_divider, p.text);
    v.widgets.inactive = widget(p.control, p.fill_rail, p.stroke_control, p.text);
    v.widgets.hovered = widget(p.control_hover, p.fill_rail_hover, p.stroke_control, p.text);
    // egui also uses this colour for `strong()` text, so it stays the primary text colour.
    v.widgets.active = widget(p.control_pressed, p.fill_rail, p.stroke_control, p.text);
    v.widgets.open = widget(p.subtle_hover, p.fill_rail, p.stroke_control, p.text);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.hyperlink_color = p.accent_text;
    v.weak_text_color = Some(p.text_secondary);
    v.faint_bg_color = p.subtle_hover;
    v.extreme_bg_color = if theme == Theme::Dark { p.bg_secondary } else { Color32::WHITE };
    v.code_bg_color = p.control;
    v.warn_fg_color = p.caution;
    v.error_fg_color = p.critical;
    v.panel_fill = p.bg_base;
    v.window_fill = p.flyout;
    v.window_stroke = Stroke::new(1.0, p.stroke_flyout);
    v.window_corner_radius = big;
    v.menu_corner_radius = big;
    let shadow_alpha = if theme == Theme::Dark { 0x42 } else { 0x24 };
    v.window_shadow = Shadow { offset: [0, 8], blur: 16, spread: 0, color: black(shadow_alpha) };
    v.popup_shadow = Shadow { offset: [0, 8], blur: 16, spread: 0, color: black(shadow_alpha) };
    v.text_cursor.stroke = Stroke::new(1.5, p.text);
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;
    v.striped = false;
    v.slider_trailing_fill = true;
    v.interact_cursor = None;
    s.visuals = v;

    let sp = &mut s.spacing;
    sp.item_spacing = egui::vec2(8.0, 4.0);
    sp.button_padding = egui::vec2(11.0, 5.0);
    sp.menu_margin = Margin::same(4);
    sp.window_margin = Margin::same(12);
    sp.interact_size = egui::vec2(40.0, 22.0);
    // Thin overlay scrollbars in the text colour: the track only shows while dragging.
    sp.scroll = egui::style::ScrollStyle {
        foreground_color: true,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.25,
        dormant_handle_opacity: 0.35,
        active_handle_opacity: 0.5,
        interact_handle_opacity: 0.7,
        ..egui::style::ScrollStyle::thin()
    };

    s.text_styles = [
        (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Heading, FontId::new(20.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ]
    .into();
    s
}

/// Segoe UI read from the Windows fonts folder; `None` where a file is missing.
pub struct SystemFonts {
    pub regular: Option<Vec<u8>>,
    pub semibold: Option<Vec<u8>>,
}

/// Reads the fonts on a side thread so it overlaps window and GPU creation.
pub struct FontLoad(std::thread::JoinHandle<SystemFonts>);

impl FontLoad {
    pub fn start() -> Self {
        Self(std::thread::spawn(|| {
            let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
            SystemFonts { regular: std::fs::read(dir.join("segoeui.ttf")).ok(), semibold: std::fs::read(dir.join("seguisb.ttf")).ok() }
        }))
    }

    pub fn join(self) -> SystemFonts {
        self.0.join().unwrap_or(SystemFonts { regular: None, semibold: None })
    }
}

const SEMIBOLD: &str = "semibold";

/// Segoe UI in front of egui's own fonts, Phosphor icons, and a `semibold` family that
/// exists even without the system fonts (it then falls back to the regular list).
pub fn font_definitions(f: SystemFonts) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    // Light: its ~1 px strokes match Segoe Fluent Icons better than Regular at toolbar size.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Light);
    if let Some(bytes) = f.regular {
        fonts.font_data.insert("segoe-ui".into(), egui::FontData::from_owned(bytes).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe-ui".into());
    }
    let mut semibold = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(bytes) = f.semibold {
        fonts.font_data.insert("segoe-ui-semibold".into(), egui::FontData::from_owned(bytes).into());
        semibold.insert(0, "segoe-ui-semibold".into());
    }
    fonts.families.insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    fonts
}

/// Text in the semibold face (titles, section headers).
pub fn semibold(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).family(FontFamily::Name(SEMIBOLD.into()))
}

/// Installs both Fluent styles and picks the theme to show.
pub fn apply(ctx: &egui::Context, pref: ThemePref) {
    let accent = system_accent();
    for theme in [Theme::Dark, Theme::Light] {
        ctx.set_style_of(theme, style(theme, &palette(theme, &accent)));
    }
    ctx.set_theme(preference(pref, system_apps_light()));
}

/// What egui should show. "System" is resolved from the registry rather than left to winit:
/// winit asks uxtheme, whose cached flag is updated only some time after Windows announces
/// the change, so the window would stay one switch behind.
pub fn preference(pref: ThemePref, system_light: Option<bool>) -> egui::ThemePreference {
    match (pref, system_light) {
        (ThemePref::Light, _) | (ThemePref::System, Some(true)) => egui::ThemePreference::Light,
        (ThemePref::Dark, _) | (ThemePref::System, Some(false)) => egui::ThemePreference::Dark,
        (ThemePref::System, None) => egui::ThemePreference::System,
    }
}

/// Windows' "app mode": `Some(true)` for light, `None` when the value is missing.
pub fn system_apps_light() -> Option<bool> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()?;
    key.get_value::<u32, _>("AppsUseLightTheme").ok().map(|v| v != 0)
}

static SYSTEM_THEME_CHANGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Called from the window procedure when Windows announces a light / dark switch.
pub fn notify_system_theme_changed() {
    SYSTEM_THEME_CHANGED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// True once after each announced switch.
pub fn take_system_theme_change() -> bool {
    SYSTEM_THEME_CHANGED.swap(false, std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, Theme};

    /// AccentPalette of a PC with the orange accent (CA5010).
    const ORANGE: [u8; 32] = [
        0xF5, 0xC0, 0x7C, 0x00, 0xF0, 0x93, 0x46, 0x00, 0xE4, 0x60, 0x12, 0x00, 0xCA, 0x50, 0x10, 0x00, 0xB6, 0x44, 0x0E, 0x00, 0x87, 0x28,
        0x08, 0x00, 0x5C, 0x0E, 0x03, 0x00, 0x52, 0x5E, 0x54, 0x00,
    ];

    fn luminance(c: Color32) -> f32 {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }

    /// WCAG contrast ratio of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    /// Checkboxes, radio buttons and slider rails are drawn with `widgets.inactive.bg_fill`:
    /// it must show on dialogs and panels, and the check / dot (`fg_stroke`) must read on it.
    /// Scrollbars use the text colour.
    #[test]
    fn controls_are_visible_on_flyouts_and_panels() {
        for theme in [Theme::Dark, Theme::Light] {
            let p = palette(theme, &Accent::default());
            let s = style(theme, &p);
            let w = &s.visuals.widgets.inactive;
            for bg in [p.flyout, p.bg_base] {
                let fill = over(w.bg_fill, bg);
                assert!(contrast(fill, bg) >= 1.8, "{theme:?} box / rail {:.2}", contrast(fill, bg));
                assert!(contrast(w.fg_stroke.color, fill) >= 4.5, "{theme:?} mark {:.2}", contrast(w.fg_stroke.color, fill));
            }
            assert!(s.spacing.scroll.foreground_color, "{theme:?} scrollbar colour");
        }
    }

    #[test]
    fn theme_preference_follows_the_registry() {
        use egui::ThemePreference as P;
        assert_eq!(preference(ThemePref::System, Some(true)), P::Light);
        assert_eq!(preference(ThemePref::System, Some(false)), P::Dark);
        assert_eq!(preference(ThemePref::System, None), P::System);
        assert_eq!(preference(ThemePref::Light, Some(false)), P::Light);
        assert_eq!(preference(ThemePref::Dark, Some(true)), P::Dark);
    }

    #[test]
    fn font_definitions_without_system_fonts() {
        let f = font_definitions(SystemFonts { regular: None, semibold: None });
        let semibold = f.families.get(&FontFamily::Name("semibold".into())).expect("semibold family always exists");
        assert!(!semibold.is_empty());
    }

    #[test]
    fn font_definitions_with_fonts() {
        let f = font_definitions(SystemFonts { regular: Some(vec![0; 4]), semibold: Some(vec![0; 4]) });
        assert_eq!(f.families[&FontFamily::Proportional][0], "segoe-ui");
        assert_eq!(f.families[&FontFamily::Name("semibold".into())][0], "segoe-ui-semibold");
    }

    #[test]
    fn parses_accent_palette() {
        let a = parse_accent_palette(&ORANGE).expect("32 bytes");
        assert_eq!(a.base, Color32::from_rgb(0xCA, 0x50, 0x10));
        assert_eq!(a.light2, Color32::from_rgb(0xF0, 0x93, 0x46));
        assert_eq!(a.dark1, Color32::from_rgb(0xB6, 0x44, 0x0E));
        assert!(parse_accent_palette(&ORANGE[..31]).is_none());
    }

    #[test]
    fn text_contrast() {
        let orange = parse_accent_palette(&ORANGE).unwrap();
        for theme in [Theme::Dark, Theme::Light] {
            for accent in [Accent::default(), orange] {
                let p = palette(theme, &accent);
                assert!(contrast(p.text, p.bg_base) >= 7.0, "{theme:?} text");
                assert!(contrast(p.text_secondary, p.bg_base) >= 4.5, "{theme:?} secondary text");
                assert!(contrast(p.on_accent, p.accent) >= 4.5, "{theme:?} on accent {:?}", accent.base);
            }
        }
    }
}
