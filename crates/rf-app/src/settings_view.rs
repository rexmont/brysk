//! Settings page (Location::Settings), laid out like Files: a navigation column on the left,
//! one page of cards on the right. Every card is one setting: icon, title, optional
//! description, and its control (a switch, a drop-down that opens our Acrylic menu, buttons) —
//! or an expander with child settings.

use std::collections::HashSet;

use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[cfg(windows)]
use gpui_windows::hybrid;

use crate::fluent_menu::{self, Item, Menu, MenuIcon};
use crate::select_box::{Choice, select_box};
use crate::i18n::Lang;
use crate::settings::{
    self, AnimPref, BackdropPref, ClickPref, DatePref, DefaultView, DeletePref, IdePref, Settings, StartupPref, ThemePref,
};
#[cfg(windows)]
use crate::settings::RendererPref;
use crate::t;
use crate::look::config::LookSettings;
use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    General,
    Appearance,
    Dock,
    Desktop,
    Layout,
    Files,
    FileTypes,
    Actions,
    Tags,
    Look,
    Dev,
    Advanced,
    Speed,
    Organizer,
    About,
}

const PAGES: [(Page, L, &str); 15] = [
    (Page::General, L::Settings, "Genel"),
    (Page::Appearance, L::Palette, "Görünüm"),
    (Page::Dock, L::PanelBottom, "Dock"),
    (Page::Desktop, L::Monitor, "Masaüstü"),
    (Page::Layout, L::LayoutGrid, "Sayfa düzeni"),
    (Page::Files, L::Folder, "Dosyalar ve klasörler"),
    (Page::FileTypes, L::FileType, "Dosya türleri"),
    (Page::Actions, L::Keyboard, "Eylemler"),
    (Page::Tags, L::Tag, "Etiketler"),
    (Page::Look, L::Eye, "DirectLook"),
    (Page::Dev, L::SquareTerminal, "Geliştirici araçları"),
    (Page::Advanced, L::Wrench, "Gelişmiş"),
    (Page::Speed, L::Gauge, "Hız testi"),
    (Page::Organizer, L::WandSparkles, "Dosya düzenleyici"),
    (Page::About, L::Info, "Hakkında"),
];

/// The pages that are experimental: marked with a small "Deneysel" pill in the page list and "(deneysel)" in their title. The mark is
/// NOT part of the page name in [`PAGES`], so the search and the translations still know the pages as "Dock" and "Masaüstü".
fn experimental(page: Page) -> bool {
    matches!(page, Page::Dock | Page::Desktop)
}

/// The heading of a page: its name, and "(deneysel)" after it for an experimental page.
fn page_title(page: Page, name: &str) -> String {
    if experimental(page) { format!("{name} ({})", t!("deneysel")) } else { name.to_string() }
}

/// Whether this build has the page at all. The dock, the desktop it draws, the speed test and the folder organizer are parts of the
/// Windows build (`rf-mac` keeps only the names so the code compiles): on macOS they are left out of the page list and the search
/// rather than offered as a page that says it does nothing.
fn page_available(page: Page) -> bool {
    cfg!(windows) || !matches!(page, Page::Dock | Page::Desktop | Page::Speed | Page::Organizer)
}

/// The quiet pill next to an experimental page's name in the page list (the same for every such page).
fn experimental_pill(p: &Palette) -> Div {
    div().px(px(6.)).py(px(1.)).rounded_full().border_1().border_color(p.border).text_size(px(10.)).text_color(p.text_secondary).child(t!("Deneysel"))
}

/// Which page is shown and which expanders are open (kept while the app runs).
struct Ui {
    page: Page,
    open: HashSet<&'static str>,
    /// The search box above the pages (made at the first draw: it needs a window).
    search: Option<Entity<gpui_kit::component::input::InputState>>,
    /// One focus handle per HyperGlass slider (made at the first draw, kept so the arrow keys have something to be focused on).
    hg_focus: Vec<FocusHandle>,
    /// How wide the Settings pane was at its last paint, logical px (0: not painted yet). The list of pages is drawn as a strip of
    /// icons when the pane is narrow ([`nav_is_strip`]).
    pane_w: f32,
    /// Bumped when another page is opened: the page's scroll container gets a new id, so the
    /// new page starts at the top instead of inheriting the old page's offset.
    scroll_gen: u64,
    scroll: ScrollHandle,
    reveal: Option<SettingReveal>,
    reveal_gen: u64,
    reveal_pending: bool,
}
impl Global for Ui {}

/// The pane's width under which the list of pages is a strip of icons, and the widths of the list in its two forms.
const NAV_STRIP_BELOW: f32 = 640.0;
const NAV_W: f32 = 232.0;
const NAV_STRIP_W: f32 = 60.0;

/// Whether the list of pages is drawn as a strip of icons: the pane is narrow, and the full list (232 px) would leave the settings
/// themselves a column too thin to read (the user's pictures: the app's sidebar and this list took 464 px of a 736 px window, and the
/// settings had 200). A pane that has not been measured yet gets the full list.
pub(crate) fn nav_is_strip(pane_w: f32) -> bool {
    pane_w > 0.0 && pane_w < NAV_STRIP_BELOW
}

fn ui(cx: &mut App) -> &mut Ui {
    if !cx.has_global::<Ui>() {
        cx.set_global(Ui { page: Page::General, open: HashSet::new(), search: None, hg_focus: Vec::new(), pane_w: 0.0, scroll_gen: 0, scroll: ScrollHandle::new(), reveal: None, reveal_gen: 0, reveal_pending: false });
    }
    cx.global_mut::<Ui>()
}

/// A setting found while every page is built for the search: its texts and where it is.
#[derive(Debug, Clone, PartialEq)]
struct Found {
    title: String,
    desc: Option<String>,
    page: Page,
    /// The expander it is inside (opened when the result is picked).
    expander: Option<&'static str>,
}

#[derive(Clone)]
struct SettingReveal {
    title: String,
    anchor: ScrollAnchor,
    generation: u64,
}

thread_local! {
    /// Some while the pages are being built to list their settings (see [`collect`]).
    static COLLECT: std::cell::RefCell<Option<Vec<Found>>> = const { std::cell::RefCell::new(None) };
    static COLLECT_AT: std::cell::Cell<(Page, Option<&'static str>)> = const { std::cell::Cell::new((Page::General, None)) };
    static DRAW_REVEAL: std::cell::RefCell<Option<SettingReveal>> = const { std::cell::RefCell::new(None) };
}

fn reveal_setting(row: Div, title: &str, p: &Palette) -> Div {
    let reveal = DRAW_REVEAL.with(|r| r.borrow().as_ref().filter(|r| r.title == title).cloned());
    let Some(reveal) = reveal else { return row };
    let accent = p.accent;
    row.relative().child(
        div().id(("settings-reveal", reveal.generation as usize)).absolute().inset_0()
            .anchor_scroll(Some(reveal.anchor)).rounded(theme::RADIUS_SM)
            .bg(accent).border_1().border_color(accent)
            .with_animation("fade", Animation::new(std::time::Duration::from_millis(1800)), |d, t| {
                d.opacity(reveal_opacity(t))
            }),
    )
}

fn reveal_opacity(progress: f32) -> f32 {
    0.18 * (1. - ((progress - 0.25) / 0.75).clamp(0., 1.))
}

fn collecting() -> bool {
    COLLECT.with(|c| c.borrow().is_some())
}

/// Notes a setting's texts (the card and row builders call it; a no-op outside a search).
fn note_setting(title: &str, desc: Option<&str>) {
    COLLECT.with(|c| {
        if let Some(list) = c.borrow_mut().as_mut() {
            let (page, expander) = COLLECT_AT.with(|a| a.get());
            list.push(Found { title: title.to_string(), desc: desc.map(str::to_string), page, expander });
        }
    });
}

/// The settings whose title or description has every word of `query` (case-insensitive).
fn matching(all: Vec<Found>, query: &str) -> Vec<Found> {
    let words: Vec<String> = query.split_whitespace().map(rf_core::entry::fold_case).collect();
    let mut seen = HashSet::new();
    all.into_iter()
        .filter(|f| {
            // (the English name too, in any other language: a setting known from an English issue or changelog)
            let desc = f.desc.as_deref().unwrap_or("");
            let english = [crate::i18n::english_of(&f.title), crate::i18n::english_of(desc)];
            let text = rf_core::entry::fold_case(&format!(
                "{} {} {}",
                f.title,
                desc,
                english.iter().flatten().copied().collect::<Vec<_>>().join(" ")
            ));
            !words.is_empty() && words.iter().all(|w| text.contains(w.as_str()))
        })
        // (a setting drawn twice on a page is one result)
        .filter(|f| seen.insert((f.title.clone(), f.page as u8)))
        .collect()
}

/// Every setting of every page: the pages are built once with the builders noting their texts.
fn collect(p: &Palette, s: &Settings, cx: &mut App) -> Vec<Found> {
    COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
    for (page, _, _) in PAGES {
        if !page_available(page) {
            continue;
        }
        COLLECT_AT.with(|a| a.set((page, None)));
        let _ = build_page(page, p, s, cx);
    }
    COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default()
}

/// A page that only the Windows build has (the dock, the desktop it draws, the speed test and the folder organizer): said in one
/// line rather than showing switches that do nothing. The page list leaves these pages out on other platforms; this is what a
/// direct link (for example a launch argument) shows.
#[cfg(not(windows))]
fn not_on_mac(p: &Palette) -> Vec<AnyElement> {
    vec![
        v_flex()
            .p_6()
            .child(div().text_sm().text_color(p.text_secondary).child(t!("Bu sayfa Windows'a özgüdür; macOS sürümünde yok.")))
            .into_any_element(),
    ]
}

fn build_page(page: Page, p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    match page {
        Page::General => general(p, s, cx),
        Page::Appearance => appearance(p, s, cx),
        #[cfg(windows)]
        Page::Dock => {
            let size = crate::dock::size_slider::control(p, s, cx);
            // a part of the dock that could not start tells the page so (a look in the background; not while the search builds pages)
            if !collecting() {
                crate::dock::parts_status::poll(cx);
            }
            // (the weather-from-position card is part of the page, directly under the weather city's row: `dock_page::page`)
            crate::dock_page::page(p, s, Some(size))
        }
        #[cfg(not(windows))]
        Page::Dock => not_on_mac(p),
        #[cfg(windows)]
        Page::Desktop => crate::desktop_page::page(p, s),
        #[cfg(not(windows))]
        Page::Desktop => not_on_mac(p),
        Page::Layout => layout(p, s, cx),
        Page::Files => files(p, s, cx),
        Page::FileTypes => crate::open_rules_page::page(p, s),
        Page::Actions => actions(p, cx),
        Page::Tags => tags(p, cx),
        Page::Look => look(p, s, cx),
        Page::Dev => dev(p, s, cx),
        Page::Advanced => advanced(p, s, cx),
        #[cfg(windows)]
        Page::Speed => crate::bench_view::page(p, cx),
        #[cfg(not(windows))]
        Page::Speed => not_on_mac(p),
        #[cfg(windows)]
        Page::Organizer => crate::organizer::page::page(p, cx),
        #[cfg(not(windows))]
        Page::Organizer => not_on_mac(p),
        Page::About => about(p, cx),
    }
}

pub fn open_page(page: Page, cx: &mut App) {
    let u = ui(cx);
    u.reveal = None;
    u.reveal_pending = false;
    if u.page != page {
        u.page = page;
        u.scroll_gen = u.scroll_gen.wrapping_add(1);
        u.scroll = ScrollHandle::new();
    }
}

// ---------------------------------------------------------------- controls

/// A Windows 11 switch with its state word ("Açık"/"Kapalı") on the left. Over glass the track and the thumb are the liquid ones
/// (`liquid::switch_track`); the word and the click are the same.
pub(crate) fn switch(id: impl Into<ElementId>, p: &Palette, on: bool, toggle: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    let id: ElementId = id.into();
    let track: AnyElement = if p.liquid {
        crate::liquid::switch_track(id, p, on, false, toggle)
    } else {
        let knob = if on { p.accent_text } else { p.text_secondary };
        h_flex()
            .id(id)
            .w(px(40.))
            .h(px(20.))
            .px(px(3.))
            .items_center()
            .rounded_full()
            .border_1()
            // Tab reaches the switch, Enter / Space flips it
            .tab_index(0)
            .when(on, |d| d.bg(p.accent).border_color(p.accent).justify_end())
            .when(!on, |d| d.border_color(p.text_secondary).hover(|s| s.bg(p.hover)))
            .child(div().size(px(12.)).rounded_full().bg(knob))
            .on_click(move |_, window, cx| toggle(window, cx))
            .into_any_element()
    };
    h_flex()
        .gap_3()
        .items_center()
        .child(div().text_sm().text_color(p.text_secondary).child(if on { t!("Açık") } else { t!("Kapalı") }))
        .child(track)
        .into_any_element()
}

/// Switch bound to a boolean setting.
pub(crate) fn sw(id: &'static str, p: &Palette, on: bool, set: fn(&mut Settings, bool)) -> AnyElement {
    switch(id, p, on, move |_, cx| settings::update(cx, |s| set(s, !on)))
}

/// A button showing the current value; clicking opens the choices in our menu.
pub(crate) fn dropdown<T: Copy + PartialEq + 'static>(id: &'static str, p: &Palette, current: T, options: Vec<(T, String)>, set: fn(&mut Settings, T)) -> AnyElement {
    let label = options.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    select_box(id, p, label, move |_| {
        options.iter().map(|(v, l)| {
            let v = *v;
            Choice::new(l.clone(), v == current, move |_, cx| settings::update(cx, |s| set(s, v)))
        }).collect()
    })
}

pub(crate) fn button(id: impl Into<ElementId>, p: &Palette, label: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    div()
        .id(id)
        .h(px(32.))
        .px_4()
        .flex()
        .items_center()
        .rounded(theme::RADIUS_SM)
        .bg(p.hover)
        .border_1()
        .border_color(p.border)
        .text_sm()
        .cursor_pointer()
        // Tab reaches the button, Enter / Space presses it
        .tab_index(0)
        .hover(|s| s.bg(p.pressed))
        .active(|s| s.opacity(0.8))
        .child(label.into())
        .on_click(move |_, window, cx| run(window, cx))
        .into_any_element()
}

// ---------------------------------------------------------------- layout pieces

/// The shortcut hints a few rows show. On macOS the native Command/Control conventions are the ones the app binds; the
/// Explorer-style Ctrl keys still work, but a Windows hint would be the wrong thing to teach there.
#[cfg(target_os = "macos")]
const HINT_TOOLBAR: &str = "Cmd+Shift+B";
#[cfg(not(target_os = "macos"))]
const HINT_TOOLBAR: &str = "Ctrl+Shift+B";
#[cfg(target_os = "macos")]
const HINT_PREVIEW: &str = "Cmd+Option+P";
#[cfg(not(target_os = "macos"))]
const HINT_PREVIEW: &str = "Alt+P";
#[cfg(target_os = "macos")]
const HINT_HIDDEN: &str = "Cmd+Shift+.";
#[cfg(not(target_os = "macos"))]
const HINT_HIDDEN: &str = "Ctrl+H";

/// The narrowest a setting's words (its title and the line under it) are drawn, logical px.
///
/// WHY (the user, with two pictures of the General page in a narrow window: "uygulamada çok yerde responsive problemi var", "şuraya
/// bak. böyle olur mu hiç?"). A setting's row was: picture, words, control, side by side, and the words were what gave way: the
/// control kept its width (a list is never narrower than 180 px), so in a narrow window the words were pressed into a column one
/// letter wide and a title stood letter under letter. Now the words never go under this width. When the row has no room for the words
/// and the control side by side, the CONTROL goes to a line of its own under them ([`beside`]), as a form does on a narrow page.
pub(crate) const WORDS_MIN: f32 = 120.0;

/// A setting's control, placed after its words: it keeps its own width, stays at the right end, and wraps to a line of its own when
/// the row is too narrow for both (the row is a wrapping one). It is never wider than the row.
pub(crate) fn beside(control: AnyElement) -> Div {
    h_flex().flex_shrink_0().max_w_full().ml_auto().child(control)
}

pub(crate) fn card_body(p: &Palette, icon: L, title: SharedString, desc: Option<SharedString>, control: Option<AnyElement>) -> Div {
    note_setting(&title, desc.as_deref());
    let target_title = title.clone();
    h_flex()
        .min_h(px(64.))
        .px_4()
        .py_3()
        .gap_x_4()
        .gap_y_2()
        .items_center()
        .flex_wrap()
        .child(
            // (the picture and the words stay together: it is the control that wraps)
            h_flex()
                .flex_1()
                .min_w(px(WORDS_MIN + 34.))
                .gap_4()
                .items_center()
                .child(Icon::new(icon).size(px(18.)).flex_shrink_0().text_color(p.text))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(div().text_sm().child(title))
                        .children(desc.map(|d| div().text_xs().text_color(p.text_secondary).child(d))),
                ),
        )
        .children(control.map(beside))
        .map(|row| reveal_setting(row, &target_title, p))
}

pub(crate) fn shell(p: &Palette) -> Div {
    v_flex().w_full().rounded(theme::RADIUS).bg(p.hover).border_1().border_color(p.border)
}

/// One setting row.
pub(crate) fn card(p: &Palette, icon: L, title: &str, desc: Option<&str>, control: AnyElement) -> AnyElement {
    shell(p)
        .child(card_body(p, icon, title.to_string().into(), desc.map(|d| d.to_string().into()), Some(control)))
        .into_any_element()
}

/// A card that opens to show `children` (state kept per `key`).
fn expander(key: &'static str, p: &Palette, icon: L, title: &str, desc: Option<&str>, control: Option<AnyElement>, children: impl FnOnce() -> Vec<AnyElement>, cx: &mut App) -> AnyElement {
    let open = ui(cx).open.contains(key);
    let chevron = div()
        .id(SharedString::from(format!("exp-chev-{key}")))
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme::RADIUS_SM)
        .hover(|s| s.bg(p.pressed))
        .child(Icon::new(if open { L::ChevronUp } else { L::ChevronDown }).size(px(14.)))
        .on_click(move |_, window, cx| {
            let u = ui(cx);
            if !u.open.remove(key) {
                u.open.insert(key);
            }
            window.refresh();
        });
    let header_control = h_flex().gap_2().items_center().children(control).child(chevron).into_any_element();
    let body = card_body(p, icon, title.to_string().into(), desc.map(|d| d.to_string().into()), Some(header_control));
    // (a search looks inside closed expanders too)
    let kids = if open || collecting() {
        let at = COLLECT_AT.with(|a| a.get());
        COLLECT_AT.with(|a| a.set((at.0, Some(key))));
        let kids = children();
        COLLECT_AT.with(|a| a.set(at));
        Some(kids)
    } else {
        None
    };
    shell(p).child(body).when_some(kids.filter(|_| open), |d, kids| d.child(div().h(px(1.)).bg(p.divider)).child(v_flex().py_1().children(kids))).into_any_element()
}

/// A child row inside an expander (no icon, indented like Files).
fn sub(p: &Palette, title: &str, desc: Option<&str>, control: AnyElement) -> AnyElement {
    note_setting(title, desc);
    h_flex()
        .min_h(px(48.))
        .pl(px(56.))
        .pr_4()
        .py_2()
        .gap_x_4()
        .gap_y_2()
        .items_center()
        .flex_wrap()
        .child(
            v_flex()
                .flex_1()
                .min_w(px(WORDS_MIN))
                .child(div().text_sm().child(title.to_string()))
                .children(desc.map(|d| div().text_xs().text_color(p.text_secondary).child(d.to_string()))),
        )
        .child(beside(control))
        .map(|row| reveal_setting(row, title, p))
        .into_any_element()
}

pub(crate) fn section(p: &Palette, title: &str) -> AnyElement {
    div().pt_5().pb_1().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(title.to_string()).into_any_element()
}

fn link_row(p: &Palette, id: &'static str, icon: L, title: &str, desc: Option<&str>, run: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    shell(p)
        .id(id)
        .hover(|s| s.bg(p.pressed))
        .on_click(move |_, window, cx| run(window, cx))
        .child(card_body(
            p,
            icon,
            title.to_string().into(),
            desc.map(|d| d.to_string().into()),
            Some(Icon::new(L::SquareArrowOutUpRight).size(px(14.)).text_color(p.text_secondary).into_any_element()),
        ))
        .into_any_element()
}

// ---------------------------------------------------------------- page

