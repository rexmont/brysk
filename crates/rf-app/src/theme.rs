//! Çanta palette: Windows 11 Fluent surfaces + SwiftUI-like softness
//! (rounded corners, gentle fills, calm secondary text).

use gpui_kit::*;

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Palette {
    pub dark: bool,
    /// Window background drawn over Mica (semi-transparent so the backdrop shows through).
    pub window_bg: Hsla,
    pub titlebar_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub content_bg: Hsla,
    /// Opaque surface for menus, dialogs and inputs that float over other content.
    pub card_bg: Hsla,
    /// A bar of our own with controls and text in it that no other layer backs (the Open / Save window's name row). Clear on every
    /// backdrop but glass, where it is a wash of its own: the text must not sit straight on the live screen.
    pub bar_bg: Hsla,
    /// Cards that sit on the content layer (Home tiles, preview boxes): Fluent's translucent
    /// CardBackgroundFillColorDefault, so the backdrop tint shows through like in Explorer.
    pub tile_bg: Hsla,
    pub tile_hover: Hsla,
    pub border: Hsla,
    pub divider: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub hover: Hsla,
    pub pressed: Hsla,
    pub selection: Hsla,
    pub selection_border: Hsla,
    pub tab_active: Hsla,
    pub danger: Hsla,
    /// The controls of this window are drawn the liquid way (the window shows glass, or it is a popup opened from one): see `liquid`.
    /// Set by `for_window`; `light()` and `dark()` are the classic look.
    pub liquid: bool,
    /// The Windows 7 Aero glass look: translucent blue-tinted surfaces over the blurred desktop,
    /// a glossy glass header and Windows 7 caption buttons (macOS; see `settings::aero7_active`).
    pub aero7: bool,
}

fn hex(c: u32) -> Hsla {
    rgb(c).into()
}

fn hexa(c: u32, a: f32) -> Hsla {
    let mut h: Hsla = rgb(c).into();
    h.a = a;
    h
}

/// An HSLA colour from a hue in degrees (0..360). GPUI's own `hsla` takes the hue in turns
/// (0..1) and clamps anything above it, so a `hsla(210., ...)` is red; every Aero colour is
/// written in degrees and comes through here.
pub fn hsla_deg(h: f32, s: f32, l: f32, a: f32) -> Hsla {
    hsla(h / 360., s, l, a)
}

/// The alpha of the Aero window veil and the sidebar glass for the glass strength setting
/// (0..=100): 0 is solid (nothing of the desktop shows through), 30 (the default) is the shipped
/// look, 100 is the clearest glass. Both only grow with the value.
pub fn aero_glass_veils(dark: bool, strength: u8) -> (f32, f32) {
    let v = f32::from(strength.min(100));
    let (w0, w30, w100, s0, s30, s100) = if dark {
        (0.98, 0.72, 0.26, 0.90, 0.42, 0.10)
    } else {
        (0.97, 0.78, 0.32, 0.92, 0.48, 0.12)
    };
    let lerp = |a: f32, b: f32, t: f32| a * (1.0 - t) + b * t;
    if v <= 30.0 {
        let t = v / 30.0;
        (lerp(w0, w30, t), lerp(s0, s30, t))
    } else {
        let t = (v - 30.0) / 70.0;
        (lerp(w30, w100, t), lerp(s30, s100, t))
    }
}

/// A volume's used room as the 3D pill the user asked for: a white track (soft shadow under it,
/// a thin dark rim) with a plain fill inset by two pixels - one colour, no gradient (the user:
/// "is it a gradient? remove it and go back to that black"), red when nearly full.
pub fn volume_bar(p: &Palette, frac: f32) -> Div {
    let frac = frac.clamp(0., 1.);
    let fill: Hsla = if frac > 0.9 { p.danger } else { hsla_deg(0., 0., 0.04, 1.) };
    div()
        .h(px(10.))
        .w_full()
        .rounded_full()
        .bg(linear_gradient(180., linear_color_stop(hsla_deg(0., 0., 1., 1.), 0.0), linear_color_stop(hsla_deg(0., 0., 0.93, 1.), 1.0)))
        .border_1()
        .border_color(hsla_deg(0., 0., 0., 0.55))
        .p(px(2.))
        .shadow(vec![BoxShadow::new(px(0.), px(2.), hsla_deg(0., 0., 0., 0.35)).blur_radius(px(3.))])
        .child(div().h_full().min_w(px(6.)).w(relative(frac)).rounded_full().bg(fill))
}