/// `lens_owner`: this page owns the window's settings lens (see `FolderView::lens_owner`); only then is the selected entry glass.
pub fn render(p: &Palette, window: &mut Window, cx: &mut App, lens_owner: bool) -> AnyElement {
    use gpui_kit::component::input::{Input, InputState};
    let page = ui(cx).page;
    let s = cx.global::<Settings>().clone();
    let search = match ui(cx).search.clone() {
        Some(e) => e,
        None => {
            let e = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Ayarlarda ara")));
            // typing redraws the page (the box is not part of a view of its own)
            cx.observe(&e, |_, cx| cx.refresh_windows()).detach();
            ui(cx).search = Some(e.clone());
            e
        }
    };
    let query = search.read(cx).value().trim().to_string();
    // In a narrow pane the list of pages is a strip of icons (each with its name as a tip), so that the settings keep a readable
    // width; the title and the search box are the full list's.
    let strip = nav_is_strip(ui(cx).pane_w);
    // (scrolls: the pages need more than the 420 px the window may be as low as)
    let mut nav = v_flex().id("settings-nav").w(px(if strip { NAV_STRIP_W } else { NAV_W })).flex_shrink_0().h_full().overflow_y_scroll().px_3().pt_5().gap_0p5();
    if !strip {
        nav = nav.child(div().px_2().pb_3().text_xl().font_weight(FontWeight::SEMIBOLD).child(t!("Ayarlar"))).child(
            h_flex()
                .h(px(32.))
                .mb_2()
                .px_2()
                .gap_1()
                .items_center()
                .rounded(theme::RADIUS_SM)
                .bg(p.hover)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(L::Search).size(px(14.)).flex_shrink_0().text_color(p.text_secondary))
                .child(Input::new(&search).appearance(false).cleanable(true)),
        );
    }
    // Over glass the selected entry is a lens the engine draws behind the scene (slot 1): no fill and no accent bar, a probe that
    // reports the row's place on every paint instead. The page is only built for the active tab; the workspace names the one pane that
    // owns the lens and takes the lens out when no pane does.
    let lens = lens_owner && crate::glass::shown(crate::look::window::hwnd_of(window));
    for (i, (pg, icon, label)) in PAGES.iter().copied().filter(|(pg, _, _)| page_available(*pg)).enumerate() {
        let on = pg == page;
        nav = nav.child(
            h_flex()
                .id(("set-nav", i))
                .h(px(36.))
                .when(!strip, |d| d.px_3())
                .when(strip, |d| {
                    let tip: SharedString = crate::i18n::t(label).into();
                    d.justify_center().tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                })
                .gap_3()
                .items_center()
                .relative()
                .rounded(theme::RADIUS_SM)
                .text_sm()
                .when(on && !lens, |d| d.bg(p.selection).child(theme::selection_pill(p)))
                .when(on && lens && crate::glass::lens_phase(crate::look::window::hwnd_of(window), crate::glass::SLOT_SETTINGS) != crate::glass::LensPhase::Rest, |d| {
                    d.child(crate::glass::lens_stand_in(p.dark, 36.))
                })
                .when(on && lens, |d| d.child(crate::glass::lens_probe(crate::glass::SLOT_SETTINGS, crate::glass::key_of(&i))))
                .when(!on, |d| d.hover(|s| s.bg(p.hover)))
                .child(Icon::new(icon).size(px(16.)).text_color(if on { p.accent } else { p.text_secondary }))
                .when(!strip, |d| d.child(h_flex().gap_2().items_center().child(crate::i18n::t(label)).when(experimental(pg), |d| d.child(experimental_pill(p)))))
                .on_click({
                    let search = search.clone();
                    move |_, window, cx| {
                        open_page(pg, cx);
                        // (a page picked by hand ends the search)
                        search.update(cx, |s, cx| s.set_value("", window, cx));
                        window.refresh();
                    }
                }),
        );
    }
    let (title, body): (String, Vec<AnyElement>) = if query.is_empty() {
        DRAW_REVEAL.with(|r| *r.borrow_mut() = ui(cx).reveal.clone());
        let body = build_page(page, p, &s, cx);
        DRAW_REVEAL.with(|r| *r.borrow_mut() = None);
        let u = ui(cx);
        if std::mem::take(&mut u.reveal_pending) && let Some(reveal) = u.reveal.clone() {
            reveal.anchor.scroll_to(window, cx);
        }
        (PAGES.iter().find(|x| x.0 == page).map(|x| page_title(x.0, crate::i18n::t(x.2))).unwrap_or_default(), body)
    } else {
        let found = matching(collect(p, &s, cx), &query);
        let mut rows: Vec<AnyElement> = Vec::new();
        if found.is_empty() {
            rows.push(div().py_4().text_sm().text_color(p.text_secondary).child(t!("Eşleşen ayar yok")).into_any_element());
        }
        for (i, f) in found.into_iter().enumerate() {
            let (pg, key) = (f.page, f.expander);
            let page_label = PAGES.iter().find(|x| x.0 == pg).map(|x| crate::i18n::t(x.2)).unwrap_or_default();
            let search = search.clone();
            let target_title = f.title.clone();
            rows.push(
                shell(p)
                    .id(("set-found", i))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.pressed))
                    .on_click(move |_, window, cx| {
                        open_page(pg, cx);
                        if let Some(k) = key {
                            ui(cx).open.insert(k);
                        }
                        let u = ui(cx);
                        u.reveal_gen = u.reveal_gen.wrapping_add(1);
                        u.reveal = Some(SettingReveal { title: target_title.clone(), anchor: ScrollAnchor::for_handle(u.scroll.clone()), generation: u.reveal_gen });
                        u.reveal_pending = true;
                        search.update(cx, |s, cx| s.set_value("", window, cx));
                        window.refresh();
                    })
                    .child(
                        h_flex()
                            .min_h(px(52.))
                            .px_4()
                            .py_2()
                            .gap_4()
                            .items_center()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(div().text_sm().child(f.title))
                                    .children(f.desc.map(|d| div().text_xs().text_color(p.text_secondary).child(d))),
                            )
                            .child(div().flex_shrink_0().text_xs().text_color(p.text_secondary).child(page_label))
                            .child(Icon::new(L::ChevronRight).size(px(14.)).flex_shrink_0().text_color(p.text_secondary)),
                    )
                    .into_any_element(),
            );
        }
        (t!("Arama sonuçları").to_string(), rows)
    };
    h_flex()
        .size_full()
        .relative()
        // (the pane's own width, measured at paint: when it crosses the limit the pane is drawn again with the other form of the list)
        .child(
            canvas(
                move |bounds, _, cx| {
                    let w = f32::from(bounds.size.width);
                    let u = ui(cx);
                    if (u.pane_w - w).abs() > 0.5 {
                        let was = nav_is_strip(u.pane_w);
                        u.pane_w = w;
                        if nav_is_strip(w) != was {
                            // (after this paint: a window that is being drawn does not take a request to be drawn again)
                            cx.defer(|cx| cx.refresh_windows());
                        }
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(nav)
        .child(
            // A new page (and returning to an earlier one) starts at the top: the scroll
            // container's id carries the page generation, so it cannot inherit the offset.
            div().id(("settings-page", ui(cx).scroll_gen as usize)).flex_1().min_w_0().h_full().overflow_y_scroll().track_scroll(&ui(cx).scroll).child(
                v_flex()
                    .w_full()
                    .max_w(px(980.))
                    .px_6()
                    .pt_5()
                    .pb_8()
                    .gap_2()
                    .child(div().pb_2().text_xl().font_weight(FontWeight::SEMIBOLD).child(title))
                    .children(body),
            ),
        )
        .into_any_element()
}

/// Quick search: on/off, its shortcut (recorded like the keyboard shortcuts), web engine,
/// bookmarks.
fn quick_search_cards(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    let capture = crate::quick_search::CAPTURE_ACTION;
    let waiting = crate::keymap_editor::capturing(cx).as_deref() == Some(capture);
    let shown: SharedString = if waiting { t!("Tuşlara basın…").into() } else { crate::keymap_editor::pretty_hotkey(&s.quick_search_keys).into() };
    let keys_desc = match crate::quick_search::problem() {
        Some(rf_win::hotkey::HotkeyError::Taken) if s.quick_search => t!("Bu kısayolu başka bir uygulama kullanıyor (ChatGPT, Gemini, PowerToys…): başka bir kısayol seçin"),
        Some(rf_win::hotkey::HotkeyError::Invalid) if s.quick_search => {
            if cfg!(target_os = "macos") {
                t!("Bu kısayol kullanılamıyor: Ctrl, Alt, Shift ya da Cmd ile bir tuş seçin")
            } else {
                t!("Bu kısayol kullanılamıyor: Ctrl, Alt, Shift ya da Win ile bir tuş seçin")
            }
        }
        _ => t!("Değiştirmek için tıklayıp yeni tuşlara basın"),
    };
    let warn = s.quick_search && crate::quick_search::problem().is_some();
    let pill = div()
        .id("qs-keys")
        .px_3()
        .py_1()
        .rounded(px(4.))
        .border_1()
        .border_color(if warn { p.danger } else { p.border })
        .text_sm()
        .cursor_pointer()
        .text_color(if waiting { p.accent } else { p.text })
        .hover(|d| d.bg(p.pressed))
        .when(waiting, |d| d.bg(p.selection))
        .child(shown)
        .on_click(move |_, window, cx| {
            crate::keymap_editor::start(capture.to_string(), cx);
            window.refresh();
        })
        .into_any_element();
    let qs_desc = if s.run_in_background {
        t!("Her yerden kısayolla: uygulamalar, dosyalar, klasörler, yer imleri ve web")
    } else {
        t!("Her yerden kısayolla: uygulamalar, dosyalar, klasörler, yer imleri ve web. Pencere kapalıyken de çalışması için Gelişmiş'te arka planda çalışmayı açın")
    };
    vec![
        section(p, "HyperSearch"),
        card(p, L::Search, "HyperSearch", Some(qs_desc), sw("quick-search", p, s.quick_search, |s, v| s.quick_search = v)),
        card(p, L::Keyboard, t!("Kısayol"), Some(keys_desc), pill),
        card(
            p,
            L::Globe,
            t!("Web araması"),
            None,
            dropdown(
                "web-search",
                p,
                s.web_search,
                vec![
                    (crate::settings::WebSearch::Google, "Google".into()),
                    (crate::settings::WebSearch::Bing, "Bing".into()),
                    (crate::settings::WebSearch::DuckDuckGo, "DuckDuckGo".into()),
                    (crate::settings::WebSearch::Yandex, "Yandex".into()),
                ],
                |s, v| s.web_search = v,
            ),
        ),
        card(
            p,
            L::Bookmark,
            t!("Chrome ve Edge yer imlerini de ara"),
            Some(t!("Yer imleri bu bilgisayarda okunur, hiçbir yere gönderilmez")),
            sw("qs-bookmarks", p, s.quick_search_bookmarks, |s, v| s.quick_search_bookmarks = v),
        ),
        card(
            p,
            L::Clock,
            t!("Boşken son kullanılanları göster"),
            Some(t!("Kapalıyken HyperSearch bir şey yazılana kadar boş açılır")),
            sw("qs-recent", p, s.quick_search_recent, |s, v| s.quick_search_recent = v),
        ),
    ]
}

fn general(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    let mut v = vec![
        card(
            p,
            L::Languages,
            t!("Dil"),
            None,
            dropdown(
                "lang",
                p,
                s.language,
                std::iter::once((Lang::System, t!("Sistem ayarını kullan").to_string()))
                    .chain(Lang::all().into_iter().map(|l| (l, l.native_name().to_string())))
                    .collect(),
                |s, v| s.language = v,
            ),
        ),
        card(
            p,
            L::CalendarClock,
            t!("Tarih biçimi"),
            Some(if cfg!(target_os = "macos") {
                t!("Uygulama: yakın zamanlar \"5 dakika önce\", eskileri sistemin biçiminde; Sistem: her zaman sistemin tarih ve saat biçimi; Evrensel: 2026-11-05 13:45")
            } else {
                t!("Uygulama: yakın zamanlar \"5 dakika önce\", eskileri Windows'un biçiminde; Sistem: her zaman Windows'un tarih ve saat biçimi; Evrensel: 2026-11-05 13:45")
            }),
            dropdown(
                "datefmt",
                p,
                s.date_format,
                vec![
                    (DatePref::Application, t!("Uygulama").into()),
                    (DatePref::System, t!("Sistem").into()),
                    (DatePref::Universal, t!("Evrensel").into()),
                ],
                |s, v| s.date_format = v,
            ),
        ),
    ];
    let startup_dd = dropdown(
        "startup",
        p,
        s.startup,
        vec![
            (StartupPref::Continue, t!("Kaldığınız yerden devam edin").into()),
            (StartupPref::NewTab, t!("Yeni sekme aç").into()),
            (StartupPref::Pages, t!("Belirli sayfaları aç").into()),
        ],
        |s, v| s.startup = v,
    );
    let pages = s.startup_pages.clone();
    let pp = *p;
    v.push(expander(
        "startup",
        p,
        L::Power,
        t!("Başlangıç ayarları"),
        None,
        Some(startup_dd),
        move || {
            let mut rows: Vec<AnyElement> = pages
                .iter()
                .enumerate()
                .map(|(i, page)| {
                    let shown = if page.is_empty() { t!("Gösterge paneli").to_string() } else { page.clone() };
                    sub(
                        &pp,
                        &shown,
                        None,
                        button(("sp-del", i), &pp, t!("Kaldır"), move |_, cx| settings::update(cx, |s| {
                            if i < s.startup_pages.len() {
                                s.startup_pages.remove(i);
                            }
                        })),
                    )
                })
                .collect();
            rows.push(sub(
                &pp,
                t!("Belirli sayfalar"),
                Some(t!("\"Belirli sayfaları aç\" seçiliyken açılır.")),
                button("sp-use", &pp, t!("Şu an açık sekmeleri kullan"), |_, cx| {
                    settings::update(cx, |s| {
                        s.startup_pages = s.session_tabs.clone();
                        s.startup = StartupPref::Pages;
                    })
                }),
            ));
            rows
        },
        cx,
    ));
    v.push(card(p, L::SquarePlus, t!("Her zaman yeni açılan sekmeye geç"), None, sw("focus-tab", p, s.focus_new_tab, |s, v| s.focus_new_tab = v)));

    v.push(section(p, t!("Çift bölme")));
    v.push(card(p, L::Columns2, t!("Yeni sekmeleri çift bölmeyle aç"), None, sw("dual-new", p, s.dual_pane_new_tabs, |s, v| s.dual_pane_new_tabs = v)));
    v.push(card(
        p,
        L::SquareSplitHorizontal,
        t!("Çift bölme yönü"),
        None,
        dropdown(
            "dual-dir",
            p,
            s.dual_pane_vertical,
            vec![(true, t!("Yan yana").into()), (false, t!("Alt alta").into())],
            |s, v| s.dual_pane_vertical = v,
        ),
    ));

    v.push(section(p, t!("Sağ tık menüsü")));
    let m = s.menu.clone();
    let pp = *p;
    v.push(expander(
        "ctx",
        p,
        L::SquareMenu,
        t!("Bağlam menüsü seçenekleri"),
        Some(t!("Menüde hangi komutların görüneceği")),
        None,
        move || {
            type Set = fn(&mut Settings, bool);
            let rows: [(&str, bool, Set); 9] = [
                (t!("Yeni sekmede aç"), m.open_in_new_tab, |s, v| s.menu.open_in_new_tab = v),
                (t!("Yeni pencerede aç"), m.open_in_new_window, |s, v| s.menu.open_in_new_window = v),
                (t!("Öğe yolunu kopyala"), m.copy_path, |s, v| s.menu.copy_path = v),
                (t!("Kısayol oluştur"), m.create_shortcut, |s, v| s.menu.create_shortcut = v),
                (t!("Kenar çubuğuna sabitle"), m.pin, |s, v| s.menu.pin = v),
                (t!("Sıkıştır / Çıkar"), m.compress, |s, v| s.menu.compress = v),
                (t!("Etiketler"), m.tags, |s, v| s.menu.tags = v),
                (t!("Rafa ekle"), m.shelf, |s, v| s.menu.shelf = v),
                (t!("Terminalde aç"), m.terminal, |s, v| s.menu.terminal = v),
            ];
            rows.into_iter()
                .enumerate()
                .map(|(i, (label, on, set))| sub(&pp, label, None, switch(("ctx-sw", i), &pp, on, move |_, cx| settings::update(cx, |s| set(s, !on)))))
                .collect()
        },
        cx,
    ));
    #[cfg(windows)]
    v.push(card(
        p,
        L::Ellipsis,
        t!("Kabuk uzantılarını alt menüye taşı"),
        Some(t!("Kapalıyken diğer uygulamaların öğeleri menünün sonunda listelenir.")),
        sw("shell-sub", p, s.menu.shell_submenu, |s, v| s.menu.shell_submenu = v),
    ));

    // (smooth wheel scrolling is read by the Windows GPUI fork; the macOS shim's flag is never read, so the switch would do nothing)
    #[cfg(windows)]
    v.push(section(p, t!("Kaydırma")));
    #[cfg(windows)]
    v.push(card(p, L::ChevronsUpDown, t!("Akıcı kaydırma"), None, sw("smooth", p, s.smooth_scroll, |s, v| s.smooth_scroll = v)));
    #[cfg(target_os = "macos")]
    v.extend(macos_cards(p, s));
    v.extend(quick_search_cards(p, s, cx));
    #[cfg(windows)]
    v.extend(crate::snip::settings_cards(p, s));
    v
}

#[cfg(target_os = "macos")]
fn macos_cards(p: &Palette, s: &Settings) -> Vec<AnyElement> {
    use crate::i18n::tx;
    use rf_win::finder_replace::{self, Status};
    let enabled = s.finder_dock_redirect;
    let mut cards = vec![
        section(p, "macOS"),
        if cfg!(debug_assertions) {
            card(p, L::FolderOpen, tx("Finder Dock tümleştirmesi", "Finder Dock integration"),
                Some(tx("Finder Dock tümleştirmesi, kararlı Çanta uygulaması tarafından yönetilir.", "Finder Dock integration is handled by the release app.")),
                div().into_any_element())
        } else {
            card(p, L::FolderOpen, tx("Finder Dock simgesinden Çanta'ı aç", "Open Çanta from the Finder Dock icon"),
            Some(tx("Küçük bir arka plan yardımcısı, Çanta kapalıyken de Finder tıklamalarını yönlendirir. Erişilebilirlik izni gerekir. Sağ tık ve değiştirici tuşlarla tıklamalar Finder'da kalır.", "A small background helper opens Çanta from Finder clicks, even after Quit. Requires Accessibility access. Right-clicks and modified clicks keep their Finder behavior.")),
            switch("finder-dock-redirect", p, enabled, move |_, cx| settings::set_finder_dock_redirect(!enabled, cx)))
        },
    ];
    if enabled && !cfg!(debug_assertions) {
        let status = match finder_replace::status() {
            Status::Active => tx("Etkin. Finder'a tıklamak, Çanta'tan çıktıktan sonra da Çanta'ı açar.", "Active. Finder clicks open Çanta, including after Quit."),
            Status::NeedsAccessibility => tx("Sistem Ayarları → Gizlilik ve Güvenlik → Erişilebilirlik'te Çanta'a izin verin, ardından Çanta'a dönün.", "Allow Çanta in System Settings → Privacy & Security → Accessibility, then return to Çanta."),
            Status::TapUnavailable => tx("Finder tıklama erişimi başlatılamadı. Erişilebilirlik iznini ve gerekirse Giriş İzleme'yi denetleyip Çanta'a dönün. Finder tıklamaları değiştirilmez.", "Finder click access could not start. Check Accessibility and, if needed, Input Monitoring, then return to Çanta. Finder clicks pass through."),
            Status::AppUnavailable => tx("Çanta kullanılamıyor veya konumu değişti. Finder tıklamaları normale döndü. Çanta'ı kurulu konumundan yeniden açın.", "Çanta is unavailable or its location changed. Finder clicks have been restored. Reopen Çanta from its installed location."),
            Status::NeedsBackgroundApproval => tx("Sistem Ayarları'nda Çanta'ın arka plan etkinliğine izin verin.", "Allow Çanta’s background activity in System Settings."),
            Status::Off | Status::Starting => tx("Başlatılıyor…", "Starting…"),
        };
        cards.push(card(p, L::ShieldCheck, tx("Finder tıklama erişimi", "Finder click access"), Some(status),
            button("finder-accessibility", p, if finder_replace::status() == Status::NeedsBackgroundApproval { tx("Arka plan etkinliği", "Background Activity") } else { tx("Erişilebilirlik ayarları", "Accessibility settings") }, |_, _| {
                if finder_replace::status() == Status::NeedsBackgroundApproval { finder_replace::open_background_settings(); }
                else {
                    finder_replace::request_permission();
                    open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility");
                }
            })));
    }
    // NTFS: macOS mounts it read-only; ntfsmac mounts it read/write (a separate tool of the user's)
    let ntfs_tool = rf_win::ntfs::available();
    cards.push(card(
        p,
        L::HardDrive,
        tx("NTFS sürücülerini otomatik bağla", "Mount NTFS drives automatically"),
        Some(if ntfs_tool {
            tx(
                "Takılan NTFS birimleri ntfsmac ile okuma/yazma olarak bağlanır (macOS onları salt okunur bağlar). Her bağlama için yönetici onayı sorulur.",
                "Plugged-in NTFS volumes are mounted read/write with ntfsmac (macOS mounts them read-only). The administrator is asked for each mount.",
            )
        } else {
            tx(
                "ntfsmac kurulu değil: NTFS birimlerini yazma için bağlamak onu gerektirir (brew install ntfsmac).",
                "ntfsmac is not installed: mounting NTFS volumes for writing needs it (brew install ntfsmac).",
            )
        }),
        sw("auto-mount-ntfs", p, s.auto_mount_ntfs, |s, v| s.auto_mount_ntfs = v),
    ));
    cards.push(card(p, L::PanelTop, tx("Menü çubuğu simgesini göster", "Show menu-bar icon"),
        Some(tx("Çanta çalışırken pencerelere ve Ayarlar'a hızlı erişim.", "Quick access to windows and Settings while Çanta is running.")),
        sw("menu-bar-icon", p, s.show_menu_bar_icon, |s, v| s.show_menu_bar_icon = v)));
    cards
}

/// The text sizes offered for the interface (px); `None` is the theme's own 16.
const UI_SIZES: [Option<u32>; 8] = [None, Some(13), Some(14), Some(15), Some(17), Some(18), Some(20), Some(22)];

fn ui_size_label(n: Option<u32>) -> String {
    match n {
        None => format!("{} (16 px)", t!("Varsayılan")),
        Some(n) => format!("{n} px"),
    }
}

/// Background tint presets (Files' "Background color").
const TINTS: [(&str, u32); 15] = [
    ("Altın sarısı", 0xC19C00),
    ("Turuncu", 0xCA5010),
    ("Tuğla kırmızısı", 0xA4262C),
    ("Kırmızı", 0xD13438),
    ("Gül", 0xE3008C),
    ("Mor", 0x881798),
    ("İris", 0x8764B8),
    ("Mavi", 0x0078D4),
    ("Deniz", 0x038387),
    ("Nane", 0x00B294),
    ("Yeşil", 0x107C10),
    ("Kamuflaj", 0x486860),
    ("Fırtına", 0x4C4A48),
    ("Mavi gri", 0x515C6B),
    ("Gri", 0x7A7574),
];

/// The background material card. While Glass is in use (chosen, or forced for this run) a note under it says what the material
/// costs; if the engine gave up on a window, another note says why that window is on Mica.
/// The letter of a drive's root ("V:" or "V:\"), in capitals; `None` for any other path.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn drive_letter(path: &std::path::Path) -> Option<char> {
    let s = path.to_string_lossy();
    let rest = s.strip_suffix(['\\', '/']).unwrap_or(&s);
    let mut c = rest.chars();
    match (c.next(), c.next(), c.next()) {
        (Some(l), Some(':'), None) if l.is_ascii_alphabetic() => Some(l.to_ascii_uppercase()),
        _ => None,
    }
}

/// Hides a drive from the lists of places, or shows it again: the setting's letters, each once, in order.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn set_drive_hidden(s: &mut Settings, letter: char, hide: bool) {
    let mut mask = rf_win::drives::mask_of_letters(&s.hidden_drives);
    if let Some(bit) = rf_win::drives::letter_bit(letter) {
        if hide { mask |= bit } else { mask &= !bit }
    }
    s.hidden_drives = rf_win::drives::letters_of_mask(mask).into_iter().map(String::from).collect();
}

/// Which drives are listed: a button per drive letter that is there now (and per letter the setting names, there or not), pressed
/// in while the drive is hidden. Windows only: macOS volumes have no letters, and `rf-mac` has neither a hidden mask nor a policy to
/// follow, so the card would be an empty row of switches that change nothing.
#[cfg(windows)]
fn hidden_drives_card(p: &Palette, s: &Settings) -> AnyElement {
    let hidden = rf_win::drives::mask_of_letters(&s.hidden_drives);
    let by_explorer = rf_win::drives::policy_hidden();
    let present = rf_win::drives::drive_mask();
    let mut row = h_flex().flex_wrap().gap_2().items_center().justify_end();
    for (i, letter) in rf_win::drives::letters_of_mask(present | hidden).into_iter().enumerate() {
        let bit = rf_win::drives::letter_bit(letter).unwrap_or(0);
        let (off, forced) = (hidden & bit != 0, by_explorer & bit != 0);
        row = row.child(
            h_flex()
                .id(("drive-hide", i))
                .h(px(28.))
                .px_2p5()
                .gap_1p5()
                .items_center()
                .rounded(theme::RADIUS_SM)
                .border_1()
                .border_color(if off { p.accent } else { p.border })
                .bg(p.hover)
                .text_sm()
                .when(off || forced, |d| d.text_color(p.text_secondary))
                .cursor_pointer()
                .hover(|d| d.bg(p.pressed))
                .child(Icon::new(if off || forced { L::EyeOff } else { L::Eye }).size(px(14.)))
                .child(format!("{letter}:"))
                .on_click(move |_, _, cx| settings::update(cx, move |s| set_drive_hidden(s, letter, !off))),
        );
    }
    card(
        p,
        L::HardDrive,
        t!("Gizlenen sürücüler"),
        Some(t!("Gizlediğiniz sürücü kenar çubuğunda, gösterge panelinde ve adres çubuğunun sürücü listesinde görünmez; adresini yazarak yine açabilirsiniz. Explorer'ın gizlediği sürücüler burada da gizlidir.")),
        row.into_any_element(),
    )
}

/// The colours offered for the accent (Fluent's own set): blue, purple, magenta, red, orange, yellow, green, teal, grey.
pub(crate) const ACCENT_CHOICES: [u32; 9] = [0x0078D4, 0x8764B8, 0xE3008C, 0xE81123, 0xF7630C, 0xFFB900, 0x107C10, 0x00B7C3, 0x69797E];

/// What the accent setting holds after the user wrote a colour of their own: the colour as it is kept, or what to tell them.
pub(crate) fn accent_answer(text: &str) -> Result<String, String> {
    rf_win::accent::parse_hex(text).map(rf_win::accent::to_hex).ok_or_else(|| t!("Rengi #RRGGBB biçiminde yazın, örneğin #F7630C.").to_string())
}

/// The accent colour: Windows' own, one of a few, or any colour written as #RRGGBB.
fn accent_card(p: &Palette, s: &Settings) -> AnyElement {
    let current = rf_win::accent::parse_hex(&s.accent_color);
    let chip = |id: &'static str, label: &'static str, on: bool, p: &Palette| {
        div()
            .id(id)
            .h(px(28.))
            .px_3()
            .flex()
            .items_center()
            .rounded(theme::RADIUS_SM)
            .border_1()
            .border_color(if on { p.accent } else { p.border })
            .bg(p.hover)
            .text_sm()
            .cursor_pointer()
            .hover(|d| d.bg(p.pressed))
            .child(label)
    };
    let system = if cfg!(target_os = "macos") { t!("Sistem rengi") } else { t!("Windows'un rengi") };
    let mut row = h_flex().flex_wrap().gap_2().items_center().justify_end().child(chip("accent-windows", system, current.is_none(), p).on_click(|_, _, cx| settings::update(cx, |s| s.accent_color.clear())));
    for (i, c) in ACCENT_CHOICES.into_iter().enumerate() {
        let on = current == Some(c);
        row = row.child(
            div()
                .id(("accent-choice", i))
                .size(px(24.))
                .rounded_full()
                .bg(gpui_kit::rgb(c))
                .border_2()
                .border_color(if on { p.text } else { gpui_kit::transparent_black() })
                .cursor_pointer()
                .on_click(move |_, _, cx| settings::update(cx, move |s| s.accent_color = rf_win::accent::to_hex(c))),
        );
    }
    let custom = current.is_some_and(|c| !ACCENT_CHOICES.contains(&c));
    row = row.child(chip("accent-own", t!("Kendi rengim…"), custom, p).on_click(move |_, window, cx| {
        // a colour picker, not a hex box: the same dialog the Aero colours use
        crate::prompt::show_color(t!("Vurgu rengi"), current.unwrap_or_else(rf_win::accent::color), move |color, cx| {
            settings::update(cx, move |s| s.accent_color = rf_win::accent::to_hex(color));
        }, window, cx);
    }));
    card(
        p,
        L::Palette,
        t!("Vurgu rengi"),
        Some(if cfg!(target_os = "macos") {
            t!("Düğmelerin, seçimin ve vurguların rengi: sistem rengi, hazır renklerden biri ya da kendi yazdığınız renk.")
        } else {
            t!("Düğmelerin, seçimin ve vurguların rengi: Windows'unki, hazır renklerden biri ya da kendi yazdığınız renk.")
        }),
        row.into_any_element(),
    )
}

fn backdrop_card(p: &Palette, s: &Settings) -> AnyElement {
    // On a Windows without materials (before Windows 11 22H2, issue 24) the windows are "Solid" whatever was chosen, and that is the
    // one choice shown: a list of four materials that all look the same would be a lie.
    let choices = if crate::settings::materials_available() {
        vec![
            (BackdropPref::Mica, "Mica".into()),
            (BackdropPref::MicaAlt, "Mica Alt".into()),
            (BackdropPref::Acrylic, t!("Akrilik").into()),
            (BackdropPref::Solid, t!("Düz").into()),
            // a product name: only the "(experimental)" is translated
            (BackdropPref::Glass, t!("HyperGlass (deneysel)").into()),
        ]
    } else {
        vec![(BackdropPref::Solid, t!("Düz").into())]
    };
    let control = dropdown("backdrop", p, s.backdrop_in_use(), choices, |s, v| s.backdrop = v);
    let mut notes: Vec<String> = Vec::new();
    if s.backdrop_in_use() == BackdropPref::Glass || crate::glass::forced() {
        notes.push(t!("Pencerenin arkasındaki görüntüyü gerçek cam gibi büker ve buzlar. Ekranı canlı izleyip her değişiklikte yeniden çizdiği için Mica'dan daha fazla ekran kartı ve pil kullanır.").to_string());
        // Only where the windows really are hidden from screenshots: with a capture session (Windows 11 24H2 and the border-free capture
        // permission) they are not, and the line would be untrue. Before the engine has chosen (no window has glass yet) the mode is
        // Off and the line is left out; the page is drawn again once the glass is on the window.
        if rf_win::glass::capture_mode() == rf_win::glass::CaptureMode::Affinity {
            notes.push(t!("Bu Windows sürümünde ya da ekran görüntüsü kenarlığı izni kapalıyken Çanta pencereleri ekran görüntülerinde, kayıtlarda ve ekran paylaşımında görünmez.").to_string());
        }
        if let Some(why) = crate::glass::failure() {
            notes.push(t!("Cam başlatılamadı: {reason}. Mica kullanılıyor.").replace("{reason}", &why));
        }
    }
    shell(p)
        // (the line about Mica is left out where Windows has no Mica to choose)
        .child(card_body(
            p,
            L::Layers,
            t!("Arka plan malzemesi").into(),
            crate::settings::materials_available().then(|| t!("Mica masaüstü renginden ton alır; Mica Alt daha renklidir.").into()),
            Some(control),
        ))
        .children(notes.into_iter().map(|n| div().pl(px(56.)).pr_4().pb_3().text_xs().text_color(p.text_secondary).child(n)))
        .into_any_element()
}

// ---------------------------------------------------------------- HyperGlass settings

/// The five HyperGlass values, in the order of the card. The number is also the slider's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hg {
    Frost,
    Tint,
    Refraction,
    Saturation,
    Surface,
}