/// The command bar's Aero gradient: the edge colour at the top AND the bottom, the middle colour
/// in the centre (the user: "one color in the middle, the second from the middle up and from the
/// middle down"). A GPUI background has two stops, so it is two halves over the middle colour.
pub fn aero_bar_gradient(edge: u32, middle: u32) -> Div {
    let edge: Hsla = rgb(edge).into();
    let middle: Hsla = rgb(middle).into();
    let grad = |a: Hsla, b: Hsla| linear_gradient(180., linear_color_stop(a, 0.0), linear_color_stop(b, 1.0));
    div()
        .relative()
        .bg(middle)
        .child(div().absolute().top_0().left_0().right_0().h(relative(0.5)).bg(grad(edge, middle)))
        .child(div().absolute().bottom_0().left_0().right_0().h(relative(0.5)).bg(grad(middle, edge)))
}

/// The accent palette the app wears: the colour the user chose for Çanta (Settings > Appearance), else the user's Windows
/// accent palette, which is read once.
fn system_accent() -> Option<rf_win::accent::AccentPalette> {
    static WINDOWS: std::sync::OnceLock<Option<rf_win::accent::AccentPalette>> = std::sync::OnceLock::new();
    match rf_win::accent::override_color() {
        Some(c) => Some(rf_win::accent::from_color(c)),
        None => *WINDOWS.get_or_init(rf_win::accent::system_palette),
    }
}

impl Palette {
    // Fluent (Windows 11) values: chrome is Mica, content sits on one translucent layer,
    // selection is a quiet neutral fill plus an accent pill (see `selection_pill`), and the
    // accent is the user's own Windows accent color.
    pub fn light() -> Self {
        let accent = system_accent().map(|a| a.dark1()).unwrap_or(0x005FB8);
        Self {
            dark: false,
            window_bg: hexa(0xF3F3F3, 0.30),
            titlebar_bg: hexa(0xEBEBEB, 0.0),
            sidebar_bg: hexa(0xFFFFFF, 0.0),
            content_bg: hexa(0xFFFFFF, 0.50),
            card_bg: hex(0xF9F9F9),
            bar_bg: hexa(0xF9F9F9, 0.0),
            tile_bg: hexa(0xFFFFFF, 0.70),
            tile_hover: hexa(0xF9F9F9, 0.50),
            border: hexa(0x000000, 0.07),
            divider: hexa(0x000000, 0.07),
            text: hexa(0x000000, 0.90),
            text_secondary: hexa(0x000000, 0.62),
            text_tertiary: hexa(0x000000, 0.45),
            accent: hex(accent),
            accent_text: hex(0xFFFFFF),
            hover: hexa(0x000000, 0.04),
            pressed: hexa(0x000000, 0.07),
            selection: hexa(0x000000, 0.06),
            selection_border: hexa(accent, 0.55),
            tab_active: hexa(0xFFFFFF, 0.70),
            danger: hex(0xC42B1C),
            liquid: false,
            aero7: false,
        }
    }

    /// Windows 7 Aero, light: the translucent blue glass of the Aero frame over the blurred
    /// desktop, with Explorer's white content area showing a hint of the glass through it.
    /// `tint` is the user's Aero colour (Settings > Appearance); `None` is the Aero blue.
    pub fn aero_light(tint: Option<u32>) -> Self {
        let accent = system_accent().map(|a| a.dark1()).unwrap_or(0x1F6FC5);
        // a pale wash of the chosen hue for the light glass (the chosen colour itself would be too dark to read behind dark text)
        let (window_bg, sidebar_bg) = match tint {
            Some(c) => {
                let base: Hsla = rgb(c & 0xFF_FFFF).into();
                (hsla(base.h, base.s * 0.62, 0.83, 0.78), hsla(base.h, base.s * 0.55, 0.89, 0.48))
            }
            None => (hexa(0xAFD3F3, 0.78), hexa(0xD6E8F8, 0.48)),
        };
        Self {
            dark: false,
            window_bg,
            titlebar_bg: hexa(0xFFFFFF, 0.0),
            sidebar_bg,
            content_bg: hexa(0xF7FAFD, 0.86),
            card_bg: hex(0xF0F5FA),
            bar_bg: hexa(0xE8F0F9, 0.72),
            tile_bg: hexa(0xFFFFFF, 0.65),
            tile_hover: hexa(0xEAF3FC, 0.85),
            border: hexa(0x3E6288, 0.42),
            divider: hexa(0x3B5A7A, 0.20),
            text: hex(0x17212B),
            text_secondary: hexa(0x17212B, 0.68),
            text_tertiary: hexa(0x17212B, 0.46),
            accent: hex(accent),
            accent_text: hex(0xFFFFFF),
            hover: hexa(0x2F7FD8, 0.14),
            pressed: hexa(0x2F7FD8, 0.24),
            selection: hexa(0x3399FF, 0.26),
            selection_border: hexa(0x3399FF, 0.85),
            tab_active: hexa(0xFFFFFF, 0.62),
            danger: hex(0xC0392B),
            liquid: false,
            aero7: true,
        }
    }

    /// Windows 7 Aero, dark: the same glass with a dark tint (Win7's dark glass themes).
    /// `tint` is the user's Aero colour; `None` is the dark Aero navy.
    pub fn aero_dark(tint: Option<u32>) -> Self {
        let accent = system_accent().map(|a| a.light2()).unwrap_or(0x66B8FF);
        // the chosen colour itself for the window veil, a slightly lighter glass for the sidebar
        let (window_bg, sidebar_bg) = match tint {
            Some(c) => {
                let base: Hsla = rgb(c & 0xFF_FFFF).into();
                (hsla(base.h, base.s, base.l, 0.72), hsla(base.h, base.s, (base.l + 0.075).min(1.0), 0.42))
            }
            None => (hexa(0x22364B, 0.72), hexa(0x2C4763, 0.42)),
        };
        Self {
            dark: true,
            window_bg,
            titlebar_bg: hexa(0x000000, 0.0),
            sidebar_bg,
            content_bg: hexa(0x161E27, 0.85),
            card_bg: hex(0x232D38),
            bar_bg: hexa(0x1E2A38, 0.75),
            tile_bg: hexa(0xFFFFFF, 0.06),
            tile_hover: hexa(0xFFFFFF, 0.10),
            border: hexa(0x9FC6EA, 0.28),
            divider: hexa(0xFFFFFF, 0.11),
            text: hex(0xF2F6FA),
            text_secondary: hexa(0xFFFFFF, 0.72),
            text_tertiary: hexa(0xFFFFFF, 0.48),
            accent: hex(accent),
            accent_text: hex(0x0A1420),
            hover: hexa(0xFFFFFF, 0.09),
            pressed: hexa(0xFFFFFF, 0.14),
            selection: hexa(0x3399FF, 0.30),
            selection_border: hexa(0x66B8FF, 0.85),
            tab_active: hexa(0xFFFFFF, 0.14),
            danger: hex(0xFF7A6E),
            liquid: false,
            aero7: true,
        }
    }

    /// Pure black for OLED screens (issue 45): the dark palette with every surface black and opaque, the text white, and the lines
    /// and fills just bright enough to be seen on black.
    pub fn black() -> Self {
        Self {
            window_bg: hex(0x000000),
            titlebar_bg: hexa(0x000000, 0.0),
            sidebar_bg: hexa(0x000000, 0.0),
            content_bg: hex(0x000000),
            card_bg: hex(0x0A0A0A),
            bar_bg: hexa(0x000000, 0.0),
            tile_bg: hexa(0xFFFFFF, 0.04),
            tile_hover: hexa(0xFFFFFF, 0.08),
            border: hexa(0xFFFFFF, 0.14),
            divider: hexa(0xFFFFFF, 0.12),
            text: hex(0xFFFFFF),
            text_secondary: hexa(0xFFFFFF, 0.72),
            text_tertiary: hexa(0xFFFFFF, 0.50),
            hover: hexa(0xFFFFFF, 0.08),
            pressed: hexa(0xFFFFFF, 0.12),
            selection: hexa(0xFFFFFF, 0.11),
            tab_active: hexa(0xFFFFFF, 0.08),
            ..Self::dark()
        }
    }