impl Hg {
    const ALL: [Hg; 5] = [Hg::Frost, Hg::Tint, Hg::Refraction, Hg::Saturation, Hg::Surface];

    fn get(self, s: &Settings) -> u8 {
        match self {
            Hg::Frost => s.hg_frost,
            Hg::Tint => s.hg_tint,
            Hg::Refraction => s.hg_refraction,
            Hg::Saturation => s.hg_saturation,
            Hg::Surface => s.hg_surface,
        }
        .min(100)
    }

    fn set(self, s: &mut Settings, v: u8) {
        let v = v.min(100);
        match self {
            Hg::Frost => s.hg_frost = v,
            Hg::Tint => s.hg_tint = v,
            Hg::Refraction => s.hg_refraction = v,
            Hg::Saturation => s.hg_saturation = v,
            Hg::Surface => s.hg_surface = v,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Hg::Frost => t!("Bulanıklık"),
            Hg::Tint => t!("Ton"),
            Hg::Refraction => t!("Kenar kırılması"),
            Hg::Saturation => t!("Renk doygunluğu"),
            Hg::Surface => t!("Yüzey örtüsü"),
        }
    }

    fn desc(self) -> &'static str {
        match self {
            Hg::Frost => t!("Camın arkasındaki görüntünün ne kadar bulanık olacağı. En solda cam berraktır."),
            Hg::Tint => t!("Temanın tonunun görüntünün üstündeki payı. Koyu temada görüntüyü biraz da karartır."),
            Hg::Refraction => t!("Camın kenarlarının arkasındaki görüntüyü ne kadar büktüğü."),
            Hg::Saturation => t!("Camdan görünen renklerin canlılığı."),
            Hg::Surface => t!("Uygulamanın kendi yüzeylerinin camın üstündeki örtüsü. En solda örtü yoktur; yazılar zor okunabilir."),
        }
    }
}

/// Width of a slider's track and the thumb's size, in logical px.
const SLIDER_W: f32 = 220.;
const THUMB: f32 = 18.;

/// The value (0..=100) under the pointer: `left` and `width` are the slider's box, the thumb's centre travels from half a thumb
/// inside the left edge to half a thumb inside the right one. `thumb` is the thumb's width AT REST (the classic round one, or the
/// liquid capsule): a thumb that grows while it is held keeps its centre, so the mapping does not change under the pointer.
#[cfg(test)]
fn slider_value_at(x: f32, left: f32, width: f32, thumb: f32) -> u8 {
    slider_position_at(x, left, width, thumb, 100)
}

/// [`slider_value_at`] for a slider over the positions 0..=`max`.
fn slider_position_at(x: f32, left: f32, width: f32, thumb: f32, max: u8) -> u8 {
    let run = (width - thumb).max(1.0);
    (((x - left - thumb / 2.0) / run).clamp(0.0, 1.0) * f32::from(max)).round() as u8
}

/// The slider being dragged right now (its id), `usize::MAX` for none. Together with `cx.has_active_drag()` it says whether to draw
/// the thumb as the held glass lens: the press state of the element is cleared by GPUI when a drag starts.
static HG_DRAG: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

/// The slider the pointer went down on and has not been let go from (its id), `usize::MAX` for none. A mouse-up anywhere else on the page
/// reaches every slider as a mouse-up-out; only the one that was pressed has a gesture to end.
static SLIDER_HELD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

/// What a key does to a slider that has the focus: the new value, or `None` for a key the slider does not take. Arrows move by 1,
/// Shift or Page Up / Down by 10, Home and End jump to the ends.
#[cfg(test)]
fn slider_key(value: u8, key: &str, shift: bool) -> Option<u8> {
    slider_key_in(value, key, shift, 100, 10)
}

/// [`slider_key`] for a slider over the positions 0..=`max` whose big step (Shift, Page Up / Down) is `big`.
fn slider_key_in(value: u8, key: &str, shift: bool, max: u8, big: u8) -> Option<u8> {
    let step = if shift { big } else { 1 };
    let v = value.min(max);
    Some(match key {
        "left" | "down" => v.saturating_sub(step),
        "right" | "up" => v.saturating_add(step).min(max),
        "pagedown" => v.saturating_sub(big),
        "pageup" => v.saturating_add(big).min(max),
        "home" => 0,
        "end" => max,
        _ => return None,
    })
}

/// What a slider drags: which of the five.
#[derive(Clone)]
struct SliderDrag(usize);

struct SliderGhost;
impl Render for SliderGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A slider for one HyperGlass value: a thin track filled up to a round thumb. A click puts the thumb there, a drag moves it, the arrow
/// keys move it while it has the focus. Every step is applied and drawn at once and written to the file once the steps settle.
fn slider(which: Hg, p: &Palette, value: u8, focus: FocusHandle, dragging: bool) -> AnyElement {
    let spec = SliderSpec {
        id: which as usize,
        max: 100,
        big: 10,
        get: std::rc::Rc::new(move |cx| which.get(cx.global::<Settings>())),
        apply: std::rc::Rc::new(move |v, cx| {
            if which.get(cx.global::<Settings>()) != v {
                settings::update_live(cx, |s| which.set(s, v));
            }
        }),
        release: None,
    };
    slider_for(spec, p, value, focus, dragging)
}

/// What a slider is bound to: the positions 0..=`max` it offers, how to read the current one and what to do for each step. The
/// HyperGlass sliders are positions 0..=100; the Dock page's size slider (`dock::size_slider`) is positions 0..=15.
#[derive(Clone)]
pub(crate) struct SliderSpec {
    /// Tells the sliders apart (focus, drag, the lens): the HyperGlass ones are 0..=4.
    pub id: usize,
    pub max: u8,
    /// The step of Shift and of Page Up / Down.
    pub big: u8,
    /// The position the setting has now (read at a key press).
    pub get: std::rc::Rc<dyn Fn(&App) -> u8>,
    /// A step of a click, a drag or a key: the new position.
    pub apply: SliderStep,
    /// The pointer was let go: nothing more is coming for now. (Not called for keys: see the key handler.)
    pub release: Option<SliderEnd>,
}

/// What a slider does for a step (the new position) and at the end of a gesture.
pub(crate) type SliderStep = std::rc::Rc<dyn Fn(u8, &mut App)>;
pub(crate) type SliderEnd = std::rc::Rc<dyn Fn(&mut App)>;

/// The slider of a [`SliderSpec`], with its box and thumb as the HyperGlass sliders have them.
pub(crate) fn slider_for(spec: SliderSpec, p: &Palette, value: u8, focus: FocusHandle, dragging: bool) -> AnyElement {
    let id = spec.id;
    let max = spec.max.max(1);
    let value = value.min(max);
    let frac = f32::from(value) / f32::from(max);
    let liquid = p.liquid;
    // the width the pointer mapping leaves the thumb at rest (a thumb that grows while held keeps its centre)
    let thumb_w = if liquid { crate::liquid::SL_REST_W } else { THUMB };
    // (only the liquid thumb needs to know that the pointer is down on the slider; the classic slider stays as it was)
    let group: Option<SharedString> = liquid.then(|| format!("hg-slider-{id}").into());
    let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
    let (apply_down, apply_drag, apply_key) = (spec.apply.clone(), spec.apply.clone(), spec.apply.clone());
    let (b_down, f_down) = (bounds.clone(), focus.clone());
    let (b_drag, b_probe) = (bounds.clone(), bounds.clone());
    let root = div()
        .id(("hg-slider", id))
        .when_some(group.clone(), |d, g| d.group(g))
        .relative()
        .w(px(SLIDER_W))
        .h(px(24.))
        .flex_shrink_0()
        .cursor_pointer()
        .rounded(px(12.))
        .border_1()
        .border_color(transparent_black())
        .track_focus(&focus)
        .focus(|s| s.border_color(p.accent))
        // (the probe records where the slider is; the mouse events do not carry the element's box)
        .child(canvas(move |b, _, _| b_probe.set(b), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
    let root = if let Some(group) = group {
        // a 4 px track and a capsule thumb that turns into a glass lens while it is held (no clip anywhere: it overhangs the box)
        let (track, lane) = crate::liquid::slider_parts(id, group, p, SLIDER_W - 2.0 * crate::liquid::SL_BORDER, frac, dragging);
        root.child(track).child(lane)
    } else {
        root.child(
            // the track, filled up to the thumb
            div()
                .absolute()
                .left(px(THUMB / 2.0))
                .right(px(THUMB / 2.0))
                .top(px(10.))
                .h(px(4.))
                .rounded_full()
                .bg(p.pressed)
                .child(div().h_full().rounded_full().bg(p.accent).w(relative(frac))),
        )
        .child(
            // The thumb's lane is the slider's inner width less one thumb, and the thumb sits at a share of it. Measured from the
            // box the children are placed in (not from SLIDER_W), so it agrees with the track and with the pointer mapping whatever
            // the border takes: the root's 1 px focus border made a thumb placed by SLIDER_W stick out by 2 px at the far right.
            div().absolute().top(px(3.)).left_0().right(px(THUMB)).h(px(THUMB)).child(
                div()
                    .absolute()
                    .top_0()
                    .left(relative(frac))
                    .size(px(THUMB))
                    .rounded_full()
                    .bg(p.card_bg)
                    .border_1()
                    .border_color(p.border)
                    .child(div().m(px(4.)).size(px(8.)).rounded_full().bg(p.accent)),
            ),
        )
    };
    let root = root
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            window.focus(&f_down, cx);
            SLIDER_HELD.store(id, std::sync::atomic::Ordering::Relaxed);
            let b = b_down.get();
            apply_down(slider_position_at(f32::from(e.position.x), f32::from(b.left()), f32::from(b.size.width), thumb_w, max), cx);
            cx.stop_propagation();
        })
        .on_drag(SliderDrag(id), |_, _, _, cx| cx.new(|_| SliderGhost))
        .on_drag_move(move |e: &DragMoveEvent<SliderDrag>, window, cx| {
            if e.drag(cx).0 == id {
                if liquid && HG_DRAG.swap(id, std::sync::atomic::Ordering::Relaxed) != id {
                    // the thumb turns into the held lens at the first step of the drag, even when the value did not change
                    window.refresh();
                }
                // the same box as a click uses (the probe's), so a click and a drag agree on the value under the pointer
                let b = b_drag.get();
                apply_drag(slider_position_at(f32::from(e.event.position.x), f32::from(b.left()), f32::from(b.size.width), thumb_w, max), cx);
            }
        })
        // (captured, so the arrows reach the slider before the file list's own shortcuts do)
        .capture_key_down({
            let get = spec.get.clone();
            let big = spec.big;
            move |ev: &KeyDownEvent, _, cx| {
                let now = get(cx);
                if let Some(v) = slider_key_in(now, ev.keystroke.key.as_str(), ev.keystroke.modifiers.shift, max, big) {
                    apply_key(v, cx);
                    // (no release here: a held key is a run of key presses, and a slider whose end does costly work (the dock's band
                    // and icons) would do it for each one. Whoever listens settles by itself once the steps stop.)
                    cx.stop_propagation();
                }
            }
        });
    let release = spec.release.clone();
    if !liquid && release.is_none() {
        return root.into_any_element();
    }
    // the thumb goes back to rest when the pointer is let go, on the slider or off it; a slider with something to do at the end of a drag
    // does it then
    let (release_in, release_out) = (release.clone(), release);
    root.on_mouse_up(MouseButton::Left, move |_, window, cx| {
        HG_DRAG.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
        window.refresh();
        if let Some(r) = &release_in
            && SLIDER_HELD.swap(usize::MAX, std::sync::atomic::Ordering::Relaxed) == id
        {
            r(cx);
        }
    })
    .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
        HG_DRAG.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
        window.refresh();
        if let Some(r) = &release_out
            && SLIDER_HELD.swap(usize::MAX, std::sync::atomic::Ordering::Relaxed) == id
        {
            r(cx);
        }
    })
    .into_any_element()
}

/// Whether the slider `id` is the one being dragged right now (for the lens thumb). A flag left by a drag that ended without its mouse-up
/// is cleared here.
pub(crate) fn slider_dragged(cx: &App, id: usize) -> bool {
    if !cx.has_active_drag() {
        HG_DRAG.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
        return false;
    }
    HG_DRAG.load(std::sync::atomic::Ordering::Relaxed) == id
}

/// The focus handle of slider `i`, made at the first call.
pub(crate) fn hg_focus(cx: &mut App, i: usize) -> FocusHandle {
    while ui(cx).hg_focus.len() <= i {
        let h = cx.focus_handle();
        ui(cx).hg_focus.push(h);
    }
    ui(cx).hg_focus[i].clone()
}

/// The HyperGlass card: five sliders for the look of the glass, each with its value, and a button back to the shipped look. Shown
/// under the backdrop card while the backdrop is Glass.
/// Aero colour presets: the window/sidebar glass (the light theme takes a pale wash of the same
/// hue) and the command bar gradient's top and bottom ends.
const AERO_COLOR_PRESETS: [u32; 8] = [0x22364B, 0x16283A, 0x2E4A66, 0x1E3F46, 0x243F33, 0x3B3347, 0x4A3340, 0x3A3A3A];
/// Text colours that stay readable on the dark and the light themes.
const TEXT_COLOR_PRESETS: [u32; 8] = [0xFFFFFF, 0xE0E0E0, 0xA0A0A0, 0x1A1A1A, 0x000000, 0x66B8FF, 0xFFB900, 0xFF99A4];
const AERO_BAR_TOP_PRESETS: [u32; 6] = [0x73A8B8, 0x8FB8D8, 0x5C8FA8, 0x7FA8D8, 0x6FB8A8, 0x8A9AB8];
const AERO_BAR_BOTTOM_PRESETS: [u32; 6] = [0x125C77, 0x1D4E89, 0x1F6F5C, 0x5B3A8C, 0x8C3A3A, 0x3A3F4A];

/// One colour setting: Default (the shipped colour), the preset swatches, or any colour from
/// the picker. `current` is the stored colour (`None` = default).
fn color_control(
    p: &Palette,
    id: &'static str,
    default_id: &'static str,
    own_id: &'static str,
    current: Option<u32>,
    presets: &'static [u32],
    default_color: u32,
    prompt_title: &'static str,
    apply: impl Fn(&mut Settings, Option<u32>) + Copy + 'static,
) -> AnyElement {
    let pp = *p;
    let chip = move |cid: &'static str, label: &'static str, on: bool, dot: Option<u32>| {
        let mut el = h_flex()
            .id(cid)
            .h(px(28.))
            .px_2p5()
            .gap_1p5()
            .items_center()
            .rounded(theme::RADIUS_SM)
            .border_1()
            .border_color(if on { pp.accent } else { pp.border })
            .bg(pp.hover)
            .text_sm()
            .cursor_pointer()
            .hover(|d| d.bg(pp.pressed));
        if let Some(c) = dot {
            el = el.child(div().size(px(14.)).rounded_full().bg(gpui_kit::rgb(c)).border_1().border_color(pp.border));
        }
        el.child(label)
    };
    let mut row = h_flex().flex_wrap().gap_2().items_center().justify_end().child(
        chip(default_id, t!("Varsayılan"), current.is_none(), Some(default_color))
            .on_click(move |_, _, cx| settings::update(cx, move |s| apply(s, None))),
    );
    for (i, c) in presets.iter().copied().enumerate() {
        let on = current == Some(c);
        row = row.child(
            div()
                .id((id, i))
                .size(px(22.))
                .rounded_full()
                .bg(gpui_kit::rgb(c))
                .border_2()
                .border_color(if on { pp.text } else { gpui_kit::transparent_black() })
                .cursor_pointer()
                .on_click(move |_, _, cx| settings::update(cx, move |s| apply(s, Some(c)))),
        );
    }
    let custom = current.is_some_and(|c| !presets.contains(&c));
    row = row.child(chip(own_id, t!("Kendi rengim…"), custom, None).on_click(move |_, window, cx| {
        // the colour picker (hue bar, saturation/value square, hex box)
        crate::prompt::show_color(prompt_title, current.unwrap_or(default_color), move |color, cx| {
            settings::update(cx, move |s| apply(s, Some(color)));
        }, window, cx);
    }));
    row.into_any_element()
}