    pub fn dark() -> Self {
        let accent = system_accent().map(|a| a.light2()).unwrap_or(0x60CDFF);
        Self {
            dark: true,
            // a neutral wash over Mica: keeps its depth but tames a strongly colored wallpaper
            // (a red desktop made the whole window look red)
            window_bg: hexa(0x202020, 0.40),
            titlebar_bg: hexa(0x1C1C1C, 0.0),
            sidebar_bg: hexa(0x000000, 0.0),
            // darker than Fluent's LayerFill (#3A3A3A 30%), close to Explorer's content pane
            // (~#1B1B1B over Mica): calmer, less desktop tint behind the files
            content_bg: hexa(0x141414, 0.45),
            card_bg: hex(0x2C2C2C),
            bar_bg: hexa(0x2C2C2C, 0.0),
            tile_bg: hexa(0xFFFFFF, 0.0512),
            tile_hover: hexa(0xFFFFFF, 0.0837),
            border: hexa(0xFFFFFF, 0.08),
            divider: hexa(0xFFFFFF, 0.07),
            text: hexa(0xFFFFFF, 0.94),
            text_secondary: hexa(0xFFFFFF, 0.70),
            text_tertiary: hexa(0xFFFFFF, 0.46),
            accent: hex(accent),
            // Fluent: text on a light accent fill is dark
            accent_text: hexa(0x000000, 0.90),
            hover: hexa(0xFFFFFF, 0.06),
            pressed: hexa(0xFFFFFF, 0.10),
            selection: hexa(0xFFFFFF, 0.085),
            selection_border: hexa(accent, 0.55),
            tab_active: hexa(0xFFFFFF, 0.06),
            danger: hex(0xFF99A4),
            liquid: false,
            aero7: false,
        }
    }

    pub fn for_window(window: &Window) -> Self {
        let mut p = Self::base(window);
        // the user's text colour, if they chose one: the theme's own stays otherwise
        if let Some(c) = crate::settings::text_color() {
            p.text = hex(c);
            p.text_secondary = hexa(c, if p.dark { 0.72 } else { 0.62 });
            p.text_tertiary = hexa(c, if p.dark { 0.48 } else { 0.45 });
        }
        p
    }