/// The Aero card: the Aero switch, the glass strength slider (0..=100: how much of the desktop
/// shows through the window veil and sidebar glass), and the Aero colours: the window/sidebar
/// glass colour and both ends of the command bar gradient.
fn aero_card(p: &Palette, s: &Settings, cx: &mut App) -> AnyElement {
    // (their own slider ids and focus handles: the HyperGlass sliders use 0..4 and the Dock's size slider 5)
    let mut row_for = |id: usize, value: u8, get: fn(&App) -> u8, apply: fn(u8, &mut App)| -> AnyElement {
        let spec = SliderSpec { id, max: 100, big: 10, get: std::rc::Rc::new(get), apply: std::rc::Rc::new(apply), release: None };
        h_flex()
            .gap_3()
            .items_center()
            .child(slider_for(spec, p, value, hg_focus(cx, id), false))
            .child(div().w(px(32.)).flex_shrink_0().text_right().text_sm().text_color(p.text_secondary).child(value.to_string()))
            .into_any_element()
    };
    let value = s.aero_glass.unwrap_or(settings::AERO_GLASS_DEFAULT).min(100);
    let control = row_for(
        6,
        value,
        |cx| cx.global::<Settings>().aero_glass.unwrap_or(settings::AERO_GLASS_DEFAULT).min(100),
        |v, cx| {
            if cx.global::<Settings>().aero_glass.unwrap_or(settings::AERO_GLASS_DEFAULT) != v {
                settings::update_live(cx, |s| s.aero_glass = Some(v));
            }
        },
    );
    let blur_value = s.aero_blur.unwrap_or(settings::AERO_BLUR_DEFAULT).min(100);
    let blur = row_for(
        7,
        blur_value,
        |cx| cx.global::<Settings>().aero_blur.unwrap_or(settings::AERO_BLUR_DEFAULT).min(100),
        |v, cx| {
            if cx.global::<Settings>().aero_blur.unwrap_or(settings::AERO_BLUR_DEFAULT) != v {
                settings::update_live(cx, |s| s.aero_blur = Some(v));
            }
        },
    );
    let opacity_value = s.aero_opacity.unwrap_or(settings::AERO_OPACITY_DEFAULT).min(100);
    let opacity = row_for(
        8,
        opacity_value,
        |cx| cx.global::<Settings>().aero_opacity.unwrap_or(settings::AERO_OPACITY_DEFAULT).min(100),
        |v, cx| {
            if cx.global::<Settings>().aero_opacity.unwrap_or(settings::AERO_OPACITY_DEFAULT) != v {
                settings::update_live(cx, |s| s.aero_opacity = Some(v));
            }
        },
    );
    shell(p)
        .child(card_body(
            p,
            L::AppWindow,
            t!("Windows 7 Aero görünümü").into(),
            Some(t!("Pencere camı bulanık masaüstünü gösterir; başlık çubuğunda macOS'un renkli pencere düğmeleri çizilir ve sistemin trafik ışıkları gizlenir.").into()),
            Some(sw("aero7", p, s.aero7.unwrap_or(true), |s, v| s.aero7 = Some(v))),
        ))
        .child(div().h(px(1.)).bg(p.divider))
        .child(sub(
            p,
            t!("Cam şiddeti"),
            Some(t!("Pencerenin ve kenar çubuğunun camından masaüstünün ne kadar görüneceği. 0'da cam opaktır ve bulanıklık görünmez; 100'de en berrak camdır.")),
            control,
        ))
        .child(div().h(px(1.)).bg(p.divider))
        .child(sub(
            p,
            t!("Cam bulanıklığı"),
            Some(t!("Arka plandaki masaüstünün camdan görünürken ne kadar bulanık olacağı. 50 sistemin kendi bulanıklığıdır, 0'da bulanıklık kapanır.")),
            blur,
        ))
        .child(div().h(px(1.)).bg(p.divider))
        .child(sub(
            p,
            t!("Pencere opaklığı"),
            Some(t!("Pencere cam yüzeylerinin opaklığı: 100 cam şiddetinin verdiği görünüm, 0 tamamen saydam bir pencere.")),
            opacity,
        ))
        .child(div().h(px(1.)).bg(p.divider))
        .child(sub(
            p,
            t!("Uygulama rengi"),
            Some(t!("Pencerenin ve kenar çubuğunun Aero cam rengi. Açık temada seçtiğiniz rengin açık tonu kullanılır.")),
            color_control(
                p,
                "aero-color",
                "aero-color-default",
                "aero-color-own",
                s.aero_color,
                &AERO_COLOR_PRESETS,
                if p.dark { 0x22364B } else { 0xAFD3F3 },
                t!("Aero uygulama rengi"),
                |s, c| s.aero_color = c,
            ),
        ))
        .child(div().h(px(1.)).bg(p.divider))
        // one row for the gradient with BOTH ends, and a preview of the two together
        .child(sub(
            p,
            t!("Komut çubuğu gradyanı"),
            Some(t!("Komut çubuğunun gradyanı: orta renk ortada, kenar rengi ondan yukarı ve aşağı. Önizleme ikisini birlikte gösterir.")),
            {
                let label = |text: &'static str| div().w(px(72.)).flex_shrink_0().text_right().whitespace_nowrap().text_xs().text_color(p.text_secondary).child(crate::i18n::t(text));
                v_flex()
                    .gap_2()
                    .items_end()
                    .child(
                        div()
                            .h(px(20.))
                            .w(px(220.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(p.border)
                            .overflow_hidden()
                            .child(crate::theme::aero_bar_gradient(s.aero_bar_top, s.aero_bar_bottom).size_full()),
                    )
                    .child(
                        h_flex().gap_2().items_center().child(label("Kenar rengi")).child(color_control(
                            p,
                            "aero-bar-top",
                            "aero-bar-top-default",
                            "aero-bar-top-own",
                            Some(s.aero_bar_top),
                            &AERO_BAR_TOP_PRESETS,
                            settings::AERO_BAR_TOP_DEFAULT,
                            t!("Komut çubuğu kenar rengi"),
                            |s, c| s.aero_bar_top = c.unwrap_or(settings::AERO_BAR_TOP_DEFAULT),
                        )),
                    )
                    .child(
                        h_flex().gap_2().items_center().child(label("Orta renk")).child(color_control(
                            p,
                            "aero-bar-bottom",
                            "aero-bar-bottom-default",
                            "aero-bar-bottom-own",
                            Some(s.aero_bar_bottom),
                            &AERO_BAR_BOTTOM_PRESETS,
                            settings::AERO_BAR_BOTTOM_DEFAULT,
                            t!("Komut çubuğu orta rengi"),
                            |s, c| s.aero_bar_bottom = c.unwrap_or(settings::AERO_BAR_BOTTOM_DEFAULT),
                        )),
                    )
                    .into_any_element()
            },
        ))
        .into_any_element()
}

fn hyperglass_card(p: &Palette, s: &Settings, cx: &mut App) -> AnyElement {
    let reset = button("hg-reset", p, t!("Varsayılana dön"), |_, cx| settings::update(cx, |s| s.reset_hyperglass()));
    let mut rows: Vec<AnyElement> = Vec::new();
    if !cx.has_active_drag() {
        // No drag is on: whatever slider the flag still names lost its mouse-up (the page went away with the button down), and must not
        // show as held when some other drag starts.
        HG_DRAG.store(usize::MAX, std::sync::atomic::Ordering::Relaxed);
    }
    for which in Hg::ALL {
        let value = which.get(s);
        // dragged right now: the drag is on and it is this slider's (a flag left over from a drag that ended does not count)
        let dragging = cx.has_active_drag() && HG_DRAG.load(std::sync::atomic::Ordering::Relaxed) == which as usize;
        let control = h_flex()
            .gap_3()
            .items_center()
            .child(slider(which, p, value, hg_focus(cx, which as usize), dragging))
            .child(div().w(px(32.)).flex_shrink_0().text_right().text_sm().text_color(p.text_secondary).child(value.to_string()))
            .into_any_element();
        rows.push(sub(p, which.title(), Some(which.desc()), control));
    }
    // not a look but a cost: the glass of a window that is not in front stops following the screen (off by default)
    rows.push(sub(
        p,
        t!("Odakta değilken camı dondur"),
        Some(t!("Öndeki pencere değilse ve imleç üstünde durmuyorsa camın son görüntüsü kalır; arkada ne değişirse değişsin hiçbir şey yakalanmaz ya da çizilmez. Pencere öne gelince cam yeniden akar.")),
        sw("hg-freeze", p, s.hg_freeze_behind, |s, v| s.hg_freeze_behind = v),
    ));
    shell(p)
        .child(card_body(p, L::Sparkles, t!("HyperGlass ayarları").into(), Some(t!("Cam görünümünü ayarlayın. Değişiklikler açık tüm pencerelerde hemen görünür.").into()), Some(reset)))
        .child(div().h(px(1.)).bg(p.divider))
        .child(v_flex().py_1().children(rows))
        .into_any_element()
}

fn appearance(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    let mut v = vec![
        card(
            p,
            L::SunMoon,
            t!("Tema"),
            None,
            dropdown(
                "theme",
                p,
                s.theme,
                vec![(ThemePref::Aero, "Aero".into()), (ThemePref::System, t!("Sistem ayarını kullan").into()), (ThemePref::Light, crate::i18n::tx("Açık", "Light").into()), (ThemePref::Dark, t!("Koyu").into()), (ThemePref::Black, t!("Siyah (OLED)").into())],
                |s, v| s.theme = v,
            ),
        ),
        accent_card(p, s),
        card(
            p,
            L::Activity,
            t!("Animasyonlar"),
            Some(t!("Sekme açılırken ve kapanırken kısa geçişler. Hiçbir işi geciktirmez.")),
            dropdown(
                "animations",
                p,
                if cfg!(target_os = "macos") && s.animations == AnimPref::System { AnimPref::On } else { s.animations },
                // (macOS has no "reduce motion" the app reads: `rf-mac`'s system query is always "animations on", so "System"
                // would be a choice that does nothing; On and Off are the switches that work)
                if cfg!(target_os = "macos") {
                    vec![(AnimPref::On, t!("Açık").into()), (AnimPref::Off, t!("Kapalı").into())]
                } else {
                    vec![
                        (AnimPref::System, t!("Windows ayarına uy").into()),
                        (AnimPref::On, t!("Açık").into()),
                        (AnimPref::Off, t!("Kapalı").into()),
                    ]
                },
                |s, v| s.animations = v,
            ),
        ),
        card(
            p,
            L::PanelRight,
            t!("Kaydırma çubuğunu göster"),
            Some(t!("Ayrıntılar ve Izgara listelerinin sağında; sürükleyin ya da bir yere tıklayıp oraya atlayın.")),
            sw("scrollbar", p, s.show_scrollbar, |s, v| s.show_scrollbar = v),
        ),
    ];
    // (the material card is Windows 11's Mica/Acrylic; macOS windows are solid)
    if cfg!(windows) {
        v.insert(1, backdrop_card(p, s));
    }
    // Windows 7 Aero glass (macOS): frosted blue glass over the desktop and Windows 7's own
    // caption buttons instead of the system traffic lights. On by default there.
    if cfg!(target_os = "macos") {
        v.insert(1, aero_card(p, s, cx));
    }
    // HyperGlass is the Windows capture engine (`rf-win::glass`); the macOS layer has no lens to tune, so the card
    // would be five sliders that change nothing.
    if cfg!(windows) && (s.backdrop_in_use() == BackdropPref::Glass || crate::glass::forced()) {
        v.insert(2, hyperglass_card(p, s, cx));
    }
    // tint swatches
    let tint = s.tint;
    let pp = *p;
    let swatch_now: AnyElement = match tint {
        Some(c) => div().size(px(20.)).rounded(px(4.)).bg(rgb(c)).border_1().border_color(p.border).into_any_element(),
        None => div().text_sm().text_color(p.text_secondary).child(t!("Varsayılan")).into_any_element(),
    };
    v.push(expander(
        "tint",
        p,
        L::Paintbrush,
        t!("Arka plan rengi"),
        None,
        Some(swatch_now),
        move || {
            let tile = |id: usize, label: String, color: Option<u32>, selected: bool| {
                v_flex()
                    .id(("tint", id))
                    .w(px(96.))
                    .gap_1()
                    .items_center()
                    .p_1()
                    .rounded(theme::RADIUS_SM)
                    .border_1()
                    .border_color(if selected { pp.accent } else { transparent_black() })
                    .hover(|s| s.bg(pp.pressed))
                    .child(
                        div()
                            .w_full()
                            .h(px(44.))
                            .rounded(theme::RADIUS_SM)
                            .border_1()
                            .border_color(pp.border)
                            .when_some(color, |d, c| d.bg(hsla_alpha(c, 0.55)))
                            .when(color.is_none(), |d| d.bg(pp.content_bg)),
                    )
                    .child(div().text_xs().text_color(pp.text_secondary).child(label))
                    .on_click(move |_, _, cx| settings::update(cx, |s| s.tint = color))
            };
            let mut grid = div().px_4().py_3().flex().flex_wrap().gap_2();
            grid = grid.child(tile(0, t!("Varsayılan").to_string(), None, tint.is_none()));
            for (i, (name, c)) in TINTS.iter().enumerate() {
                grid = grid.child(tile(i + 1, crate::i18n::t(name).to_string(), Some(*c), tint == Some(*c)));
            }
            vec![grid.into_any_element()]
        },
        cx,
    ));
    // background image
    let img = s.background_image.clone();
    let opacity = s.background_opacity;
    let pp = *p;
    let img_desc = img.as_ref().map(|i| i.display().to_string());
    v.push(expander(
        "bgimg",
        p,
        L::Image,
        t!("Arka plan resmi"),
        Some(img_desc.as_deref().unwrap_or(t!("Yok"))),
        Some(button("bg-browse", p, t!("Gözat"), |window, cx| pick_into(window, cx, t!("Arka plan resmi"), PickTarget::BackgroundImage))),
        move || {
            vec![
                sub(
                    &pp,
                    t!("Görünürlük"),
                    None,
                    dropdown(
                        "bg-opacity",
                        &pp,
                        (opacity * 100.).round() as u32,
                        vec![(10, "%10".into()), (20, "%20".into()), (35, "%35".into()), (50, "%50".into())],
                        |s, v| s.background_opacity = v as f32 / 100.,
                    ),
                ),
                sub(&pp, t!("Resmi kaldır"), None, button("bg-clear", &pp, t!("Kaldır"), |_, cx| settings::update(cx, |s| s.background_image = None))),
            ]
        },
        cx,
    ));
    // font
    let fonts = font_choices(cx);
    let current_font = s.font.clone().unwrap_or_default();
    let mut font_opts: Vec<(usize, String)> = vec![(0, t!("Varsayılan").to_string())];
    font_opts.extend(fonts.iter().enumerate().map(|(i, f)| (i + 1, f.clone())));
    let cur_ix = fonts.iter().position(|f| *f == current_font).map(|i| i + 1).unwrap_or(0);
    let fonts2 = fonts.clone();
    v.push(card(
        p,
        L::Type,
        t!("Yazı tipi"),
        Some(t!("Arayüzün yazı tipi ailesi ve metin boyutu; seçim hemen uygulanır. Kendi yazı tipi dosyanızı da ekleyebilirsiniz.")),
        h_flex()
            .gap_2()
            .items_center()
            .child(select_box("font", p, font_opts.iter().find(|(i, _)| *i == cur_ix).map(|x| x.1.clone()).unwrap_or_default(), move |_| {
                font_opts
                    .iter()
                    .map(|(i, l)| {
                        let name = if *i == 0 { None } else { fonts2.get(i - 1).cloned() };
                        Choice::new(l.clone(), *i == cur_ix, move |_, cx| {
                            let n = name.clone();
                            settings::update(cx, |s| s.font = n)
                        })
                    })
                    .collect()
            }))
            // the text size (the windows' rem size follows the theme's font size)
            .child(select_box("font-size", p, ui_size_label(s.font_size), {
                let now = s.font_size;
                move |_| {
                    UI_SIZES
                        .iter()
                        .copied()
                        .map(|n| Choice::new(ui_size_label(n), n == now, move |_, cx| settings::update(cx, |s| s.font_size = n)))
                        .collect()
                }
            }))
            // a font file of the user's own: registered now and again at the next start
            .child(button("font-add", p, t!("Yazı tipi ekle…"), |window, cx| {
                let rx = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some(t!("Yazı tipi dosyası seç").into()),
                });
                cx.spawn(async move |cx| {
                    if let Ok(Ok(Some(paths))) = rx.await
                        && let Some(path) = paths.into_iter().next()
                    {
                        let _ = cx.update(|cx| crate::settings::add_custom_font(cx, &path));
                    }
                })
                .detach();
                let _ = window;
            }))
            .into_any_element(),
    ));
    // the terminal panel's own font (the shell under the file list)
    let tfonts = font_choices(cx);
    let term_current = s.terminal_font.clone().unwrap_or_default();
    let mut term_opts: Vec<(usize, String)> = vec![(0, format!("{} (Menlo)", t!("Varsayılan")))];
    term_opts.extend(tfonts.iter().enumerate().map(|(i, f)| (i + 1, f.clone())));
    let term_ix = tfonts.iter().position(|f| *f == term_current).map(|i| i + 1).unwrap_or(0);
    let tfonts2 = tfonts.clone();
    let term_size = s.terminal_font_size.unwrap_or(12);
    const TERM_SIZES: [u32; 8] = [10, 11, 12, 13, 14, 16, 18, 20];
    v.push(card(
        p,
        L::Terminal,
        t!("Terminal yazı tipi"),
        Some(t!("Alt paneldeki terminalin yazı tipi ve boyutu.")),
        h_flex()
            .gap_2()
            .items_center()
            .child(select_box("term-font", p, term_opts.iter().find(|(i, _)| *i == term_ix).map(|x| x.1.clone()).unwrap_or_default(), move |_| {
                term_opts
                    .iter()
                    .map(|(i, l)| {
                        let name = if *i == 0 { None } else { tfonts2.get(i - 1).cloned() };
                        Choice::new(l.clone(), *i == term_ix, move |_, cx| {
                            let n = name.clone();
                            settings::update(cx, |s| s.terminal_font = n)
                        })
                    })
                    .collect()
            }))
            .child(select_box("term-size", p, format!("{term_size} px"), move |_| {
                TERM_SIZES
                    .iter()
                    .copied()
                    .map(|n| Choice::new(format!("{n} px"), n == term_size, move |_, cx| settings::update(cx, |s| s.terminal_font_size = (n != 12).then_some(n))))
                    .collect()
            }))
            .into_any_element(),
    ));
    // the text colour (the theme's own by default)
    let default_text: u32 = Rgba::from(p.text).into();
    v.push(card(
        p,
        L::Palette,
        t!("Metin rengi"),
        Some(t!("Arayüz metinlerinin rengi. Varsayılan, temanın kendi rengidir (koyu temada beyaz, açık temada koyu).")),
        color_control(
            p,
            "text-color",
            "text-color-default",
            "text-color-own",
            s.text_color,
            &TEXT_COLOR_PRESETS,
            default_text,
            t!("Metin rengi"),
            |s, c| s.text_color = c,
        ),
    ));
    v.push(card(p, L::PanelTop, t!("Araç çubuğunu göster"), Some(HINT_TOOLBAR), sw("toolbar", p, s.show_toolbar, |s, v| s.show_toolbar = v)));
    v.push(card(p, L::PanelBottom, t!("Durum çubuğunu göster"), None, sw("statusbar", p, s.show_statusbar, |s, v| s.show_statusbar = v)));
    v.push(card(p, L::PanelRight, t!("Önizleme paneli"), Some(HINT_PREVIEW), sw("preview", p, s.preview_open, |s, v| s.preview_open = v)));
    v.push(card(
        p,
        L::PanelBottom,
        t!("Önizleme paneli yeri"),
        Some(t!("Sağda: dosya listesinin yanında. Altta: listenin altında, tüm genişlikte; yüksekliği üst kenarından sürükleyerek ayarlanır")),
        dropdown(
            "preview-position",
            p,
            s.preview_position,
            vec![(rf_core::previewpane::PreviewPos::Right, t!("Sağda").into()), (rf_core::previewpane::PreviewPos::Bottom, t!("Altta").into())],
            |s, v| s.preview_position = v,
        ),
    ));
    let hidden = s.sidebar_hidden.clone();
    #[cfg(windows)]
    let libs = s.show_libraries;
    let (tree_on, tree_follow) = (s.sidebar_tree, s.sidebar_tree_follow);
    let pp = *p;
    v.push(expander(
        "sidebar",
        p,
        L::PanelLeft,
        t!("Kenar çubuğu bölümleri"),
        None,
        None,
        move || {
            let shown = |k: &str| !hidden.iter().any(|h| h == k);
            vec![
                // macOS shows mounted volumes, not drives: the same section, named as the Finder does
                sub(&pp, if cfg!(target_os = "macos") { t!("Birimler") } else { t!("Sürücüler") }, None, switch("sb-drives", &pp, shown("drives"), {
                    let on = shown("drives");
                    move |_, cx| settings::update(cx, |s| show_section(s, "drives", !on))
                })),
                sub(&pp, if cfg!(target_os = "macos") { t!("Bulut") } else { t!("Bulut ve Linux") }, None, switch("sb-cloud", &pp, shown("cloud"), {
                    let on = shown("cloud");
                    move |_, cx| settings::update(cx, |s| show_section(s, "cloud", !on))
                })),
                // (Windows Libraries; `rf-mac` lists none, so the switch would never show anything)
                #[cfg(windows)]
                sub(&pp, t!("Kütüphaneler"), Some(t!("Sabitlenenlerle aynı klasörleri gösterir")), switch("sb-libs", &pp, libs, move |_, cx| {
                    settings::update(cx, |s| s.show_libraries = !libs)
                })),
                // (network locations come from the Windows shell; macOS mounts shares under /Volumes)
                #[cfg(windows)]
                sub(&pp, t!("Ağ"), None, switch("sb-net", &pp, shown("network"), {
                    let on = shown("network");
                    move |_, cx| settings::update(cx, |s| show_section(s, "network", !on))
                })),
                sub(&pp, t!("Etiketler"), None, switch("sb-tags", &pp, shown("tags"), {
                    let on = shown("tags");
                    move |_, cx| settings::update(cx, |s| show_section(s, "tags", !on))
                })),
                // the folder tree (crate::sidebar_tree)
                sub(&pp, t!("Klasör ağacı"), Some(if cfg!(target_os = "macos") {
                    t!("Kenar çubuğunun altına, birimleri ve kullanıcı klasörünü açılıp kapanan bir ağaç olarak gösteren Klasörler bölümü ekler")
                } else {
                    t!("Kenar çubuğunun altına, sürücüleri ve kullanıcı klasörünü açılıp kapanan bir ağaç olarak gösteren Klasörler bölümü ekler")
                }), switch("sb-tree", &pp, tree_on, move |_, cx| {
                    settings::update(cx, |s| s.sidebar_tree = !tree_on)
                })),
                sub(&pp, t!("Açık klasörü izle"), Some(t!("Gezindikçe ağaç, açık klasöre giden dalı açar, klasörü seçili gösterir ve görünür yere kaydırır")), switch("sb-tree-follow", &pp, tree_follow, move |_, cx| {
                    settings::update(cx, |s| s.sidebar_tree_follow = !tree_follow)
                })),
            ]
        },
        cx,
    ));
    let (bar_hidden, bar_extra) = (s.toolbar_hidden.clone(), s.toolbar_extra.clone());
    v.push(expander(
        "toolbar-buttons",
        p,
        L::PanelTop,
        t!("Araç çubuğu düğmeleri"),
        None,
        None,
        move || {
            // (key, id, label, off unless asked for)
            const BUTTONS: [(&str, &str, &str, bool); 16] = [
                ("new", "tb-new", "Yeni", false),
                ("newfolder", "tb-newfolder", "Yeni klasör", true),
                ("cut", "tb-cut", "Kes", false),
                ("copy", "tb-copy", "Kopyala", false),
                ("paste", "tb-paste", "Yapıştır", false),
                ("rename", "tb-rename", "Yeniden adlandır", false),
                ("share", "tb-share", "Paylaş", false),
                ("delete", "tb-delete", "Sil", false),
                ("props", "tb-props", "Özellikler", false),
                ("terminal", "tb-terminal", "Terminalde aç", true),
                ("hidden", "tb-hidden", "Gizli öğeleri göster/gizle", true),
                ("refresh", "tb-refresh", "Yenile", true),
                ("filter", "tb-filter", "Filtrele", false),
                ("sort", "tb-sort", "Sırala ve gruplandır", false),
                ("view", "tb-view", "Görünüm", false),
                ("preview", "tb-preview", "Önizleme paneli", false),
            ];
            BUTTONS
                .iter()
                .map(|&(key, id, label, optional)| {
                    let shown = if optional { bar_extra.iter().any(|k| k == key) } else { !bar_hidden.iter().any(|k| k == key) };
                    sub(
                        &pp,
                        crate::i18n::t(label),
                        None,
                        switch(id, &pp, shown, move |_, cx| {
                            settings::update(cx, |s| {
                                let list = if optional { &mut s.toolbar_extra } else { &mut s.toolbar_hidden };
                                list.retain(|k| k != key);
                                // (the optional ones are listed when on, the others when off)
                                if shown != optional {
                                    list.push(key.to_string());
                                }
                            })
                        }),
                    )
                })
                .collect()
        },
        cx,
    ));
    let home_hidden = s.home_hidden.clone();
    v.push(expander(
        "home-sections",
        p,
        L::LayoutDashboard,
        t!("Gösterge paneli bölümleri"),
        None,
        None,
        move || {
            // the same sections the Home page draws: devices and network locations come from the Windows shell, and macOS has
            // neither, so those switches are left out there
            #[cfg(target_os = "macos")]
            let sections: &[(&str, &str, &str)] = &[
                ("quick", "hm-quick", "Hızlı Erişim"),
                ("drives", "hm-drives", "Birimler"),
                ("tags", "hm-tags", "Etiketler"),
                ("recent", "hm-recent", "Son kullanılanlar"),
            ];
            #[cfg(not(target_os = "macos"))]
            let sections: &[(&str, &str, &str)] = &[
                ("quick", "hm-quick", "Hızlı Erişim"),
                ("drives", "hm-drives", "Sürücüler"),
                ("devices", "hm-devices", "Cihazlar"),
                ("network", "hm-network", "Ağ konumları"),
                ("tags", "hm-tags", "Etiketler"),
                ("recent", "hm-recent", "Son kullanılanlar"),
            ];
            sections
                .iter()
                .map(|&(key, id, label)| {
                    let on = !home_hidden.iter().any(|h| h == key);
                    sub(&pp, crate::i18n::t(label), None, switch(id, &pp, on, move |_, cx| settings::update(cx, |s| show_home_section(s, key, !on))))
                })
                .collect()
        },
        cx,
    ));
    v
}