    fn base(window: &Window) -> Self {
        let dark = match crate::settings::theme_override() {
            crate::settings::ThemePref::Light => false,
            crate::settings::ThemePref::Dark | crate::settings::ThemePref::Black => true,
            crate::settings::ThemePref::System | crate::settings::ThemePref::Aero => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
        };
        // Windows 7 Aero (macOS): its own translucent palette over the blurred desktop. The pure
        // black theme stays opaque black whatever the Aero switch says.
        if cfg!(target_os = "macos") && crate::settings::aero7_active() && crate::settings::theme_override() != crate::settings::ThemePref::Black {
            let mut p = if dark { Self::aero_dark(crate::settings::aero_color()) } else { Self::aero_light(crate::settings::aero_color()) };
            // the glass strength setting moves the window veil and the sidebar's own glass
            let (w, s) = aero_glass_veils(dark, crate::settings::aero_glass());
            p.window_bg.a = w;
            p.sidebar_bg.a = s;
            // the opacity setting multiplies every glass surface (100: as the strength gives them)
            let f = f32::from(crate::settings::aero_opacity()) / 100.;
            if f < 1.0 {
                for a in [&mut p.window_bg.a, &mut p.sidebar_bg.a, &mut p.content_bg.a, &mut p.bar_bg.a] {
                    *a = (*a * f).clamp(0., 1.);
                }
            }
            return p;
        }
        let mut p = match crate::settings::theme_override() {
            crate::settings::ThemePref::Light => Self::light(),
            crate::settings::ThemePref::Dark => Self::dark(),
            crate::settings::ThemePref::Black => Self::black(),
            crate::settings::ThemePref::System | crate::settings::ThemePref::Aero => match window.appearance() {
                WindowAppearance::Dark | WindowAppearance::VibrantDark => Self::dark(),
                _ => Self::light(),
            },
        };
        if crate::settings::solid_backdrop() {
            // "Solid" material: Windows 11's plain window color instead of Mica
            p.window_bg = if p.dark { hex(0x202020) } else { hex(0xF3F3F3) };
        }
        if crate::settings::theme_override() == crate::settings::ThemePref::Black {
            // (opaque black whatever the material: no glass, no washes)
            return p;
        }
        let hwnd = crate::look::window::hwnd_of(window);
        // one place decides the look of the controls: every control asks the palette
        p.liquid = crate::glass::liquid(hwnd);
        if crate::glass::shown(hwnd) {
            // Over the glass the two washes are the veil: Mica is already a quiet, nearly opaque tone, the glass is the live screen.
            // At the strength made for Mica they hid two thirds of it in the dark theme (the user: too black), so the default is half
            // of that; the HyperGlass "surface wash" setting moves it either way.
            (p.window_bg.a, p.content_bg.a) = glass_washes(p.dark, crate::settings::hg_surface());
            p.bar_bg = Hsla { a: glass_bar_wash(crate::settings::hg_surface()), ..p.card_bg };
        }
        p
    }
}

impl Palette {
    /// The palette of a window that is MATTE whatever material the user chose: its own plain colour as the window's surface, the
    /// one the "Solid" material has. For the Open / Save window (the user, with a picture of it over a busy desktop: "aç
    /// penceresinde ... arkaplanı da mat"): it opens over another program's window, and a see-through material showed that program
    /// and the desktop through the file list.
    /// The height of the title bar in this window: the Windows 7 Aero header is a little taller so
    /// the glass and the tabs have room to breathe; every other window keeps `TITLEBAR_H`.
    pub fn titlebar_h(&self) -> Pixels {
        if self.aero7 { AERO_TITLEBAR_H } else { TITLEBAR_H }
    }

    pub fn matte(mut self) -> Self {
        self.window_bg = if self.dark { hex(0x202020) } else { hex(0xF3F3F3) };
        // A plain system-chromed window (the Open / Save picker): no Aero sheen, rim or caption
        // buttons, since the native traffic lights are shown there.
        self.aero7 = false;
        self
    }
}

/// The material a window asks Windows for: the wanted one where Windows has materials, none where it has not (`rf_win::osver`,
/// issue 24). There the palette paints the window itself (`settings::solid_backdrop`), and asking for "none" also switches off a
/// blur-behind that an earlier choice may have left on the window. A see-through window (glass, an overlay) stays what it is.
pub fn window_material(wanted: WindowBackgroundAppearance) -> WindowBackgroundAppearance {
    match wanted {
        WindowBackgroundAppearance::Transparent | WindowBackgroundAppearance::Opaque => wanted,
        _ if crate::settings::materials_available() => wanted,
        _ => WindowBackgroundAppearance::Opaque,
    }
}

/// The material of a popup (a menu, a flyout, a drop-down list): real glass when it was opened from a window that shows glass,
/// else Windows' Acrylic, else none (and then [`popup_fill`] is its surface).
pub fn popup_material(liquid: bool) -> WindowBackgroundAppearance {
    if liquid { WindowBackgroundAppearance::Transparent } else { window_material(WindowBackgroundAppearance::Blurred) }
}

/// What a popup paints behind its content on a Windows that gives it no Acrylic: the plain colour Windows 11 itself uses for a
/// flyout without transparency. `None` where the Acrylic is the surface and the popup paints nothing. Under the Aero look a menu
/// is a pane of the glass's blue (there is no Acrylic to be the surface).
pub fn popup_fill(p: &Palette) -> Option<Hsla> {
    if p.aero7 {
        return Some(menu_fill(p));
    }
    (!crate::settings::materials_available()).then(|| if p.dark { hex(0x2C2C2C) } else { hex(0xF9F9F9) })
}

/// The surface of a menu (a context menu, a bar dropdown, its submenus): Windows 7's glassy panel
/// under the Aero look, the Fluent popup colour otherwise.
pub fn menu_fill(p: &Palette) -> Hsla {
    if !p.aero7 {
        return p.card_bg;
    }
    if p.dark {
        hsla_deg(210., 0.32, 0.19, 0.97)
    } else {
        hsla_deg(208., 0.38, 0.95, 0.97)
    }
}

/// The alpha of `window_bg` and `content_bg` over a window that shows glass, for the surface value (0..=100) of the HyperGlass
/// settings. 50 is the veil the app shipped with (dark 0.18 / 0.22, light 0.20 / 0.35), 0 is no veil at all and 100 is the strength made
/// for Mica (dark 0.40 / 0.45, light 0.30 / 0.50: the values in `Palette::dark` and `light`); each side of 50 is a straight line. A
/// value above 100 counts as 100.
pub fn glass_washes(dark: bool, surface: u8) -> (f32, f32) {
    let ((w50, c50), (w100, c100)) = if dark { ((0.18, 0.22), (0.40, 0.45)) } else { ((0.20, 0.35), (0.30, 0.50)) };
    let v = f32::from(surface.min(100));
    let lerp = |a: f32, b: f32, t: f32| a * (1.0 - t) + b * t;
    if v <= 50.0 {
        let t = v / 50.0;
        (lerp(0.0, w50, t), lerp(0.0, c50, t))
    } else {
        let t = (v - 50.0) / 50.0;
        (lerp(w50, w100, t), lerp(c50, c100, t))
    }
}

/// The alpha of `Palette::bar_bg` over glass. It follows the surface value too, but never gets thin: 0.40 at 0, 0.55 at the default 50
/// and 0.70 at 100, so a bar's text is readable whatever the picture behind the glass is.
pub fn glass_bar_wash(surface: u8) -> f32 {
    0.40 + 0.30 * f32::from(surface.min(100)) / 100.0
}

/// Icon tint per file category (SwiftUI-style colored symbols).
pub fn kind_color(cat: crate::icons::Category, dark: bool) -> Hsla {
    use crate::icons::Category::*;
    let c = match cat {
        Folder => 0xF2B33D,
        Image => 0xAF52DE,
        Video => 0xFF375F,
        Audio => 0xFF9F0A,
        Archive => 0xA2845E,
        Code => 0x30B0C7,
        Document => 0x0A84FF,
        Spreadsheet => 0x30D158,
        Pdf => 0xFF453A,
        Executable => 0x8E8E93,
        Text => 0x8E8E93,
        Other => 0x8E8E93,
    };
    let mut h = hex(c);
    if !dark && matches!(cat, Folder) {
        h.l *= 0.92;
    }
    h
}

/// The selection marker shared by every list (sidebar, details, columns, menus): a short
/// rounded accent bar on the left edge of a selected row. The row must be `relative()`.
pub fn selection_pill(p: &Palette) -> Div {
    selection_pill_joined(p, false, false)
}

/// The pill of a selected row whose neighbour above or below is selected too: it reaches nearly to that edge, so that a run of
/// selected rows reads as one block while each row keeps a pill of its own to count by (a small gap between them). The user,
/// 2026-11-20: "ortadakiler birleşik gibi mi olsa ... hem bir görünür hem de sayılabilir çizgiler ile".
pub fn selection_pill_joined(p: &Palette, above: bool, below: bool) -> Div {
    let (top, bottom) = pill_insets(above, below);
    div().absolute().left(px(0.)).top(px(top)).bottom(px(bottom)).w(px(3.)).rounded_full().bg(p.accent)
}

/// How far the pill stays from the row's top and bottom: 8 px on a side with no selected neighbour, 2 px towards one.
pub fn pill_insets(above: bool, below: bool) -> (f32, f32) {
    (if above { 2. } else { 8. }, if below { 2. } else { 8. })
}