fn hsla_alpha(c: u32, a: f32) -> Hsla {
    let mut h: Hsla = rgb(c).into();
    h.a = a;
    h
}

/// Installed UI-friendly fonts (curated, only those present). The Windows list is the Fluent set; the macOS one is the system
/// faces and the same widespread app fonts, so the menu is not a row of Windows-only names that are never installed.
fn font_choices(cx: &App) -> Vec<String> {
    let all: HashSet<String> = cx.text_system().all_font_names().into_iter().collect();
    #[cfg(not(target_os = "macos"))]
    const CURATED: [&str; 14] = [
        "Segoe UI Variable Text",
        "Segoe UI",
        "Inter",
        "Aptos",
        "Calibri",
        "Arial",
        "Verdana",
        "Tahoma",
        "Roboto",
        "Open Sans",
        "Noto Sans",
        "Source Sans 3",
        "Cascadia Code",
        "Consolas",
    ];
    #[cfg(target_os = "macos")]
    const CURATED: [&str; 14] = [
        "Helvetica Neue",
        "Helvetica",
        "SF Pro Text",
        "SF Pro Display",
        "Inter",
        "Aptos",
        "Arial",
        "Roboto",
        "Open Sans",
        "Noto Sans",
        "Source Sans 3",
        "SF Mono",
        "Menlo",
        "Monaco",
    ];
    let mut v: Vec<String> = CURATED.iter().filter(|f| all.contains(**f)).map(|f| f.to_string()).collect();
    // The font the user added: always offered, so it shows as selected (and can be picked again
    // after another font) instead of the list saying "Default" while the UI wears it. It is kept
    // even when `all_font_names` does not list it: that list has families, and a font file's own
    // name may be a full name ("AradFD Medium" for the family "AradFD"), which the system still
    // resolves.
    if let Some(f) = crate::settings::custom_font_family()
        && !v.contains(&f)
    {
        v.push(f);
    }
    v
}

fn layout(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    use rf_core::SortKey;
    let mut v = vec![
        card(
            p,
            L::FolderSync,
            t!("Düzen ve sıralamayı tüm klasörlerde eşitle"),
            Some(t!("Kapalıyken her klasör kendi görünümünü ve sıralamasını hatırlar.")),
            sw("sync-layout", p, s.sync_layout, |s, v| s.sync_layout = v),
        ),
        card(
            p,
            L::LayoutGrid,
            t!("Varsayılan düzen"),
            Some(t!("Uyarlanabilir: çoğunlukla resim/video olan klasörler ızgarada açılır.")),
            dropdown(
                "view",
                p,
                s.default_view,
                vec![
                    (DefaultView::Details, t!("Ayrıntılar").into()),
                    (DefaultView::Grid, t!("Izgara").into()),
                    (DefaultView::Columns, t!("Sütunlar").into()),
                    (DefaultView::Adaptive, t!("Uyarlanabilir").into()),
                ],
                |s, v| s.default_view = v,
            ),
        ),
        section(p, t!("Sıralama ve gruplama")),
        card(
            p,
            L::ArrowUpDown,
            t!("Sırala"),
            None,
            dropdown(
                "sort",
                p,
                s.default_sort,
                vec![
                    (SortKey::Name, t!("Ad").into()),
                    (SortKey::Modified, t!("Değiştirme tarihi").into()),
                    (SortKey::Created, t!("Oluşturma tarihi").into()),
                    (SortKey::Type, t!("Tür").into()),
                    (SortKey::Size, t!("Boyut").into()),
                ],
                |s, v| s.default_sort = v,
            ),
        ),
        card(p, L::ArrowDownWideNarrow, t!("Azalan sırada"), None, sw("sort-desc", p, s.default_sort_desc, |s, v| s.default_sort_desc = v)),
        card(p, L::FolderUp, t!("Önce klasörler"), None, sw("dirs-first", p, s.folders_first, |s, v| s.folders_first = v)),
        card(
            p,
            L::ListTree,
            t!("Gruplandır"),
            None,
            dropdown(
                "group",
                p,
                group_ix(&s.default_group),
                vec![
                    (0, t!("Yok").into()),
                    (1, t!("Ad").into()),
                    (2, t!("Tür").into()),
                    (3, t!("Değiştirme tarihi").into()),
                    (4, t!("Boyut").into()),
                    (5, t!("Oluşturma tarihi").into()),
                    (6, t!("Yıl").into()),
                    (7, t!("Ay").into()),
                    (8, t!("Gün").into()),
                    (9, t!("Etiket").into()),
                ],
                |s, v| s.default_group = crate::folder_view::GroupBy::ALL[v.min(9)].1.into(),
            ),
        ),
        section(p, t!("Ayrıntılar görünümü")),
    ];
    let c = s.columns.clone();
    let pp = *p;
    v.push(expander(
        "columns",
        p,
        L::Columns3,
        t!("Sütunlar"),
        Some(t!("Ad sütunu her zaman görünür")),
        None,
        move || {
            type Set = fn(&mut Settings, bool);
            let rows: [(&str, bool, Set); 11] = [
                (t!("Değiştirme tarihi"), c.modified, |s, v| s.columns.modified = v),
                (t!("Oluşturma tarihi"), c.created, |s, v| s.columns.created = v),
                (t!("Tür"), c.kind, |s, v| s.columns.kind = v),
                (t!("Boyut"), c.size, |s, v| s.columns.size = v),
                (t!("Dosya etiketi"), c.tags, |s, v| s.columns.tags = v),
                (t!("Git durumu"), c.git, |s, v| s.columns.git = v),
                (t!("Eşitleme durumu"), c.sync, |s, v| s.columns.sync = v),
                (t!("Son commit mesajı"), c.git_message, |s, v| s.columns.git_message = v),
                (t!("Commit yazarı"), c.git_author, |s, v| s.columns.git_author = v),
                (t!("Commit tarihi"), c.git_date, |s, v| s.columns.git_date = v),
                (t!("Commit hash"), c.git_hash, |s, v| s.columns.git_hash = v),
            ];
            rows.into_iter()
                .enumerate()
                .map(|(i, (label, on, set))| sub(&pp, label, None, switch(("col-sw", i), &pp, on, move |_, cx| settings::update(cx, |s| set(s, !on)))))
                .collect()
        },
        cx,
    ));
    v
}

pub fn group_ix(g: &str) -> usize {
    crate::folder_view::GroupBy::ALL.iter().position(|(_, name)| *name == g).unwrap_or(0)
}

fn files(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    let mut v = vec![section(p, t!("Görünüm"))];
    let (h, dot) = (s.show_hidden, s.show_dot_files);
    #[cfg(windows)]
    let sys = s.show_system_files;
    let pp = *p;
    v.push(expander(
        "hidden",
        p,
        L::EyeOff,
        t!("Gizli öğeler"),
        None,
        None,
        move || {
            vec![
                sub(&pp, t!("Gizli öğeleri göster"), Some(HINT_HIDDEN), switch("h1", &pp, h, move |_, cx| settings::update(cx, |s| s.show_hidden = !h))),
                #[cfg(windows)]
                sub(
                    &pp,
                    t!("Korunan işletim sistemi dosyalarını göster"),
                    Some(t!("desktop.ini, thumbs.db gibi sistem dosyaları")),
                    switch("h2", &pp, sys, move |_, cx| settings::update(cx, |s| s.show_system_files = !sys)),
                ),
                sub(
                    &pp,
                    t!("Nokta ile başlayan dosyaları göster"),
                    Some(t!("Kapalıyken .git, .config gibi öğeler gizli sayılır")),
                    switch("h3", &pp, dot, move |_, cx| settings::update(cx, |s| s.show_dot_files = !dot)),
                ),
            ]
        },
        cx,
    ));
    v.push(card(p, L::FileType, t!("Dosya uzantılarını göster"), None, sw("ext", p, s.show_extensions, |s, v| s.show_extensions = v)));
    v.push(card(p, L::Image, t!("Küçük resimleri göster"), None, sw("thumbs", p, s.show_thumbnails, |s, v| s.show_thumbnails = v)));
    v.push(card(p, L::SquareCheck, t!("Seçerken onay kutularını göster"), None, sw("checkboxes", p, s.show_checkboxes, |s, v| s.show_checkboxes = v)));

    v.push(section(p, t!("Davranışlar")));
    v.push(card(
        p,
        L::MousePointerClick,
        t!("Öğeleri tek tıklamayla aç"),
        None,
        dropdown(
            "single-click",
            p,
            s.single_click,
            vec![(ClickPref::Never, t!("Asla").into()), (ClickPref::Folders, t!("Yalnızca klasörler").into()), (ClickPref::Always, t!("Her zaman").into())],
            |s, v| s.single_click = v,
        ),
    ));
    v.push(card(p, L::SquarePlus, t!("Klasörleri yeni sekmede aç"), None, sw("dir-newtab", p, s.open_folders_in_new_tab, |s, v| s.open_folders_in_new_tab = v)));
    v.push(card(
        p,
        L::Trash,
        t!("Silmeden önce onay iste"),
        None,
        dropdown(
            "confirm-del",
            p,
            s.confirm_delete,
            vec![
                (DeletePref::Always, t!("Her zaman").into()),
                (DeletePref::PermanentOnly, t!("Yalnızca kalıcı silmede").into()),
                (DeletePref::Never, t!("Asla").into()),
            ],
            |s, v| s.confirm_delete = v,
        ),
    ));
    v.push(card(p, L::TriangleAlert, t!("Uzantı değişince uyar"), None, sw("ext-warn", p, s.warn_extension_change, |s, v| s.warn_extension_change = v)));
    v.push(card(p, L::MousePointer, t!("Üzerine gelince seç"), None, sw("hover-sel", p, s.select_on_hover, |s, v| s.select_on_hover = v)));
    v.push(card(p, L::ArrowUp, t!("Boş alana çift tıklayınca üst klasöre çık"), None, sw("dbl-up", p, s.double_click_up, |s, v| s.double_click_up = v)));
    v.push(card(p, L::FolderUp, t!("Yukarı çıkınca önceki klasörü seç"), None, sw("prev-sel", p, s.select_previous_on_up, |s, v| s.select_previous_on_up = v)));
    v.push(card(
        p,
        L::SquareTerminal,
        t!("Adres çubuğundan komut çalıştır"),
        Some(if cfg!(target_os = "macos") {
            t!("Adres çubuğuna yazılan metin var olan bir yer değilse program olarak aranır (open, code, subl…) ve açık klasörde başlatılır; Enter ile onaylanır")
        } else {
            t!("Adres çubuğuna yazılan metin var olan bir yer değilse program olarak aranır (cmd, powershell, wt…) ve açık klasörde başlatılır; Enter ile onaylanır")
        }),
        sw("addr-cmd", p, s.address_commands, |s, v| s.address_commands = v),
    ));
    v.push(card(
        p,
        L::FileArchive,
        t!("Arşivleri klasör gibi aç"),
        Some(t!("ZIP, 7z ve tar dosyalarının içine çift tıklayarak girilir; içindeki dosyalar açılınca geçici bir klasöre çıkarılır")),
        sw("browse-arc", p, s.browse_archives, |s, v| s.browse_archives = v),
    ));
    v.push(card(
        p,
        L::FolderOutput,
        t!("Çıkardıktan sonra klasörü aç"),
        Some(t!("Bir arşiv yeni bir klasöre çıkarılınca o klasör yeni sekmede açılır")),
        sw("open-extracted", p, s.open_after_extract, |s, v| s.open_after_extract = v),
    ));
    #[cfg(windows)]
    v.push(card(
        p,
        L::Search,
        t!("Aramada Windows dizinini kullan"),
        Some(t!("Dizinlenmiş klasörlerde dosya içerikleri de aranır ve kind:picture, size:>10MB gibi filtreler çalışır")),
        sw("search-index", p, s.search_index, |s, v| s.search_index = v),
    ));
    v.push(card(
        p,
        L::Zap,
        t!("Hızlı arama dizini"),
        Some(&name_index_status()),
        sw("name-index", p, s.name_index, |s, v| s.name_index = v),
    ));
    if s.name_index {
        v.push(index_exclusions(p, s));
    }
    v.push(card(
        p,
        L::HardDrive,
        t!("Boyut biçimi"),
        None,
        dropdown(
            "size-fmt",
            p,
            s.decimal_sizes,
            vec![(false, t!("İkili (1 KB = 1024 bayt)").into()), (true, t!("Ondalık (1 KB = 1000 bayt)").into())],
            |s, v| {
                s.decimal_sizes = v;
                s.size_format_chosen = true;
            },
        ),
    ));
    let pp = *p;
    v.push(expander(
        "folder-sizes",
        p,
        L::FolderSearch,
        t!("Klasör boyutlarını hesapla"),
        Some(t!("Boyut sütununda klasörlerin toplam boyutu gösterilir")),
        Some(sw("calc-sizes", p, s.calculate_folder_sizes, |s, v| s.calculate_folder_sizes = v)),
        move || {
            vec![
                h_flex()
                    .mx_4()
                    .my_2()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .rounded(theme::RADIUS_SM)
                    .bg(hsla_alpha(0xFCE100, 0.12))
                    .child(Icon::new(L::CircleAlert).size(px(14.)).text_color(rgb(0xFCE100)))
                    .child(div().text_xs().text_color(pp.text).child(t!("Büyük klasörlerde disk ve işlemci yükü artabilir; hesap arka planda yapılır, arayüz donmaz.")))
                    .into_any_element(),
            ]
        },
        cx,
    ));

    v.push(card(
        p,
        L::HardDrive,
        t!("Klasörlerde disk üzerindeki boyutu göster"),
        Some(t!("Boyut sütunu klasörler için dosya boyutlarının toplamı yerine kümelere yuvarlanmış boyutu gösterir; sıralama da buna göre yapılır")),
        sw("folder-on-disk", p, s.folder_size_on_disk, |s, v| s.folder_size_on_disk = v),
    ));

    // Files' folder aliases: "@name" in the address box
    // (drive letters and Explorer's own drive policy are Windows' (`rf-mac` has neither): the hidden-drives card is left out on macOS,
    // where a volume is hidden by unmounting it)
    #[cfg(windows)]
    v.push(section(p, t!("Sürücüler")));
    #[cfg(windows)]
    v.push(hidden_drives_card(p, s));
    v.push(section(p, t!("Klasör takma adları")));
    let aliases: Vec<(String, std::path::PathBuf)> = s.folder_aliases.iter().map(|(n, p)| (n.clone(), p.clone())).collect();
    let count = aliases.len();
    v.push(expander(
        "aliases",
        p,
        L::AtSign,
        t!("Takma adlar"),
        Some(t!("Adres çubuğuna @ad yazarak klasöre gidin. Eklemek için bir klasöre sağ tıklayıp \"Takma ad ver…\" seçin.")),
        Some(div().text_sm().text_color(p.text_secondary).child(count.to_string()).into_any_element()),
        move || {
            if aliases.is_empty() {
                return vec![sub(&pp, t!("Henüz takma ad yok"), None, div().into_any_element())];
            }
            aliases
                .into_iter()
                .enumerate()
                .map(|(i, (name, path))| {
                    let key = name.clone();
                    sub(
                        &pp,
                        &format!("@{name}"),
                        Some(&path.to_string_lossy()),
                        button(("alias-rm", i), &pp, t!("Kaldır"), move |_, cx| {
                            let key = key.clone();
                            settings::update(cx, move |s| {
                                s.folder_aliases.remove(&key);
                            });
                        }),
                    )
                })
                .collect()
        },
        cx,
    ));
    v
}

/// Whether this build runs the command: mapping and disconnecting network drives is the Windows shell, and the folder organizer is
/// part of the Windows build (`organizer_mac` only keeps the names). Listing them under keyboard shortcuts on macOS would offer
/// commands that do nothing.
fn action_available(action: &str) -> bool {
    cfg!(windows) || !matches!(action, "MapNetworkDrive" | "DisconnectNetworkDrive" | "OrganizeFolder")
}

/// The command's name on this platform (macOS calls its bin the Trash, not the Recycle Bin).
fn action_label(label: &'static str) -> SharedString {
    if cfg!(target_os = "macos") {
        match label {
            "Geri dönüşüm kutusu" => t!("Çöp Sepeti").into(),
            "Geri dönüşüm kutusuna taşı" => t!("Çöp Sepetine taşı").into(),
            _ => crate::i18n::t(label).into(),
        }
    } else {
        crate::i18n::t(label).into()
    }
}

/// The keys a command shows. The app binds the Finder-style Command keys on macOS alongside the Explorer ones, so the built-in
/// "Ctrl+…" list would teach shortcuts that are not the native ones there. A command with no macOS binding keeps what it has.
fn action_keys(action: &str, keys: &'static str) -> String {
    if cfg!(target_os = "macos") {
        let mac = match action {
            "NewTab" => "Cmd+T",
            "NewWindow" => "Cmd+N",
            "CloseTab" => "Cmd+W",
            "DuplicateTab" => "Cmd+Shift+K",
            "ReopenClosedTab" => "Cmd+Shift+T",
            "NewFolder" => "Cmd+Shift+N",
            "Refresh" => "Cmd+R",
            "RestartApp" => "Cmd+Option+Shift+R",
            "GoBack" => "Cmd+[",
            "GoForward" => "Cmd+]",
            "GoUp" => "Cmd+↑",
            "GoHome" => "Cmd+Shift+H",
            "GoSettings" => "Cmd+,",
            "FocusAddress" => "Cmd+L",
            "GoToFolder" => "Cmd+Shift+G",
            "OpenSelected" => "Cmd+↓",
            "RenameItem" => "Return",
            "MoveHere" => "Cmd+Option+V",
            "DuplicateItems" => "Cmd+D",
            "FocusSearch" => "Cmd+F",
            "ToggleHidden" => "Cmd+Shift+.",
            "ViewDetails" => "Cmd+2",
            "ViewGrid" => "Cmd+1",
            "ViewColumns" => "Cmd+3",
            "ViewCards" => "Cmd+4",
            "ViewList" => "Cmd+5",
            "ZoomIn" => "Cmd+=",
            "ZoomOut" => "Cmd+-",
            "AddToShelf" => "Cmd+Shift+S",
            "ToggleDualPane" => "Ctrl+Shift+D",
            "CloseActivePane" => "Cmd+Shift+W",
            "TogglePreview" => "Cmd+Option+P",
            "ToggleSidebar" => "Cmd+Option+B",
            "OpenTerminal" => "Cmd+Shift+`",
            "ToggleTheme" => "Cmd+Option+T",
            "OpenInNewWindow" => "Cmd+Enter",
            "SelectAll" => "Cmd+A",
            "ToggleSelection" => "Ctrl+Space",
            "CopyItems" => "Cmd+C",
            "CutItems" => "Cmd+X",
            "PasteItems" => "Cmd+V",
            "PasteIntoSelected" => "Cmd+Shift+V",
            "DeleteItems" => "Cmd+⌫",
            "CopyPath" => "Cmd+Option+C",
            "CopyPathQuoted" => "Cmd+Shift+C",
            "Properties" => "Cmd+I",
            _ => keys,
        };
        mac.to_string()
    } else {
        keys.to_string()
    }
}

fn actions(p: &Palette, cx: &mut App) -> Vec<AnyElement> {
    let mut grid = div().px_4().py_3().flex().flex_wrap().gap_x_6().gap_y_0p5();
    let capturing = crate::keymap_editor::capturing(cx);
    // (commands this build does not run are left out of the list and of the clash check)
    let entries: Vec<_> = crate::command_palette::shortcut_entries().into_iter().filter(|(_, _, a)| action_available(a)).collect();
    let conflicts = crate::keymap_editor::conflicts(&entries, &|a| crate::keymap_editor::custom_keys(a, cx));
    for (i, (label, keys, action)) in entries.into_iter().enumerate() {
        let custom = crate::keymap_editor::custom_keys(&action, cx);
        // another command has the same keys: both are marked, hovering says which
        let clash = conflicts.get(&action).map(|other| format!("{} {}", t!("Aynı kısayol:"), action_label(other)));
        let waiting = capturing.as_deref() == Some(action.as_str());
        let shown: SharedString = if waiting {
            t!("Tuşlara basın…").into()
        } else if let Some(k) = &custom {
            crate::keymap_editor::pretty(k).into()
        } else if keys.is_empty() {
            "—".into()
        } else {
            action_keys(&action, keys).into()
        };
        let act = action.clone();
        let reset_act = action.clone();
        grid = grid.child(
            h_flex()
                .id(("kb", i))
                .w(px(380.))
                .h(px(32.))
                .px_2()
                .rounded(theme::RADIUS_SM)
                .justify_between()
                .items_center()
                .text_sm()
                .cursor_pointer()
                .hover(|s| s.bg(p.pressed))
                .when(waiting, |d| d.bg(p.selection))
                .on_click(move |_, window, cx| {
                    crate::keymap_editor::start(act.clone(), cx);
                    window.refresh();
                })
                .child(action_label(label))
                .child(
                    h_flex()
                        .id(("kb-keys", i))
                        .gap_1()
                        .items_center()
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(p.border)
                                .text_xs()
                                .text_color(if clash.is_some() && !waiting {
                                    p.danger
                                } else if waiting || custom.is_some() {
                                    p.accent
                                } else {
                                    p.text_secondary
                                })
                                .when(clash.is_some() && !waiting, |d| d.border_color(p.danger))
                                .child(shown),
                        )
                        .when_some(clash.filter(|_| !waiting), |d, tip| {
                            d.tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                        })
                        .when(custom.is_some() && !waiting, |d| {
                            d.child(
                                div()
                                    .id(("kb-reset", i))
                                    .px_1()
                                    .rounded(theme::RADIUS_SM)
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .hover(|s| s.bg(p.pressed))
                                    .child("↺")
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        crate::keymap_editor::reset(&reset_act, cx);
                                        window.refresh();
                                    }),
                            )
                        }),
                ),
        );
    }
    vec![
        shell(p)
            .child(card_body(
                p,
                L::Keyboard,
                t!("Klavye kısayolları").into(),
                Some(t!("Değiştirmek için bir komuta tıklayıp yeni tuşlara basın (Esc: vazgeç). ↺ varsayılana döndürür.").into()),
                None,
            ))
            .child(div().h(px(1.)).bg(p.divider))
            .child(grid)
            .into_any_element(),
    ]
}

fn tags(p: &Palette, cx: &mut App) -> Vec<AnyElement> {
    let defs = cx.global::<crate::tags::Tags>().0.defs.clone();
    let mut list = v_flex().py_1();
    for d in defs {
        let (id, name, color) = (d.id, d.name.clone(), d.color);
        let rename_name = name.clone();
        list = list.child(
            h_flex()
                .min_h(px(48.))
                .pl(px(56.))
                .pr_4()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .id(("tag-color", id as usize))
                        .size(px(18.))
                        .rounded_full()
                        .bg(rgb(color))
                        .cursor_pointer()
                        .on_click(move |ev: &ClickEvent, window, cx| {
                            let items = TAG_COLORS
                                .iter()
                                .map(|(n, c)| {
                                    let c = *c;
                                    Item::action(crate::i18n::t(n), MenuIcon::Dot(rgb(c).into()), move |_, cx| crate::tags::update(cx, |t| t.recolor(id, c)))
                                        .checked(c == color)
                                })
                                .collect();
                            fluent_menu::show(Menu { quick: Vec::new(), items }, ev.position(), window, cx);
                        }),
                )
                .child(div().flex_1().text_sm().child(crate::i18n::td(&name)))
                .child(button(("tag-edit", id as usize), p, t!("Yeniden adlandır"), move |window, cx| {
                    tag_name_dialog(Some((id, rename_name.clone())), window, cx)
                }))
                .child(button(("tag-del", id as usize), p, t!("Sil"), move |window, cx| {
                    delete_tag_prompt(id, window, cx)
                })),
        );
    }
    vec![
        shell(p)
            .child(card_body(
                p,
                L::Tag,
                t!("Etiketler").into(),
                Some(t!("Renkli etiketlerle dosyaları klasörlerden bağımsız gruplayın. Renge tıklayarak değiştirin.").into()),
                Some(button("tag-new", p, t!("Yeni etiket"), |window, cx| tag_name_dialog(None, window, cx))),
            ))
            .child(div().h(px(1.)).bg(p.divider))
            .child(list)
            .into_any_element(),
    ]
}

pub(crate) const TAG_COLORS: [(&str, u32); 8] = [
    ("Kırmızı", 0xFF453A),
    ("Turuncu", 0xFF9F0A),
    ("Sarı", 0xFFD60A),
    ("Yeşil", 0x30D158),
    ("Turkuaz", 0x40C8E0),
    ("Mavi", 0x0A84FF),
    ("Mor", 0xBF5AF2),
    ("Gri", 0x8E8E93),
];

pub(crate) fn tag_name_dialog(existing: Option<(u32, String)>, window: &mut Window, cx: &mut App) {
    let title = if existing.is_some() { t!("Etiketi yeniden adlandır") } else { t!("Yeni etiket") };
    let initial = existing.as_ref().map(|e| e.1.clone()).unwrap_or_default();
    crate::prompt::show(
        title,
        None,
        Some((initial, t!("Etiket adı").to_string())),
        vec![
            crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |value, _, cx| {
                let name = value.unwrap_or_default().trim().to_string();
                if name.is_empty() {
                    return Err(t!("Bir ad yazın").to_string());
                }
                match existing {
                    Some((id, _)) => crate::tags::update(cx, |t| t.rename(id, &name)),
                    None => crate::tags::update(cx, |t| {
                        t.add(&name, TAG_COLORS[t.defs.len() % TAG_COLORS.len()].1);
                    }),
                }
                Ok(())
            }),
            crate::prompt::Button::cancel(),
        ],
        window,
        cx,
    );
}

/// Confirms and deletes a tag; shared by the Settings page and the sidebar's tag menu.
pub(crate) fn delete_tag_prompt(id: u32, window: &mut Window, cx: &mut App) {
    crate::prompt::show(
        t!("Etiket silinsin mi?"),
        Some(t!("Etiket tüm öğelerden kaldırılır. Dosyalar silinmez.").to_string()),
        None,
        vec![
            crate::prompt::Button::new(t!("Sil"), crate::prompt::Kind::Danger, move |_, _, cx| {
                crate::tags::update(cx, |t| t.remove(id));
                Ok(())
            }),
            crate::prompt::Button::cancel(),
        ],
        window,
        cx,
    );
}

/// Makes a tag from a name and puts it on `paths` (the context menu's "new tag").
pub(crate) fn new_tag_dialog_for(paths: Vec<std::path::PathBuf>, window: &mut Window, cx: &mut App) {
    crate::prompt::show(
        t!("Yeni etiket"),
        None,
        Some((String::new(), t!("Etiket adı").to_string())),
        vec![
            crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |value, _, cx| {
                let name = value.unwrap_or_default().trim().to_string();
                if name.is_empty() {
                    return Err(t!("Bir ad yazın").to_string());
                }
                let paths = paths.clone();
                crate::tags::update(cx, |t| {
                    let id = t.add(&name, TAG_COLORS[t.defs.len() % TAG_COLORS.len()].1);
                    t.toggle(&paths, id);
                });
                Ok(())
            }),
            crate::prompt::Button::cancel(),
        ],
        window,
        cx,
    );
}

fn dev(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    // The editors that are installed (`rf_win::editors`): each is a button that chooses it, and "automatic" is the first of them.
    // Looking for them asks the disk (the registry on Windows, /Applications here), so it runs on another thread and the page is
    // drawn again when the list is another one; while the page is open it is repeated now and then (an editor installed meanwhile
    // shows up). "Automatic" uses the first one, or `code` on the PATH when none is installed.
    static LOOKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let (editors, fresh) = rf_win::editors::peek();
    if !fresh && !LOOKING.swap(true, std::sync::atomic::Ordering::Relaxed) {
        cx.spawn(async move |cx| {
            let changed = cx.background_executor().spawn(async { rf_win::editors::refresh() }).await;
            LOOKING.store(false, std::sync::atomic::Ordering::Relaxed);
            if changed {
                let _ = cx.update(|cx| cx.refresh_windows());
            }
        })
        .detach();
    }
    let ide_label = if s.ide_path.is_empty() {
        match editors.first() {
            Some(editor) => format!("{}: {}", t!("Otomatik"), editor.name),
            None if cfg!(target_os = "macos") => t!("Otomatik (code komutu)").to_string(),
            None => t!("VS Code (otomatik)").to_string(),
        }
    } else {
        match rf_win::editors::name_of(&editors, std::path::Path::new(&s.ide_path)) {
            // (one of the installed editors: its name says it; its path beside it broke over three lines)
            Some(name) => name.to_string(),
            None => s.ide_path.clone(),
        }
    };
    let choices = editors.iter().enumerate().map(|(i, editor)| {
        let exe = editor.exe.display().to_string();
        button(("ide-editor", i), p, editor.name, move |_, cx| {
            let exe = exe.clone();
            settings::update(cx, move |s| s.ide_path = exe)
        })
    });
    vec![
        card(
            p,
            L::Code,
            t!("Durum çubuğunda \"Düzenleyicide aç\" düğmesi"),
            None,
            dropdown(
                "ide-btn",
                p,
                s.ide_button,
                vec![
                    (IdePref::GitRepos, t!("Git depolarında göster").into()),
                    (IdePref::Always, t!("Her zaman göster").into()),
                    (IdePref::Never, t!("Gösterme").into()),
                ],
                |s, v| s.ide_button = v,
            ),
        ),
        card(
            p,
            L::SquareTerminal,
            t!("Düzenleyici"),
            Some(&ide_label),
            h_flex()
                .gap_2()
                .flex_wrap()
                .justify_end()
                .children(choices)
                .child(button("ide-browse", p, t!("Gözat"), |window, cx| pick_into(window, cx, t!("Düzenleyici seç"), PickTarget::Ide)))
                .child(button("ide-reset", p, t!("Otomatik"), |_, cx| settings::update(cx, |s| s.ide_path.clear())))
                .into_any_element(),
        ),
    ]
}

/// DirectLook ayarı anahtarı (ayrı dosya `directlook.toml`; değişince DirectLook'a haber verilir).
fn lsw(id: &'static str, p: &Palette, on: bool, set: fn(&mut LookSettings, bool)) -> AnyElement {
    switch(id, p, on, move |_, cx| look_update(cx, |s| set(s, !on)))
}

fn look_update(cx: &mut App, f: impl FnOnce(&mut LookSettings)) {
    crate::look::config::update(cx, f);
    crate::look::ipc::send(crate::look::ipc::Msg::Reload, false);
}

fn ldropdown<T: Copy + PartialEq + 'static>(id: &'static str, p: &Palette, current: T, options: Vec<(T, String)>, set: fn(&mut LookSettings, T)) -> AnyElement {
    let label = options.iter().find(|(v, _)| *v == current).map(|(_, l)| l.clone()).unwrap_or_default();
    select_box(id, p, label, move |_| {
        options.iter().map(|(v, l)| {
            let v = *v;
            Choice::new(l.clone(), v == current, move |_, cx| look_update(cx, |s| set(s, v)))
        }).collect()
    })
}

/// DirectLook (Hızlı Bakış, ayrı program) ayarları.
fn look(p: &Palette, s: &Settings, cx: &mut App) -> Vec<AnyElement> {
    use crate::settings::LookImageTheme;
    #[cfg(windows)]
    use crate::settings::LookBackdrop;
    // DirectLook da yazabilir: sayfa her açılışta dosyadan okunur
    let l = LookSettings::load();
    let enabled = s.directlook_enabled;
    let mut v = vec![card(
        p,
        L::Eye,
        t!("DirectLook'u kullan"),
        Some(t!("Boşluk ile önizleme. Ayrı bir program olarak çalışır: Çanta'ı yavaşlatmaz, biri kapanınca öteki etkilenmez.")),
        switch("dl-enabled", p, enabled, move |_, cx| {
            settings::update(cx, |s| s.directlook_enabled = !enabled);
            if enabled {
                crate::look::ipc::send(crate::look::ipc::Msg::Quit, false);
            } else {
                crate::look::ipc::send(crate::look::ipc::Msg::Wake, true);
            }
        }),
    )];
    if !enabled {
        return v;
    }
    #[cfg(windows)]
    v.push(card(
        p,
        L::Monitor,
        t!("Explorer ve masaüstünde de Boşluk ile önizle"),
        Some(t!("DirectLook arka planda çalışır ve Windows başladığında açılır (bildirim alanında simge); Çanta kapalıyken de")),
        switch("look-wide", p, l.look_system_wide, {
            let on = l.look_system_wide;
            move |_, cx| {
                look_update(cx, |s| s.look_system_wide = !on);
                if let Some(exe) = crate::look::ipc::exe() {
                    if let Err(e) = rf_win::dialogs::set_start_with_windows_as("DirectLook", &exe, &["--background"], !on) {
                        log::warn!("DirectLook start with Windows: {e}");
                    }
                }
                crate::look::ipc::send(crate::look::ipc::Msg::Wake, true);
            }
        }),
    ));
    #[cfg(windows)]
    if l.look_system_wide && !l.look_ignore_quicklook && crate::look::system::quicklook_running() {
        v.push(card(
            p,
            L::TriangleAlert,
            t!("QuickLook çalışıyor"),
            Some(t!("İki uygulama aynı tuşu dinlemesin diye sistem geneli kısayol başlatılmadı")),
            button("look-force", p, t!("Yine de aç"), |window, cx| {
                look_update(cx, |s| s.look_ignore_quicklook = true);
                window.refresh();
            }),
        ));
    }
    let _ = cx;
    v.extend([
        section(p, t!("Pencere")),
        #[cfg(windows)]
        card(
            p,
            L::Layers,
            t!("Arka plan"),
            None,
            ldropdown(
                "look-backdrop",
                p,
                l.look_backdrop,
                vec![
                    (LookBackdrop::Mica, "Mica".into()),
                    (LookBackdrop::Acrylic, "Acrylic".into()),
                    (LookBackdrop::Tabbed, t!("Mica (sekmeli)").into()),
                    (LookBackdrop::None, t!("Düz renk").into()),
                ],
                |s, v| s.look_backdrop = v,
            ),
        ),
        card(p, L::PictureInPicture, t!("Her zaman üstte"), None, lsw("look-top", p, l.look_topmost, |s, v| s.look_topmost = v)),
        #[cfg(windows)]
        card(p, L::PanelBottom, t!("Görev çubuğunda göster"), None, lsw("look-taskbar", p, l.look_show_in_taskbar, |s, v| s.look_show_in_taskbar = v)),
        #[cfg(windows)]
        card(
            p,
            L::AppWindow,
            t!("Bildirim alanında DirectLook simgesi"),
            Some(t!("Çanta arka planda çalışırken gösterilmez: tek simge Çanta'ınkidir")),
            lsw("look-tray", p, l.look_tray_icon, |s, v| s.look_tray_icon = v),
        ),
        card(
            p,
            L::MousePointerClick,
            t!("Açılınca pencereyi odakla"),
            Some(if cfg!(target_os = "macos") {
                t!("Kapalıyken klavye Finder'da kalır: oklarla dosyalar arasında gezinilir")
            } else {
                t!("Kapalıyken klavye Explorer'da kalır: oklarla dosyalar arasında gezinilir")
            }),
            lsw("look-focus", p, l.look_focus_on_open, |s, v| s.look_focus_on_open = v),
        ),
        card(p, L::CircleX, t!("Başka pencereye geçince kapat"), Some(t!("Sabitlenmiş pencereler açık kalır")), lsw("look-lostfocus", p, l.look_close_on_lost_focus, |s, v| s.look_close_on_lost_focus = v)),
        card(p, L::Zap, t!("Geçiş animasyonu"), None, lsw("look-transition", p, l.look_transition, |s, v| s.look_transition = v)),
        card(p, L::RefreshCw, t!("Yeniden yükle düğmesi"), None, lsw("look-reload", p, l.look_show_reload, |s, v| s.look_show_reload = v)),
        card(p, L::FolderSync, t!("Dosya değişince yeniden yükle"), None, lsw("look-autoreload", p, l.look_auto_reload, |s, v| s.look_auto_reload = v)),
        section(p, t!("İçerik")),
        card(
            p,
            L::Image,
            t!("Resim zemini"),
            None,
            ldropdown(
                "look-imgtheme",
                p,
                l.look_image_theme,
                vec![(LookImageTheme::Dark, t!("Koyu").into()), (LookImageTheme::Light, t!("Açık").into())],
                |s, v| s.look_image_theme = v,
            ),
        ),
        card(p, L::RotateCw, t!("Videoları döngüde oynat"), None, lsw("look-loop", p, l.look_loop, |s, v| s.look_loop = v)),
        card(p, L::List, t!("Metinde satır numaraları"), Some(if cfg!(target_os = "macos") { t!("Önizlemede Option+L") } else { t!("Önizlemede Alt+L") }), lsw("look-lines", p, l.look_text_line_numbers, |s, v| s.look_text_line_numbers = v)),
        card(p, L::TextAlignJustify, t!("Metinde sözcük kaydırma"), Some(if cfg!(target_os = "macos") { t!("Önizlemede Option+Z") } else { t!("Önizlemede Alt+Z") }), lsw("look-wrap", p, l.look_text_wrap, |s, v| s.look_text_wrap = v)),
    ]);
    // text font and size
    let font_label = if l.look_text_font.is_empty() { t!("Varsayılan").to_string() } else { l.look_text_font.clone() };
    let cur_font = l.look_text_font.clone();
    let fonts = font_choices(cx);
    v.push(card(
        p,
        L::Type,
        t!("Metin yazı tipi"),
        None,
        select_box("look-font", p, font_label, move |_| {
            std::iter::once(String::new())
                .chain(fonts.iter().cloned())
                .map(|f| {
                    let label = if f.is_empty() { t!("Varsayılan").to_string() } else { f.clone() };
                    let sel = f == cur_font;
                    Choice::new(label, sel, move |_, cx| {
                        let f = f.clone();
                        look_update(cx, |s| s.look_text_font = f)
                    })
                })
                .collect()
        }),
    ));
    let cur_size = l.look_text_font_size.round() as u32;
    v.push(card(
        p,
        L::ALargeSmall,
        t!("Metin boyutu"),
        None,
        select_box("look-font-size", p, format!("{cur_size} px"), move |_| {
            [11u32, 12, 13, 14, 15, 16, 18, 20, 24]
                .into_iter()
                .map(|n| Choice::new(format!("{n} px"), n == cur_size, move |_, cx| look_update(cx, |s| s.look_text_font_size = n as f32)))
                .collect()
        }),
    ));
    // which file types DirectLook previews
    v.push(card(
        p,
        L::ListFilter,
        t!("Önizlenecek dosyalar"),
        None,
        ldropdown(
            "look-ext-mode",
            p,
            l.look_ext_allow_mode,
            vec![(false, t!("Hepsi, listedekiler hariç").to_string()), (true, t!("Yalnızca listedekiler").to_string())],
            |s, v| s.look_ext_allow_mode = v,
        ),
    ));
    let allow = l.look_ext_allow_mode;
    let list = if allow { l.look_ext_allowlist.clone() } else { l.look_ext_blocklist.clone() };
    let shown = if list.trim().is_empty() { "—".to_string() } else { list.clone() };
    v.push(card(
        p,
        L::CircleSlash,
        if allow { t!("Önizlenecek uzantılar") } else { t!("Önizlenmeyecek uzantılar") },
        Some(&shown),
        button("look-ext-edit", p, t!("Düzenle…"), move |window, cx| {
            let ok = crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |text, _, cx| {
                let text = normalize_exts(&text.unwrap_or_default());
                look_update(cx, |s| if allow { s.look_ext_allowlist = text } else { s.look_ext_blocklist = text });
                Ok(())
            });
            crate::prompt::show(
                if allow { t!("Önizlenecek uzantılar") } else { t!("Önizlenmeyecek uzantılar") },
                Some(t!("Noktalı virgülle ayırın, örneğin: .iso; .insv; .psd").to_string()),
                Some((list.clone(), ".iso; .insv".to_string())),
                vec![ok, crate::prompt::Button::cancel()],
                window,
                cx,
            );
        }),
    ));
    v
}