pub const RADIUS: Pixels = px(8.);
pub const RADIUS_SM: Pixels = px(6.);
/// The workspace's rounded cards (sidebar, file list, preview): the corners of the supplied design.
pub const CARD_RADIUS: Pixels = px(18.);
/// The sidebar and preview cards share one surface; the file list card is a tone lighter.
/// Dark uses the design's `#15141b` and `#1c1c25`; light has the matching soft neutrals.
pub fn side_card_bg(p: &Palette) -> Hsla {
    if p.dark { hex(0x15141b) } else { hex(0xF4F4F8) }
}
pub fn list_card_bg(p: &Palette) -> Hsla {
    if p.dark { hex(0x1c1c25) } else { hex(0xFFFFFF) }
}
pub const ROW_H: Pixels = px(30.);
pub const TITLEBAR_H: Pixels = px(40.);
/// Windows 7 Aero glass header height (title bar with the tabs; the navigation row sits under it).
/// Taller than the tabs, which sit at its bottom (like a Stack with the tabs positioned from the
/// bottom): the glass shows above them.
pub const AERO_TITLEBAR_H: Pixels = px(78.);

#[cfg(test)]
mod tests {
    use super::{glass_bar_wash, glass_washes};

    #[test]
    fn a_run_of_selected_rows_has_long_pills_with_small_gaps_and_a_lone_row_its_short_one() {
        assert_eq!(super::pill_insets(false, false), (8., 8.));
        assert_eq!(super::pill_insets(true, true), (2., 2.));
        // the gap between two pills in a run: one row's bottom and the next one's top
        let gap = super::pill_insets(false, true).1 + super::pill_insets(true, false).0;
        assert_eq!(gap, 4.);
    }

    #[test]
    fn a_bar_over_glass_always_keeps_a_wash_of_its_own() {
        assert!((glass_bar_wash(0) - 0.40).abs() < 1e-6);
        assert!((glass_bar_wash(50) - 0.55).abs() < 1e-6);
        assert!((glass_bar_wash(100) - 0.70).abs() < 1e-6);
        assert_eq!(glass_bar_wash(200), glass_bar_wash(100));
        assert!((0..=100u8).all(|v| glass_bar_wash(v) >= 0.40), "readable at every setting");
    }

    #[test]
    fn the_default_surface_is_the_shipped_veil_exactly() {
        assert_eq!(glass_washes(true, 50), (0.18, 0.22));
        assert_eq!(glass_washes(false, 50), (0.20, 0.35));
        assert_eq!(glass_washes(true, crate::settings::HG_DEFAULT[4]), (0.18, 0.22), "and 50 is what the settings default to");
    }

    #[test]
    fn the_ends_are_no_veil_and_the_mica_strength() {
        assert_eq!(glass_washes(true, 0), (0.0, 0.0));
        assert_eq!(glass_washes(false, 0), (0.0, 0.0));
        assert_eq!(glass_washes(true, 100), (0.40, 0.45));
        assert_eq!(glass_washes(false, 100), (0.30, 0.50));
        assert_eq!(glass_washes(true, 255), glass_washes(true, 100), "a value out of range counts as the end");
    }

    #[test]
    fn the_veil_only_grows_with_the_value_and_stays_a_valid_alpha() {
        for dark in [true, false] {
            let mut last = (-1.0f32, -1.0f32);
            for v in 0..=100u8 {
                let (w, c) = glass_washes(dark, v);
                assert!(w >= last.0 && c >= last.1, "dark={dark} v={v}: {w} {c} after {last:?}");
                assert!((0.0..=1.0).contains(&w) && (0.0..=1.0).contains(&c));
                last = (w, c);
            }
        }
        // a quarter of the way is half of the shipped veil, three quarters is halfway to the Mica strength
        let (w, c) = glass_washes(true, 25);
        assert!((w - 0.09).abs() < 1e-6 && (c - 0.11).abs() < 1e-6, "{w} {c}");
        let (w, c) = glass_washes(false, 75);
        assert!((w - 0.25).abs() < 1e-6 && (c - 0.425).abs() < 1e-6, "{w} {c}");
    }