/// "iso, .PSD ;; insv" → ".iso;.psd;.insv": dots added, lowercase, no duplicates.
fn normalize_exts(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for part in text.split([';', ',', ' ']) {
        let p = part.trim().trim_start_matches('*').to_lowercase();
        if p.is_empty() || p == "." {
            continue;
        }
        let e = if p.starts_with('.') { p } else { format!(".{p}") };
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out.join(";")
}

#[cfg(test)]
mod ext_tests {
    #[test]
    fn extension_lists_are_normalized() {
        assert_eq!(super::normalize_exts("iso, .PSD ;; insv *.Mkv .iso"), ".iso;.psd;.insv;.mkv");
        assert_eq!(super::normalize_exts("  "), "");
    }
}

fn advanced(p: &Palette, s: &Settings, cx: &App) -> Vec<AnyElement> {
    #[cfg(windows)]
    let start_on = rf_win::dialogs::starts_with_windows();
    // (the hybrid renderer and its counters are the Windows fork of GPUI; macOS always draws on Metal)
    #[cfg(windows)]
    let live = {
        let load = hybrid::load_snapshot();
        let pct = |v: Option<f32>| v.map(crate::i18n::pct).unwrap_or_else(|| "—".into());
        format!(
            "{} {} · {} {} · {} {} · {} {:.1} ms · {} {}",
            t!("Şu an:"),
            hybrid::current_backend_label(),
            t!("GPU yükü"),
            pct(load.gpu_percent),
            t!("CPU yükü"),
            pct(load.cpu_percent),
            t!("son kare"),
            load.last_frame_ms,
            hybrid::switch_count(),
            t!("geçiş")
        )
    };
    #[cfg(windows)]
    let dfm_on = crate::DEFAULT_FM.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(windows)]
    let dialogs_on = crate::FILE_DIALOGS.load(std::sync::atomic::Ordering::Relaxed);
    // (only looks: the copy is made when the switch is turned on)
    #[cfg(windows)]
    let has_dll = std::env::current_exe().is_ok_and(|e| e.with_file_name(rf_win::dialog_reg::DLL_NAME).exists());
    // while Çanta is the default file manager: archives can be given to it too (only the
    // user can pick the default app, in Windows' own page)
    #[cfg(windows)]
    let archives = dfm_on.then(|| {
        card(
            p,
            L::FileArchive,
            t!("Arşivleri Çanta ile aç"),
            Some(t!("Zip, 7z, rar, tar için varsayılan uygulama Windows'ta seçilir. Açılan sayfada Çanta'ı varsayılan yapın.")),
            button("dfm-arch", p, t!("Varsayılan uygulamalar"), |_, _| {
                let page = format!("ms-settings:defaultapps?registeredAppUser={}", rf_win::default_fm::APP_NAME);
                if let Err(e) = rf_win::shell::open(std::path::Path::new(&page)) {
                    log::warn!("default apps page: {e:#}");
                }
            }),
        )
    });
    let mut out = vec![
        link_row(p, "export", L::Upload, t!("Ayarları dışa aktar"), None, |window, cx| pick_into(window, cx, t!("Ayarları dışa aktar"), PickTarget::Export)),
        link_row(p, "import", L::Download, t!("Ayarları içe aktar"), None, |window, cx| pick_into(window, cx, t!("Ayarları içe aktar"), PickTarget::Import)),
        link_row(p, "edit-file", L::FilePen, t!("Ayar dosyasını düzenle"), Some(t!("settings.toml metin düzenleyicide açılır")), |_, _| {
            if let Some(path) = settings::path() {
                std::thread::spawn(move || {
                    // TextEdit (or the default app) on macOS; Notepad on Windows, as it always was
                    #[cfg(windows)]
                    let _ = std::process::Command::new("notepad.exe").arg(&path).spawn();
                    #[cfg(not(windows))]
                    if let Err(e) = rf_win::shell::open(&path) {
                        log::warn!("open settings.toml: {e:#}");
                    }
                });
            }
        }),
        #[cfg(windows)]
        card(
            p,
            L::Power,
            t!("Windows başladığında Çanta'ı aç"),
            None,
            switch("start-win", p, start_on, move |window, _| {
                if let Ok(exe) = std::env::current_exe() {
                    if let Err(e) = rf_win::dialogs::set_start_with_windows(&exe, !start_on) {
                        log::warn!("start with Windows: {e}");
                    }
                }
                window.refresh();
            }),
        ),
        card(
            p,
            L::PanelBottom,
            t!("Pencere kapatılınca arka planda çalışmaya devam et"),
            Some(if cfg!(target_os = "macos") {
                crate::i18n::tx("Tüm pencereler kapanınca Çanta'ı ve HyperSearch'ü çalışır tut. Çık (⌘Q), Çanta'ı kapatır.", "Keep Çanta and HyperSearch running when all windows close. Quit (⌘Q) exits Çanta.")
            } else {
                t!("Bildirim alanında bir simge kalır; yeni pencere anında açılır")
            }),
            sw("background", p, s.run_in_background, |s, v| s.run_in_background = v),
        ),
        // (notification delivery is `rf_win::tray::notify`: a no-op on macOS until UNUserNotificationCenter is wired, so the switch would
        // promise a notification that never comes)
        #[cfg(windows)]
        card(
            p,
            L::Bell,
            t!("Uzun işlemler bitince bildirim göster"),
            Some(t!("Kopyalama, taşıma, sıkıştırma 10 saniyeden uzun sürdüyse ve Çanta önde değilse")),
            sw("notify-ops", p, s.notify_long_ops, |s, v| s.notify_long_ops = v),
        ),
        card(
            p,
            L::ListChecks,
            t!("Aktarım ilerlemesi"),
            Some(t!("Kopyalama, taşıma ve silme çalışırken ilerlemenin nerede görüneceği. Durum Merkezi düğmesindeki halka her durumda çalışır.")),
            dropdown(
                "transfer-progress",
                p,
                s.transfer_progress,
                vec![
                    (crate::settings::TransferProgress::StatusBar, t!("Durum çubuğu").into()),
                    (crate::settings::TransferProgress::FloatingCard, t!("Yüzen kart").into()),
                    (crate::settings::TransferProgress::StatusCenter, t!("Yalnız Durum Merkezi").into()),
                    (crate::settings::TransferProgress::Dialog, t!("Aktarım penceresi (Windows 7)").into()),
                ],
                |s, v| s.transfer_progress = v,
            ),
        ),
        section(p, t!("Performans")),
        #[cfg(windows)]
        card(
            p,
            L::Zap,
            t!("Hızlı dosya işlemleri"),
            Some(t!("Kopyalama, başka sürücüye taşıma ve kalıcı silme kendi paralel motorumuzla. Kapalıyken her şey Windows'un motoruyla yapılır.")),
            sw("fast-ops", p, s.fast_file_ops, |s, v| s.fast_file_ops = v),
        ),
        card(
            p,
            L::ShieldCheck,
            t!("Kopyaları doğrula"),
            Some(t!("Kopyalama bitince her dosya kaynağıyla karşılaştırılır. Tam doğrulama kopyayı diskten okur; daha uzun sürer.")),
            dropdown(
                "copy-verify",
                p,
                s.copy_verify,
                vec![
                    (crate::settings::CopyVerify::Off, t!("Kapalı").into()),
                    (crate::settings::CopyVerify::Quick, t!("Hızlı: boyut ve tarih").into()),
                    (crate::settings::CopyVerify::Full, t!("Tam: içerik").into()),
                ],
                |s, v| s.copy_verify = v,
            ),
        ),
        card(
            p,
            L::Gauge,
            t!("Kopyalama hız sınırı"),
            Some(t!("Ağa veya USB belleğe kopyalarken bağlantıyı tıkamamak için.")),
            dropdown(
                "copy-limit",
                p,
                s.copy_speed_limit,
                std::iter::once((0, t!("Sınırsız").to_string())).chain([5u32, 10, 25, 50, 100, 250].into_iter().map(|m| (m, format!("{m} MB/s")))).collect(),
                |s, v| s.copy_speed_limit = v,
            ),
        ),
        // (the status bar's performance row includes the GPU/CPU badge, whose click cycles the Windows hybrid renderer; on macOS the
        // badge would be a dead control, so the setting is left out until the badge is platform-aware)
        #[cfg(windows)]
        card(
            p,
            L::Activity,
            t!("Durum çubuğunda performans bilgisi"),
            Some(t!("Klasörün listelenme süresi ve çizim yöntemi (GPU / CPU)")),
            sw("perf-info", p, s.show_perf_info, |s, v| s.show_perf_info = v),
        ),
        // (the hybrid GPU/CPU renderer is the Windows fork of GPUI; macOS always draws on Metal, so a renderer choice would do nothing)
        #[cfg(windows)]
        shell(p)
            .child(card_body(
                p,
                L::Activity,
                t!("Çizim yöntemi").into(),
                Some(t!("Otomatik: açılışta ekran kartı denetlenir, sorun yoksa arayüz GPU ile çizilir. GPU doluyken (oyun, render) CPU'ya geçer, boşalınca geri döner. Geçiş fark edilmez.").into()),
                Some(dropdown(
                    "renderer",
                    p,
                    s.renderer,
                    vec![(RendererPref::Auto, t!("Otomatik").into()), (RendererPref::Gpu, "GPU".into()), (RendererPref::Cpu, "CPU".into())],
                    |s, v| s.renderer = v,
                )),
            ))
            .child(div().pl(px(56.)).pr_4().pb_3().text_xs().text_color(p.text_tertiary).child(live))
            .into_any_element(),
        #[cfg(windows)]
        section(p, t!("Deneysel")),
        #[cfg(windows)]
        card(
            p,
            L::AppWindow,
            t!("Varsayılan dosya yöneticisi olarak ayarla"),
            Some(t!("Klasörler ve Win+E Çanta ile açılır. Yalnızca bu kullanıcı için; istediğiniz an geri alınır.")),
            switch("dfm", p, dfm_on, move |window, _| {
                let exe = std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default();
                std::thread::spawn(move || {
                    let classes = rf_win::default_fm::CLASSES;
                    let r = if dfm_on { rf_win::default_fm::disable(classes) } else { rf_win::default_fm::enable(&exe, classes) };
                    if let Err(e) = r {
                        log::warn!("default file manager: {e:#}");
                    }
                    crate::DEFAULT_FM.store(rf_win::default_fm::is_enabled(classes), std::sync::atomic::Ordering::Relaxed);
                });
                window.refresh();
            }),
        ),
    ];
    #[cfg(windows)]
    out.extend(archives);
    // other apps' Open / Save / folder dialogs show Çanta (needs rustyfiles_dialog.dll)
    #[cfg(windows)]
    out.push(card(
        p,
        L::FolderOpen,
        t!("Aç / Kaydet pencerelerinde Çanta"),
        Some(if has_dll {
            t!("Uygulamaların dosya açma, kaydetme ve klasör seçme pencereleri Çanta ile açılır. Pencereye kendi seçeneklerini ekleyen uygulamalarda Windows'un penceresi açılır. Açık uygulamalarda, yeniden başlatınca geçerli olur.")
        } else {
            t!("rustyfiles_dialog.dll bulunamadı: Çanta'ı kurulum betiğiyle kurun.")
        }),
        switch("dlg", p, dialogs_on, move |window, _| {
            if !has_dll && !dialogs_on {
                return;
            }
            std::thread::spawn(move || {
                let classes = rf_win::dialog_reg::CLASSES;
                let r = match (dialogs_on, crate::dialog_dll()) {
                    (true, _) => rf_win::dialog_reg::disable(classes),
                    (false, Some(dll)) => rf_win::dialog_reg::enable(&dll, classes),
                    (false, None) => Ok(()),
                };
                if let Err(e) = r {
                    log::warn!("file dialogs: {e:#}");
                }
                crate::FILE_DIALOGS.store(rf_win::dialog_reg::is_enabled(classes), std::sync::atomic::Ordering::Relaxed);
            });
            window.refresh();
        }),
    ));
    out.extend([
        card(
            p,
            L::FolderTree,
            t!("Düzleştirme seçeneğini göster"),
            Some(if cfg!(target_os = "macos") {
                t!("Klasördeki tüm alt klasörlerin dosyalarını tek seviyeye taşır. Cmd+Z ile geri alınır.")
            } else {
                t!("Klasördeki tüm alt klasörlerin dosyalarını tek seviyeye taşır. Ctrl+Z ile geri alınır.")
            }),
            sw("flatten", p, s.show_flatten, |s, v| s.show_flatten = v),
        ),
        card(
            p,
            L::ScrollText,
            t!("Günlük dosyası"),
            Some(t!("Uyarılar ve hatalar chanta.log dosyasına yazılır (en çok 1 MB; dolunca eskisi .old olur). Bir sorunu bildirirken eklenebilir.")),
            button("log-open", p, t!("Klasörde göster"), |_, cx| {
                if let Some(path) = crate::logfile::path() {
                    crate::workspace::route_ipc(format!("{}{}", crate::workspace::SELECT_PREFIX, path.display()), cx);
                }
            }),
        ),
    ]);
    // the thumbnail cache's limit and a clear button (thumb_cache.rs)
    out.push(section(p, t!("Önbellek")));
    out.extend(crate::thumb_cache::cards(p, s, cx));
    out
}

fn open_url(url: &'static str) {
    std::thread::spawn(move || {
        let _ = rf_win::shell::open(std::path::Path::new(url));
    });
}

/// The upstream project and licence, always shown in About → Open source.
const UPSTREAM_URL: &str = "https://github.com/rexmont/brysk";
const NOTICE_URL: &str = "https://github.com/pishguy/chanta/blob/main/NOTICE";

/// The attribution notices travel beside LICENSE in every packaged build.
fn bundled_notice_path() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    #[cfg(target_os = "macos")]
    {
        Some(exe.parent()?.parent()?.join("Resources").join("NOTICE"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(exe.with_file_name("NOTICE"))
    }
}

fn open_bundled_notices() {
    std::thread::spawn(|| {
        let target = bundled_notice_path()
            .filter(|p| p.is_file())
            .unwrap_or_else(|| std::path::PathBuf::from(NOTICE_URL));
        if let Err(e) = rf_win::shell::open(&target) {
            log::warn!("open licence: {e:#}");
        }
    });
}

/// Sparkle supplies the native release notes, download and installation windows.
#[cfg(target_os = "macos")]
fn update_card(p: &Palette, _s: &Settings) -> AnyElement {
    use crate::installer::State;
    let state = crate::installer::state();
    let text = match &state {
        State::NotInstalled => crate::i18n::tx("Bu geliştirme kopyası uygulama paketi olmadan güncellenemez.", "This development copy needs its app bundle to update.").to_string(),
        State::Checking => t!("Denetleniyor…").to_string(),
        State::UpToDate => crate::i18n::tx("Uyumlu yeni bir güncelleme yok.", "No compatible updates are available.").to_string(),
        State::Available(version) => format!("Çanta {version} — {}", crate::i18n::tx("güncelleme var", "update available")),
        State::Installing => crate::i18n::tx("Güncellemeden önce etkin dosya işlemlerinin bitmesi bekleniyor.", "Waiting for active file operations before updating.").to_string(),
        State::Failed(error) => format!("{} {error}", t!("Denetlenemedi:")),
        _ => crate::i18n::tx("Güncellemeler güvenle indirilir ve uygulama içinde kurulur.", "Updates download securely and install within the app.").to_string(),
    };
    let available = matches!(state, State::Available(_));
    let control = if matches!(state, State::NotInstalled | State::Installing) {
        div().into_any_element()
    } else {
        button("upd-check", p, if available { crate::i18n::tx("Güncellemeyi göster…", "View Update…") } else { crate::i18n::tx("Güncellemeleri Denetle…", "Check for Updates…") }, |window, cx| {
            crate::installer::check();
            window.refresh();
            cx.refresh_windows();
        })
    };
    shell(p)
        .child(card_body(
            p,
            L::RefreshCw,
            t!("Güncellemeler").into(),
            Some(text.into()),
            Some(control),
        ))
        .into_any_element()
}

/// Update status and the button that fits it (Settings → About).
#[cfg(not(target_os = "macos"))]
fn update_card(p: &Palette, s: &Settings) -> AnyElement {
    use crate::installer::State;
    let state = crate::installer::state();
    let text = match &state {
        State::NotInstalled => t!("Bu kopya kurulum programıyla kurulmadı: güncellemeleri GitHub'dan indirin.").to_string(),
        State::Idle => t!("Güncellemeler GitHub'dan gelir.").to_string(),
        State::Checking => t!("Denetleniyor…").to_string(),
        State::UpToDate => t!("Çanta güncel.").to_string(),
        State::Downloading(v, pct) => format!("{} {v} · %{pct}", t!("İndiriliyor:")),
        State::Ready(v) => format!("{} {v}. {}", t!("İndirildi:"), t!("Yeniden başlatınca uygulanır.")),
        State::Failed(e) => format!("{} {e}", t!("Denetlenemedi:")),
    };
    let control = match state {
        State::NotInstalled => button("upd-web", p, t!("Sürümler sayfası"), |_, _| open_url(RELEASES_URL)),
        State::Ready(_) => button("upd-restart", p, t!("Yeniden başlat ve güncelle"), |_, _| {
            std::thread::spawn(crate::installer::restart_to_update);
        }),
        State::Checking | State::Downloading(..) => div().into_any_element(),
        _ => button("upd-check", p, t!("Güncellemeleri denetle"), |window, cx| {
            check_updates_now(cx);
            window.refresh();
        }),
    };
    let _ = s;
    let icon = match state {
        State::Downloading(..) => L::Download,
        State::Ready(_) => L::CircleCheck,
        _ => L::RefreshCw,
    };
    // behind the row: a light sweeping while checking, a bar filling while downloading, full when done
    let tint = p.accent;
    let layer = match state {
        State::Checking => Some(
            glow(tint, 0.22)
                .w(relative(0.3))
                .with_animation(
                    "upd-sweep",
                    Animation::new(std::time::Duration::from_millis(1200)).repeat().with_easing(ease_in_out),
                    |el, t| el.left(relative(-0.3 + 1.3 * t)),
                )
                .into_any_element(),
        ),
        State::Downloading(_, pct) => Some(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(relative(pct as f32 / 100.0))
                .overflow_hidden()
                .bg(tint.opacity(0.18))
                .child(
                    // a soft highlight running along the filled part
                    glow(tint, 0.2)
                        .w(px(120.))
                        .with_animation(
                            "upd-run",
                            Animation::new(std::time::Duration::from_millis(1000)).repeat(),
                            |el, t| el.left(relative(-0.2 + 1.2 * t)),
                        ),
                )
                .into_any_element(),
        ),
        State::Ready(_) => Some(div().absolute().inset_0().bg(tint.opacity(0.14)).into_any_element()),
        _ => None,
    };
    shell(p)
        .relative()
        .overflow_hidden()
        .when(matches!(state, State::Ready(_)), |d| d.border_color(tint.opacity(0.6)))
        .children(layer)
        .child(card_body(p, icon, t!("Güncellemeler").into(), Some(text.into()), Some(control)))
        .into_any_element()
}

/// A soft band of light: transparent at both edges, `alpha` in the middle.
#[cfg(not(target_os = "macos"))]
fn glow(c: Hsla, alpha: f32) -> Div {
    let half = |from: f32, to: f32| {
        div().flex_1().h_full().bg(linear_gradient(90., linear_color_stop(c.opacity(from), 0.), linear_color_stop(c.opacity(to), 1.)))
    };
    div().absolute().top_0().bottom_0().flex().child(half(0., alpha)).child(half(alpha, 0.))
}

/// "Check for updates": runs off the UI thread and redraws while it checks and downloads.
#[cfg(not(target_os = "macos"))]
pub(crate) fn check_updates_now(cx: &mut App) {
    // (the beta switch as it is now: the check itself runs off this thread)
    crate::installer::set_beta_updates(cx.global::<Settings>().beta_updates);
    cx.spawn(async move |cx| {
        let run = cx.background_executor().spawn(async { crate::installer::check() });
        crate::installer::redraw_while_busy(cx).await;
        run.await;
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

#[cfg(not(target_os = "macos"))]
const REPO_URL: &str = "https://github.com/gelenmedya/rustyfiles";
#[cfg(target_os = "macos")]
const REPO_URL: &str = "https://github.com/pishguy/chanta";
const SITE_URL: &str = "https://github.com/pishguy/chanta";
#[cfg(not(target_os = "macos"))]
const ISSUES_URL: &str = "https://github.com/gelenmedya/rustyfiles/issues/new";
#[cfg(target_os = "macos")]
const ISSUES_URL: &str = "https://github.com/pishguy/chanta/issues/new";
#[cfg(not(target_os = "macos"))]
const RELEASES_URL: &str = "https://github.com/gelenmedya/rustyfiles/releases";
#[cfg(target_os = "macos")]
const RELEASES_URL: &str = "https://github.com/pishguy/chanta/releases";

fn about(p: &Palette, cx: &mut App) -> Vec<AnyElement> {
    let ver = crate::installer::version_full();
    let version = format!("{} {ver}", t!("Sürüm:"));
    let pp = *p;
    let s = cx.global::<Settings>().clone();
    vec![
        card(
            p,
            L::FolderOpen,
            "Çanta",
            Some(&version),
            button("copy-ver", p, t!("Kopyala"), move |_, cx| cx.write_to_clipboard(ClipboardItem::new_string(format!("Çanta {ver}")))),
        ),
        update_card(p, &s),
        #[cfg(target_os = "macos")]
        card(
            p,
            L::RefreshCw,
            crate::i18n::tx("Güncellemeleri kendiliğinden denetle", "Check for updates automatically"),
            Some(crate::i18n::tx("Güncelleme varsa başlık çubuğunda bir düğme gösterilir. Kurulumu siz başlatırsınız.", "Shows a title-bar button when an update is available. You choose when to install.")),
            sw("auto-check-upd", p, rf_win::updater::automatic_checks(), |_, on| rf_win::updater::set_automatic_checks(on)),
        ),
        #[cfg(windows)]
        card(
            p,
            L::Download,
            t!("Güncellemeleri kendiliğinden indir"),
            Some(t!("Arka planda denetlenir ve indirilir; bir sonraki açılışta uygulanır.")),
            sw("auto-upd", p, s.auto_update, |s, v| s.auto_update = v),
        ),
        #[cfg(windows)]
        card(
            p,
            L::Sparkles,
            t!("Beta sürümlerini de al"),
            Some(if crate::installer::is_beta(env!("CARGO_PKG_VERSION")) && !s.beta_updates {
                t!("Bu kopya bir beta sürümüdür: anahtar kapalıyken de sonraki betaları alır, kararlı sürüm çıkınca ona geçer.")
            } else {
                t!("Yayınlanmadan önce denenen sürümler: yenilikler erken gelir, hatalar da olabilir. Kapalıyken yalnızca kararlı sürümler indirilir.")
            }),
            sw("beta-upd", p, s.beta_updates, |s, v| s.beta_updates = v),
        ),
        section(p, "GitHub"),
        link_row(p, "gh-star", L::Star, t!("GitHub'da yıldız ver"), Some(t!("Çanta işinize yarıyorsa başkalarının da bulmasına yardım eder.")), |_, _| open_url(REPO_URL)),
        link_row(p, "site-dev", L::Globe, "pishguy.ir", Some(crate::i18n::tx("وب‌سایت توسعه‌دهنده", "Developer website")), |_, _| open_url("https://pishguy.ir")),
        link_row(p, "gh-issue", L::MessageSquare, t!("Hata bildir ya da öneride bulun"), None, |_, _| open_url(ISSUES_URL)),
        link_row(p, "gh-notes", L::ScrollText, t!("Sürüm notları"), None, |_, _| open_url(RELEASES_URL)),
        section(p, t!("Topluluk")),
        link_row(p, "site", L::Globe, crate::i18n::tx("Proje sayfası", "Project page"), Some("github.com/pishguy/chanta"), |_, _| open_url(SITE_URL)),
        div()
            .px_1()
            .text_xs()
            .text_color(p.text_secondary)
            .child(crate::i18n::tx("Rust ve GPUI ile yazılmış bir dosya yöneticisi.", "A file manager built with Rust and GPUI."))
            .into_any_element(),
        section(p, t!("Yardım ve destek")),
        link_row(p, "open-log", L::FolderOpen, t!("Kayıt ve ayar klasörünü aç"), settings::app_dir().map(|d| d.display().to_string()).as_deref(), |_, _| {
            if let Some(d) = settings::app_dir() {
                std::thread::spawn(move || {
                    if let Err(e) = rf_win::shell::open(&d) {
                        log::warn!("open settings folder: {e:#}");
                    }
                });
            }
        }),
        section(p, t!("Açık kaynak")),
        link_row(
            p,
            "upstream",
            L::Globe,
            "brysk (MIT)",
            Some(crate::i18n::tx(
                "Çanta, rexmont/brysk projesinden ilham alan gelişmiş bir çatallanmaktır; o da Özer Güzel'in rustyfiles projesine dayanır. MIT lisansı.",
                "Çanta is an enhanced fork inspired by rexmont/brysk, which in turn is based on rustyfiles by Özer Güzel. MIT licensed.",
            )),
            |_, _| open_url(UPSTREAM_URL),
        ),
        link_row(
            p,
            "finder-replace-source",
            L::Globe,
            "finder-replace (MIT)",
            Some(crate::i18n::tx("Finder Dock tıklama yönlendirmesi için Mikhail Khrustik'in çalışmasından Rust'a uyarlanmıştır. Tam MIT bildirimi uygulamayla gelir.", "Finder Dock-click integration adapted into Rust from Mikhail Khrustik's work. The full MIT notice is bundled with Çanta.")),
            |_, _| open_url("https://github.com/mishamyrt/finder-replace"),
        ),
        link_row(
            p,
            "license",
            L::ScrollText,
            crate::i18n::tx("Lisans ve bildirimler", "Licence and notices"),
            Some(crate::i18n::tx(
                "Uygulamayla gelen MIT lisansını ve kaynak bildirimlerini aç.",
                "Open the bundled MIT licence and attribution notices.",
            )),
            |_, _| open_bundled_notices(),
        ),
        expander(
            "libs",
            p,
            L::Library,
            t!("Üçüncü taraf kütüphaneler"),
            None,
            None,
            move || {
                #[cfg(target_os = "macos")]
                let libs: &[(&str, &str)] = &[
                    ("Sparkle", "MIT and bundled third-party notices"),
                    ("GPUI", "Apache-2.0"),
                    ("gpui-kit", "Apache-2.0"),
                    ("objc2, block2, dispatch2", "MIT"),
                    ("core-foundation", "MIT / Apache-2.0"),
                    ("ntfs", "MIT / Apache-2.0"),
                    ("finder-replace (Rust port)", "MIT · Mikhail Khrustik"),
                    ("Lucide icons", "ISC"),
                    ("zip, sevenz-rust2, tar, flate2, zstd", "MIT / Apache-2.0"),
                    ("notify", "CC0 / Artistic-2.0"),
                    ("chrono, serde, toml", "MIT / Apache-2.0"),
                ];
                #[cfg(not(target_os = "macos"))]
                let libs: &[(&str, &str)] = &[
                    ("GPUI", "Apache-2.0"),
                    ("gpui-kit", "Apache-2.0"),
                    ("Velopack", "MIT"),
                    ("windows-rs", "MIT / Apache-2.0"),
                    ("Lucide icons", "ISC"),
                    ("zip, sevenz-rust2, tar, flate2, zstd", "MIT / Apache-2.0"),
                    ("notify", "CC0 / Artistic-2.0"),
                    ("chrono, serde, toml", "MIT / Apache-2.0"),
                ];
                libs.iter()
                    .map(|(n, l)| sub(&pp, n, Some(l), div().into_any_element()))
                    .collect()
            },
            cx,
        ),
    ]
}

/// Shows or hides a section of the Home page (`Settings::home_hidden`).
fn show_home_section(s: &mut Settings, key: &str, show: bool) {
    s.home_hidden.retain(|h| h != key);
    if !show {
        s.home_hidden.push(key.to_string());
    }
}

/// Shows or hides a sidebar section (`Settings::sidebar_hidden`).
fn show_section(s: &mut Settings, key: &str, show: bool) {
    s.sidebar_hidden.retain(|h| h != key);
    if !show {
        s.sidebar_hidden.push(key.to_string());
    }
}

enum PickTarget {
    BackgroundImage,
    Ide,
    Export,
    Import,
}

/// Runs the platform's file dialog on the shell thread (the AppKit panel is dispatched to the main thread there) and applies the
/// result.
fn pick_into(_window: &mut Window, cx: &mut App, title: &str, target: PickTarget) {
    let title = title.to_string();
    let (tx, rx) = futures::channel::oneshot::channel::<Option<std::path::PathBuf>>();
    let images = [(t!("Resimler"), "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif")];
    let exe = [(t!("Programlar"), "*.exe;*.cmd;*.bat")];
    let toml = [(t!("Ayar dosyası"), "*.toml")];
    let (images, exe, toml) = (
        images.map(|(a, b)| (a.to_string(), b.to_string())),
        exe.map(|(a, b)| (a.to_string(), b.to_string())),
        toml.map(|(a, b)| (a.to_string(), b.to_string())),
    );
    let kind = match target {
        PickTarget::BackgroundImage => 0,
        PickTarget::Ide => 1,
        PickTarget::Export => 2,
        PickTarget::Import => 3,
    };
    rf_win::sta::run(move |owner| {
        use rf_win::dialogs::{Pick, pick};
        fn f(v: &[(String, String)]) -> Vec<(&str, &str)> {
            v.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
        }
        let r = match kind {
            0 => pick(owner, &title, Pick::File { filters: &f(&images) }),
            1 => pick(owner, &title, Pick::File { filters: &f(&exe) }),
            2 => pick(owner, &title, Pick::Save { filters: &f(&toml), default_name: "Chanta-ayarlar.toml" }),
            _ => pick(owner, &title, Pick::File { filters: &f(&toml) }),
        };
        let _ = tx.send(r);
    });
    cx.spawn(async move |cx| {
        let Ok(Some(path)) = rx.await else { return };
        let _ = cx.update(|cx| match kind {
            0 => settings::update(cx, |s| s.background_image = Some(path)),
            1 => settings::update(cx, |s| s.ide_path = path.display().to_string()),
            2 => {
                let s = cx.global::<Settings>().clone();
                std::thread::spawn(move || {
                    if let Ok(text) = toml::to_string_pretty(&s) {
                        let _ = std::fs::write(&path, text);
                    }
                });
            }
            _ => {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if let Ok(new) = Settings::parse_lenient_pub(text.trim_start_matches('\u{feff}')) {
                        // keep this machine's window placement and session
                        settings::update(cx, |s| {
                            let (window, tabs, active) = (s.window, s.session_tabs.clone(), s.session_active);
                            *s = new;
                            s.window = window;
                            s.session_tabs = tabs;
                            s.session_active = active;
                        });
                    }
                }
            }
        });
    })
    .detach();
}

/// "Local drives' file names are kept in an index … · C:\ 2.1 million entries, 84 MB · E:\ indexing…"
fn name_index_status() -> String {
    let intro = if cfg!(target_os = "macos") {
        t!("Yerel birimlerdeki dosya adları bir dizinde tutulur: alt klasörlerde arama milisaniyeler sürer. Dizin arka planda hazırlanır ve güncel tutulur.")
    } else {
        t!("Yerel sürücülerdeki dosya adları bir dizinde tutulur: alt klasörlerde arama milisaniyeler sürer. Dizin arka planda hazırlanır ve güncel tutulur.")
    };
    let mut s = intro.to_string();
    let parts: Vec<String> = rf_win::indexer::status()
        .into_iter()
        .map(|(root, state, live, mem)| {
            // (a root is "C:\" on Windows and "/" or "/Volumes/X" here: trim a separator, but never the root's only one)
            let full = root.to_string_lossy();
            let trimmed = full.trim_end_matches(['\\', '/']);
            let r = if trimmed.is_empty() { full.to_string() } else { trimmed.to_string() };
            match state {
                rf_win::indexer::State::Building => format!("{r} {}", t!("hazırlanıyor…")),
                rf_win::indexer::State::Failed => format!("{r} {}", t!("dizinlenemedi")),
                rf_win::indexer::State::Ready => {
                    t!("{root} {n} öğe, {mb} MB").replace("{root}", &r).replace("{n}", &(live as u64).to_string()).replace("{mb}", &(mem >> 20).to_string())
                }
            }
        })
        .collect();
    if !parts.is_empty() {
        s.push_str(" · ");
        s.push_str(&parts.join(" · "));
    }
    s
}

/// The folders left out of the search index: the user's (removable) and the built-in ones.
fn index_exclusions(p: &Palette, s: &Settings) -> AnyElement {
    let mut list = v_flex().py_1();
    for (i, dir) in s.index_excluded.iter().enumerate() {
        let d = dir.clone();
        list = list.child(
            h_flex()
                .min_h(px(40.))
                .pl(px(56.))
                .pr_4()
                .gap_3()
                .items_center()
                .child(Icon::new(L::FolderX).size(px(14.)).text_color(p.text_secondary))
                .child(div().flex_1().min_w_0().text_sm().text_ellipsis().overflow_hidden().whitespace_nowrap().child(dir.clone()))
                .child(
                    div()
                        .id(("idx-excl-rm", i))
                        .p_1()
                        .rounded(theme::RADIUS_SM)
                        .hover(|st| st.bg(p.pressed))
                        .child(Icon::new(L::X).size(px(14.)).text_color(p.text_secondary))
                        .on_click(move |_, _, cx| {
                            let d = d.clone();
                            settings::update(cx, |s| s.index_excluded.retain(|e| *e != d));
                        }),
                ),
        );
    }
    let defaults = rf_win::nameindex::default_excluded_names().join(", ");
    shell(p)
        .child(
            h_flex()
                .min_h(px(48.))
                .pl(px(56.))
                .pr_4()
                .py_2()
                .gap_4()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().child(t!("Dizine alınmayan klasörler")))
                        .child(div().text_xs().text_color(p.text_secondary).child(format!(
                            "{} {defaults}, {}. {}",
                            t!("Her zaman:"),
                            if cfg!(target_os = "macos") { "macOS" } else { "Windows" },
                            t!("Bu klasörlerin içinde arama diskte yapılır. Bir klasörü sağ tıklayıp \"Aramada dizine alma\" ile de ekleyebilirsiniz.")
                        ))),
                )
                .child(button("idx-excl-add", p, t!("Klasör ekle…"), |_window, cx| {
                    #[cfg(windows)]
                    let owner = {
                        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                        match HasWindowHandle::window_handle(_window).map(|h| h.as_raw()) {
                            Ok(RawWindowHandle::Win32(h)) => windows::Win32::Foundation::HWND(h.hwnd.get() as *mut _),
                            _ => windows::Win32::Foundation::HWND::default(),
                        }
                    };
                    #[cfg(not(windows))]
                    let owner = 0isize;
                    if let Some(dir) = rf_win::dialogs::pick(owner, t!("Dizine alınmayacak klasör"), rf_win::dialogs::Pick::Folder) {
                        let full = dir.to_string_lossy();
                        let trimmed = full.trim_end_matches(['\\', '/']);
                        let d = if trimmed.is_empty() { full.to_string() } else { trimmed.to_string() };
                        settings::update(cx, |s| {
                            if !s.index_excluded.iter().any(|e| e.eq_ignore_ascii_case(&d)) {
                                s.index_excluded.push(d);
                            }
                        });
                    }
                })),
        )
        .when(!s.index_excluded.is_empty(), |d| d.child(div().h(px(1.)).bg(p.divider)).child(list))
        .into_any_element()
}

#[cfg(test)]
mod search_tests {
    use super::{COLLECT, COLLECT_AT, Found, PAGES, Page, matching};
    use crate::settings::Settings;
    use crate::theme::Palette;

    #[test]
    fn search_highlight_holds_then_fades_away() {
        assert_eq!(super::reveal_opacity(0.), 0.18);
        assert_eq!(super::reveal_opacity(0.25), 0.18);
        let mut previous = 0.18;
        for step in 26..=100 {
            let opacity = super::reveal_opacity(step as f32 / 100.);
            assert!((0. ..=previous).contains(&opacity));
            previous = opacity;
        }
        assert_eq!(super::reveal_opacity(1.), 0.);
    }

    #[test]
    fn settings_are_found_by_every_word_of_the_query() {
        let f = |title: &str, desc: Option<&str>, page: Page| Found { title: title.into(), desc: desc.map(str::to_string), page, expander: None };
        let all = vec![
            f("Arşivleri klasör gibi aç", Some("ZIP, 7z ve tar dosyaları"), Page::Files),
            f("Önizleme paneli", None, Page::Layout),
            f("Önizleme paneli", None, Page::Layout),
            f("İlerleme çubuğu", None, Page::Appearance),
        ];
        let titles = |q: &str| matching(all.clone(), q).into_iter().map(|f| f.title).collect::<Vec<_>>();
        assert_eq!(titles("arşiv"), vec!["Arşivleri klasör gibi aç"]);
        // a word of the description; every word must be there
        assert_eq!(titles("zip klasör"), vec!["Arşivleri klasör gibi aç"]);
        assert!(titles("zip panel").is_empty());
        // the same setting drawn twice is one result; the Turkish İ folds
        assert_eq!(titles("ÖNİZLEME"), vec!["Önizleme paneli"]);
        assert_eq!(titles("ilerleme"), vec!["İlerleme çubuğu"]);
        assert!(titles("   ").is_empty());
    }

    /// Builds the Dock page the way the search does (the builders note their texts) and returns what was noted.
    #[cfg(windows)]
    fn noted_on_the_dock_page(s: &Settings, p: &Palette) -> Vec<Found> {
        COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
        COLLECT_AT.with(|a| a.set((Page::Dock, None)));
        let _ = crate::dock_page::page(p, s, None);
        COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default()
    }

    #[test]
    #[cfg(windows)]
    fn the_weather_from_position_card_stands_directly_after_the_weather_city_row() {
        crate::dock_page::while_turkish(|| {
            let p = Palette::light();
            let s = Settings { dock_enabled: true, ..Default::default() };
            let titles: Vec<String> = noted_on_the_dock_page(&s, &p).into_iter().map(|f| f.title).collect();
            let city = titles.iter().position(|t| t == "Hava durumu şehri").expect("the city row");
            assert_eq!(titles.get(city + 1).map(String::as_str), Some("Konumumu kullan"), "{titles:?}");
            // and it is in the left island's section, not after the last one: the next row after it is the middle island's first
            assert!(city + 2 < titles.len(), "the page goes on after the card: {titles:?}");
            assert_eq!(titles.iter().filter(|t| *t == "Konumumu kullan").count(), 1);
        });
    }

    #[test]
    #[cfg(windows)]
    fn the_dock_page_follows_the_look_page_and_the_search_finds_every_dock_setting_on_it() {
        crate::dock_page::while_turkish(|| {
            let at = |pg: Page| PAGES.iter().position(|x| x.0 == pg).unwrap();
            assert_eq!(at(Page::Dock), at(Page::Appearance) + 1, "the Dock page comes right after Görünüm");
            for p in [Palette::light(), Palette::dark()] {
                // dock off (the dimmed rows) and on (the live ones): the same texts are noted either way
                for dock_enabled in [false, true] {
                    let s = Settings { dock_enabled, ..Default::default() };
                    let noted = noted_on_the_dock_page(&s, &p);
                    let entries = crate::dock_page::entries();
                    // (the weather-from-position card stands right after the weather city's row, inside the page, and notes its texts too)
                    // (and the card of the right island's own buttons, at the end of the right island's section: one more)
                    // (and the card of what our control centre shows, right under that switch: one more)
                    let extra = crate::dock::weather_card::cards(&p, &s).len() + 2;
                    assert_eq!(noted.len(), entries.len() + extra, "one card per entry, none dropped and none twice");
                    assert_eq!(noted.last().map(|f| f.title.as_str()), Some("Durum simgeleri"), "the buttons' card closes the page");
                    for e in &entries {
                        // searched by its own title, and by a word of its description, it is found and opens the Dock page
                        let hits = matching(noted.clone(), e.title);
                        assert!(hits.iter().any(|f| f.title == e.title && f.page == Page::Dock), "{} is not found by its title", e.field);
                        if let Some(d) = e.desc {
                            let word = d.split_whitespace().find(|w| w.chars().count() > 6).unwrap_or(d);
                            assert!(matching(noted.clone(), word).iter().any(|f| f.title == e.title), "{} is not found by `{word}`", e.field);
                        }
                    }
                    assert!(noted.iter().all(|f| f.page == Page::Dock));
                }
            }
        });
    }
}

#[cfg(all(test, windows))]
mod desktop_page_tests {
    use super::{COLLECT, COLLECT_AT, Found, PAGES, Page, experimental, matching, page_title};
    use crate::settings::Settings;
    use crate::theme::Palette;

    fn noted_on_the_desktop_page(s: &Settings, p: &Palette) -> Vec<Found> {
        COLLECT.with(|c| *c.borrow_mut() = Some(Vec::new()));
        COLLECT_AT.with(|a| a.set((Page::Desktop, None)));
        let _ = crate::desktop_page::page(p, s);
        COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default()
    }

    #[test]
    fn the_desktop_page_follows_the_dock_page_and_the_search_finds_every_desktop_setting_on_it() {
        crate::dock_page::while_turkish(|| {
            let at = |pg: Page| PAGES.iter().position(|x| x.0 == pg).unwrap();
            assert_eq!(at(Page::Desktop), at(Page::Dock) + 1, "the Masaüstü page comes right after Dock");
            for p in [Palette::light(), Palette::dark()] {
                for dock_enabled in [false, true] {
                    let s = Settings { dock_enabled, ..Default::default() };
                    let noted = noted_on_the_desktop_page(&s, &p);
                    let entries = crate::desktop_page::entries();
                    assert_eq!(noted.len(), entries.len(), "one card per entry, none dropped and none twice");
                    for e in &entries {
                        let hits = matching(noted.clone(), e.title);
                        assert!(hits.iter().any(|f| f.title == e.title && f.page == Page::Desktop), "{} is not found by its title", e.field);
                    }
                }
            }
        });
    }

    #[test]
    fn both_experimental_pages_are_marked_and_the_mark_is_not_part_of_their_names() {
        crate::dock_page::while_turkish(|| {
            let exp: Vec<Page> = PAGES.iter().map(|x| x.0).filter(|p| experimental(*p)).collect();
            assert_eq!(exp, [Page::Dock, Page::Desktop], "exactly these two");
            for (page, _, name) in PAGES {
                let title = page_title(page, name);
                if experimental(page) {
                    assert!(title.starts_with(name) && title.ends_with("(deneysel)"), "{title}");
                    assert!(!name.contains("eney"), "the name in the list stays plain so the search and the translation find it: {name}");
                } else {
                    assert_eq!(title, name, "a page that is not experimental is not marked");
                }
            }
            // the mark and the title word have their English pair
            let en: std::collections::HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
            assert!(en.contains("Deneysel") && en.contains("deneysel"));
            assert!(en.contains("Masaüstü"));
        });
    }

    /// The text of the function that starts with `signature`, from its opening brace to the matching closing one (string literals are
    /// skipped, so a brace inside a text does not count). The page's own braces end it, not a marker comment that may be moved.
    fn fn_body<'a>(src: &'a str, signature: &str) -> &'a str {
        let start = src.find(signature).unwrap_or_else(|| panic!("{signature} is not in the file any more"));
        let open = start + src[start..].find('{').expect("a body");
        let (mut depth, mut in_str, mut esc) = (0usize, false, false);
        for (i, c) in src[open..].char_indices() {
            if in_str {
                match (esc, c) {
                    (true, _) => esc = false,
                    (false, '\\') => esc = true,
                    (false, '"') => in_str = false,
                    _ => {}
                }
                continue;
            }
            match c {
                '"' => in_str = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[open..open + i + 1];
                    }
                }
                _ => {}
            }
        }
        panic!("{signature} has no closing brace");
    }

    #[test]
    fn the_body_finder_stops_at_the_functions_own_closing_brace() {
        let src = "fn a() { let s = \"}{\"; if x { y } }
fn b() { z }";
        assert_eq!(fn_body(src, "fn a("), "{ let s = \"}{\"; if x { y } }");
        assert_eq!(fn_body(src, "fn b("), "{ z }");
    }

    #[test]
    fn nothing_of_the_dock_or_the_desktop_is_on_the_developer_or_advanced_page() {
        // the pages' builders live in this file: their source must not read or write a dock_*, shell_* (but shell_submenu) or desktop_* field
        let src = include_str!("settings_view.rs");
        let dev = fn_body(src, "fn dev(p: &Palette");
        let adv = fn_body(src, "fn advanced(p: &Palette");
        // (a finder that found the wrong text would let anything through: both pages are long and are made of rows)
        assert!(dev.len() > 300 && adv.len() > 300, "{} {}", dev.len(), adv.len());
        for (name, body) in [("dev", dev), ("advanced", adv)] {
            for needle in [".dock_", ".shell_desktop", ".shell_win", ".shell_own", ".shell_tray", ".shell_hide", ".desktop_"] {
                assert!(!body.contains(needle), "{name} page still touches {needle}");
            }
        }
    }
}