    #[test]
    fn the_aero_glass_strength_is_solid_at_zero_and_clearest_at_a_hundred() {
        for dark in [true, false] {
            let (w0, s0) = super::aero_glass_veils(dark, 0);
            let (w30, s30) = super::aero_glass_veils(dark, crate::settings::AERO_GLASS_DEFAULT);
            let (w100, s100) = super::aero_glass_veils(dark, 100);
            assert!(w0 > w30 && w30 > w100 && s0 > s30 && s30 > s100, "dark={dark}: {w0} {w30} {w100} / {s0} {s30} {s100}");
            assert!(w0 > 0.95 && s0 > 0.85, "0 is solid");
            assert_eq!(super::aero_glass_veils(dark, 255), (w100, s100));
            let mut last = (2.0f32, 2.0f32);
            for v in 0..=100u8 {
                let (w, s) = super::aero_glass_veils(dark, v);
                assert!(w <= last.0 && s <= last.1 && (0.0..=1.0).contains(&w) && (0.0..=1.0).contains(&s));
                last = (w, s);
            }
        }
    }

    #[test]
    fn the_aero_colour_tints_the_glass_and_keeps_the_shipped_blue_without_one() {
        // no choice: the shipped Aero blue exactly
        let dark = super::Palette::aero_dark(None);
        assert_eq!(dark.window_bg, super::hexa(0x22364B, 0.72));
        assert_eq!(dark.sidebar_bg, super::hexa(0x2C4763, 0.42));
        let light = super::Palette::aero_light(None);
        assert_eq!(light.window_bg, super::hexa(0xAFD3F3, 0.78));
        assert_eq!(light.sidebar_bg, super::hexa(0xD6E8F8, 0.48));

        // a chosen colour is the dark window glass itself and a lighter sidebar; in the light theme it is a pale wash
        let red = Some(0xC0392B);
        let d = super::Palette::aero_dark(red);
        let want: super::Hsla = gpui_kit::rgb(0xC0392B).into();
        assert!((d.window_bg.h - want.h).abs() < 1e-4 && (d.window_bg.s - want.s).abs() < 1e-4 && (d.window_bg.l - want.l).abs() < 1e-4);
        assert!((d.window_bg.a - 0.72).abs() < 1e-6 && (d.sidebar_bg.a - 0.42).abs() < 1e-6);
        assert!((d.sidebar_bg.l - (want.l + 0.075).min(1.0)).abs() < 1e-4);
        assert!((d.sidebar_bg.h - want.h).abs() < 1e-4);
        let l = super::Palette::aero_light(red);
        assert!(l.window_bg.l > 0.8 && l.sidebar_bg.l > l.window_bg.l, "{} {}", l.window_bg.l, l.sidebar_bg.l);
        assert!((l.window_bg.h - want.h).abs() < 1e-4 && (l.sidebar_bg.h - want.h).abs() < 1e-4);
        assert!((l.window_bg.a - 0.78).abs() < 1e-6 && (l.sidebar_bg.a - 0.48).abs() < 1e-6);
        // and a different choice gives different glass
        assert!(super::Palette::aero_dark(Some(0x243F33)).window_bg != d.window_bg);
        assert!(super::Palette::aero_light(Some(0x243F33)).window_bg != l.window_bg);
    }
}

/// The display a popup of `owner` (a menu level, a flyout, a dropdown) is opened on: the owner's own.
///
/// WHY IT IS NAMED (issue 47, a 1920x1080 monitor at 100% beside a 3440x1440 one at 125%): positions are logical pixels, and on
/// Windows a monitor's logical pixels are its device pixels divided by its own scale, so the two monitors' logical ranges overlap. A
/// popup that names no display is put on the first display whose scale makes its position land on it, and a submenu meant for the
/// 100% monitor landed on the 125% one, a screen away and a quarter larger ("the menu breaks and shifts down"). The owner's
/// coordinates are its display's, so that display is the one that reads them right.
pub fn popup_display(owner: &Window, cx: &App) -> Option<DisplayId> {
    owner.display(cx).map(|d| d.id())
}