#[cfg(test)]
mod hyperglass_tests {
    use super::{Hg, SLIDER_W, THUMB, slider_key, slider_value_at};
    use crate::settings::Settings;

    /// The list of pages gives way before the settings do: in a narrow pane it is a strip of icons, and the settings' column is
    /// then wide enough for a setting's words and its widest control side by side or one under the other.
    #[test]
    fn only_a_drives_root_has_a_drive_letter() {
        use std::path::Path;
        assert_eq!(super::drive_letter(Path::new(r"V:\")), Some('V'));
        assert_eq!(super::drive_letter(Path::new("c:")), Some('C'));
        assert_eq!(super::drive_letter(Path::new("D:/")), Some('D'));
        for other in [r"C:\Users", r"\\server\share", "", "C", r"1:\", r"C:\\"] {
            assert_eq!(super::drive_letter(Path::new(other)), None, "{other:?}");
        }
    }

    #[test]
    fn hiding_and_showing_a_drive_keeps_the_letters_once_and_in_order() {
        let mut s = crate::settings::Settings::default();
        super::set_drive_hidden(&mut s, 'v', true);
        super::set_drive_hidden(&mut s, 'D', true);
        super::set_drive_hidden(&mut s, 'V', true);
        assert_eq!(s.hidden_drives, ["D", "V"]);
        super::set_drive_hidden(&mut s, 'd', false);
        assert_eq!(s.hidden_drives, ["V"]);
        super::set_drive_hidden(&mut s, 'Z', false);
        super::set_drive_hidden(&mut s, '1', true);
        assert_eq!(s.hidden_drives, ["V"], "a drive that was not hidden, and what is no drive, change nothing");
        // a list written by hand is cleaned the first time it is changed
        s.hidden_drives = vec!["v:".into(), "x".into(), "V".into(), "?".into()];
        super::set_drive_hidden(&mut s, 'A', true);
        assert_eq!(s.hidden_drives, ["A", "V", "X"]);
    }

    #[test]
    fn a_colour_of_the_users_own_is_kept_as_rrggbb_or_refused_with_words() {
        assert_eq!(super::accent_answer("f7630c"), Ok("#F7630C".to_string()));
        assert_eq!(super::accent_answer(" #abc "), Ok("#AABBCC".to_string()));
        assert!(super::accent_answer("turuncu").is_err());
        assert!(super::accent_answer("").is_err());
        // every colour that is offered is a colour, and none is offered twice
        let unique: std::collections::HashSet<u32> = super::ACCENT_CHOICES.into_iter().collect();
        assert_eq!(unique.len(), super::ACCENT_CHOICES.len());
        assert!(super::ACCENT_CHOICES.iter().all(|c| *c <= 0xFF_FFFF));
    }

    #[test]
    fn a_narrow_pane_gets_the_strip_of_icons_and_a_readable_column() {
        assert!(!super::nav_is_strip(0.0), "a pane that was not measured yet gets the full list");
        assert!(super::nav_is_strip(480.0), "the narrowest window with the app's sidebar open");
        assert!(super::nav_is_strip(super::NAV_STRIP_BELOW - 1.0));
        assert!(!super::nav_is_strip(super::NAV_STRIP_BELOW));
        assert!(!super::nav_is_strip(1200.0));
        // the settings' column with the strip, in the narrowest pane the app's window allows (480): room for a list of the widest
        // kind (320) on a line of its own inside a card's padding, and for the words at their narrowest
        let column = 480.0 - super::NAV_STRIP_W - 48.0;
        assert!(column - 32.0 >= 320.0, "{column}");
        assert!(column - 32.0 >= super::WORDS_MIN + 34.0);
        // and with the full list just above the limit the column is no narrower than that
        assert!(super::NAV_STRIP_BELOW - super::NAV_W - 48.0 >= column - 16.0);
    }

    #[test]
    fn the_thumbs_travel_maps_to_0_through_100() {
        // a slider at x = 100: the thumb's centre runs from 100 + 9 to 100 + 220 - 9 (the classic round thumb), or from + 11 (the liquid one)
        for thumb in [THUMB, crate::liquid::SL_REST_W] {
            let at = |x: f32| slider_value_at(x, 100.0, SLIDER_W, thumb);
            assert_eq!(at(100.0), 0, "left of the track");
            assert_eq!(at(100.0 + thumb / 2.0), 0);
            assert_eq!(at(100.0 + SLIDER_W - thumb / 2.0), 100);
            assert_eq!(at(100.0 + SLIDER_W + 500.0), 100, "far right of the track, as a drag goes on past the end");
            assert_eq!(at(-300.0), 0);
            let mid = at(100.0 + SLIDER_W / 2.0);
            assert_eq!(mid, 50, "the middle of the track is the middle of the range");
            // the thumb drawn for a value is under the pointer that gave it
            for v in [0u8, 1, 37, 52, 99, 100] {
                let centre = 100.0 + f32::from(v) / 100.0 * (SLIDER_W - thumb) + thumb / 2.0;
                assert_eq!(at(centre), v);
            }
        }
        // the liquid thumb's drawn centre (liquid::slider_centre) is the pointer position that gives the value; it grows about its
        // centre while it is held, so the mapping always uses the resting width
        for v in 0..=100u8 {
            let centre = 100.0 + crate::liquid::slider_centre(SLIDER_W, f32::from(v) / 100.0);
            assert_eq!(slider_value_at(centre, 100.0, SLIDER_W, crate::liquid::SL_REST_W), v);
        }
        // a box too small to hold the thumb does not divide by zero
        assert_eq!(slider_value_at(5.0, 0.0, 0.0, THUMB), 0);
    }

    #[test]
    fn keys_move_a_slider_by_one_ten_or_to_an_end() {
        assert_eq!(slider_key(50, "right", false), Some(51));
        assert_eq!(slider_key(50, "up", false), Some(51));
        assert_eq!(slider_key(50, "left", false), Some(49));
        assert_eq!(slider_key(50, "down", false), Some(49));
        assert_eq!(slider_key(50, "right", true), Some(60));
        assert_eq!(slider_key(50, "left", true), Some(40));
        assert_eq!(slider_key(50, "pageup", false), Some(60));
        assert_eq!(slider_key(50, "pagedown", false), Some(40));
        assert_eq!(slider_key(50, "home", false), Some(0));
        assert_eq!(slider_key(50, "end", false), Some(100));
        // at the ends they stay (and are still taken, so the file list does not move)
        assert_eq!(slider_key(0, "left", false), Some(0));
        assert_eq!(slider_key(3, "left", true), Some(0));
        assert_eq!(slider_key(100, "right", false), Some(100));
        assert_eq!(slider_key(95, "pageup", false), Some(100));
        // a value the file had out of range counts as 100
        assert_eq!(slider_key(200, "left", false), Some(99));
        // other keys are not the slider's
        assert_eq!(slider_key(50, "a", false), None);
        assert_eq!(slider_key(50, "enter", false), None);
        assert_eq!(slider_key(50, "tab", false), None);
    }

    #[test]
    fn each_slider_reads_and_writes_its_own_setting() {
        let mut s = Settings::default();
        for (i, which) in Hg::ALL.into_iter().enumerate() {
            which.set(&mut s, 10 + i as u8);
        }
        assert_eq!([s.hg_frost, s.hg_tint, s.hg_refraction, s.hg_saturation, s.hg_surface], [10, 11, 12, 13, 14]);
        for (i, which) in Hg::ALL.into_iter().enumerate() {
            assert_eq!(which.get(&s), 10 + i as u8);
            assert_eq!(which as usize, i, "the slider id is the position on the card");
        }
        // a number out of range is cut on both sides
        Hg::Frost.set(&mut s, 250);
        assert_eq!(s.hg_frost, 100);
        s.hg_tint = 180;
        assert_eq!(Hg::Tint.get(&s), 100);
    }

    #[test]
    fn every_label_and_description_is_there() {
        for which in Hg::ALL {
            assert!(!which.title().is_empty() && !which.desc().is_empty());
        }
    }
}
