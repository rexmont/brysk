//! A small Fluent dialog (title, message, optional text box, buttons) drawn by the app, so
//! questions look like the rest of Çanta instead of a Win32 message box. One at a time;
//! the workspace of its window paints it on top.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{self, Palette};

/// Button handler: gets the text box value (if any). `Err(message)` keeps the dialog open and
/// shows the message under the text box (invalid input).
pub type OnButton = Rc<dyn Fn(Option<String>, &mut Window, &mut App) -> Result<(), String>>;

pub struct Button {
    pub label: SharedString,
    pub kind: Kind,
    pub run: OnButton,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Primary,
    Normal,
    Danger,
}

impl Button {
    pub fn new(label: impl Into<SharedString>, kind: Kind, run: impl Fn(Option<String>, &mut Window, &mut App) -> Result<(), String> + 'static) -> Self {
        Self { label: label.into(), kind, run: Rc::new(run) }
    }
    /// A button that just closes.
    pub fn cancel() -> Self {
        Self::new(crate::t!("İptal"), Kind::Normal, |_, _, _| Ok(()))
    }
}

/// A labelled row of mutually exclusive options (segmented control). The caller keeps the
/// `selected` cell and reads it in its button handler.
pub struct Choice {
    pub label: SharedString,
    pub options: Vec<SharedString>,
    pub selected: Rc<std::cell::Cell<usize>>,
    /// Shown only while this says so; re-checked on every redraw, so one choice can follow another's selection.
    pub visible: Option<Rc<dyn Fn() -> bool>>,
}

pub struct Check {
    pub label: SharedString,
    pub checked: Rc<std::cell::Cell<bool>>,
}

/// HSV (hue in degrees 0..360, saturation and value 0..1) as 0xRRGGBB.
fn hsv_color(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.);
    let (s, v) = (s.clamp(0., 1.), v.clamp(0., 1.));
    let c = v * s;
    let x = c * (1. - ((h / 60.) % 2. - 1.).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.) as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let f = |v: f32| ((v + m).clamp(0., 1.) * 255.).round() as u32;
    f(r) << 16 | f(g) << 8 | f(b)
}

/// 0xRRGGBB as HSV (hue in degrees 0..360, saturation and value 0..1).
fn color_hsv(c: u32) -> (f32, f32, f32) {
    let f = |v: u32| (v & 0xFF) as f32 / 255.;
    let (r, g, b) = (f(c >> 16), f(c >> 8), f(c));
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0. {
        0.
    } else if max == r {
        60. * (((g - b) / d).rem_euclid(6.))
    } else if max == g {
        60. * ((b - r) / d + 2.)
    } else {
        60. * ((r - g) / d + 4.)
    };
    (h, if max == 0. { 0. } else { d / max }, max)
}

/// Which bar of the colour field a drag is on.
#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Hue,
    Square,
}

/// A colour field in a dialog: a hue bar over a saturation/value square, with a hex box.
struct ColorField {
    /// HSV as the square and the bar show it.
    hsv: Rc<Cell<(f32, f32, f32)>>,
    /// The hex box is being set from the field: its change is not the user's.
    syncing: Rc<Cell<bool>>,
    input: Entity<InputState>,
    /// The bars' places in the window, as last painted.
    hue_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    square_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

pub struct DialogView {
    title: SharedString,
    message: Option<SharedString>,
    error: Option<SharedString>,
    input: Option<Entity<InputState>>,
    /// A colour field under the text box, when the dialog asks for a colour.
    color: Option<ColorField>,
    choices: Vec<Choice>,
    check: Option<Check>,
    buttons: Vec<Button>,
    focus: FocusHandle,
    /// Keyboard control: a button index, or `buttons.len()` for the optional checkbox.
    /// Starts on the main button; a text-input dialog starts in its input instead.
    keyed: Option<usize>,
    _sub: Option<Subscription>,
}

struct Host(Option<(AnyWindowHandle, Entity<DialogView>, Option<FocusHandle>)>);
impl Global for Host {}

/// Shows a dialog. `input = Some(initial)` adds a text box (Enter = first Primary button).
pub fn show(
    title: impl Into<SharedString>,
    message: Option<String>,
    input: Option<(String, String)>,
    buttons: Vec<Button>,
    window: &mut Window,
    cx: &mut App,
) {
    show_with(title, message, input, Vec::new(), buttons, window, cx)
}

/// `show` plus option rows under the text box.
pub fn show_with(
    title: impl Into<SharedString>,
    message: Option<String>,
    input: Option<(String, String)>,
    choices: Vec<Choice>,
    buttons: Vec<Button>,
    window: &mut Window,
    cx: &mut App,
) {
    show_inner(title, message, input, false, choices, None, None, buttons, window, cx)
}

/// A notice with one optional, large checkbox.
pub fn show_check(title: impl Into<SharedString>, message: Option<String>, check: Check, buttons: Vec<Button>, window: &mut Window, cx: &mut App) {
    show_inner(title, message, None, false, Vec::new(), Some(check), None, buttons, window, cx)
}

/// A plain notice with one button.
pub fn notice(title: impl Into<SharedString>, message: String, window: &mut Window, cx: &mut App) {
    show(title, Some(message), None, vec![Button::new(crate::t!("Tamam"), Kind::Primary, |_, _, _| Ok(()))], window, cx)
}

/// A yes/no question. The receiver gets `true` for "Evet" and `false` for "Hayır"; Escape, or a dialog put away some other way,
/// drops the sender with the dialog, which a waiting side reads as "no" too (`rx.await.unwrap_or(false)`).
///
/// For questions that were Windows message boxes shown from the shell thread: those belonged to that thread's hidden window, so
/// Windows opened them BEHIND the program's own window and without the focus (issue 30: the question about a changed file
/// extension had to be found with Alt+Tab), and they looked like nothing else in the program.
pub fn ask(title: impl Into<SharedString>, message: String, window: &mut Window, cx: &mut App) -> futures::channel::oneshot::Receiver<bool> {
    let (tx, rx) = futures::channel::oneshot::channel::<bool>();
    let tx = Rc::new(std::cell::Cell::new(Some(tx)));
    let answer = |yes: bool| {
        let tx = tx.clone();
        move |_: Option<String>, _: &mut Window, _: &mut App| {
            if let Some(tx) = tx.take() {
                let _ = tx.send(yes);
            }
            Ok(())
        }
    };
    let buttons = vec![Button::new(crate::t!("Evet"), Kind::Primary, answer(true)), Button::new(crate::t!("Hayır"), Kind::Normal, answer(false))];
    show(title, Some(message), None, buttons, window, cx);
    rx
}

/// A dialog whose text box hides what is typed (passwords).
pub fn show_secret(title: impl Into<SharedString>, message: Option<String>, placeholder: String, buttons: Vec<Button>, window: &mut Window, cx: &mut App) {
    show_inner(title, message, Some((String::new(), placeholder)), true, Vec::new(), None, None, buttons, window, cx)
}

/// A colour picker dialog: a hue bar, a saturation/value square and a hex box. `apply` gets
/// the chosen opaque colour (0xRRGGBB) when the user saves.
pub fn show_color(title: impl Into<SharedString>, current: u32, apply: impl Fn(u32, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let hsv = Rc::new(Cell::new(color_hsv(current)));
    let apply: Rc<dyn Fn(u32, &mut App)> = Rc::new(apply);
    let buttons = vec![
        Button::new(crate::t!("Kaydet"), Kind::Primary, {
            let hsv = hsv.clone();
            let apply = apply.clone();
            move |_, _, cx| {
                let (h, s, v) = hsv.get();
                apply(hsv_color(h, s, v), cx);
                Ok(())
            }
        }),
        Button::cancel(),
    ];
    show_inner(title, None, None, false, Vec::new(), None, Some(hsv), buttons, window, cx);
}

#[allow(clippy::too_many_arguments)]
fn show_inner(
    title: impl Into<SharedString>,
    message: Option<String>,
    input: Option<(String, String)>,
    masked: bool,
    choices: Vec<Choice>,
    check: Option<Check>,
    hsv: Option<Rc<Cell<(f32, f32, f32)>>>,
    buttons: Vec<Button>,
    window: &mut Window,
    cx: &mut App,
) {
    let restore = window.focused(cx);
    let view = cx.new(|cx| {
        let color = hsv.map(|hsv| {
            let (h, s, v) = hsv.get();
            let input = cx.new(|cx| {
                let mut i = InputState::new(window, cx).placeholder("#RRGGBB");
                i.set_value(format!("#{:06X}", hsv_color(h, s, v)), window, cx);
                i
            });
            ColorField { hsv, syncing: Rc::new(Cell::new(false)), input, hue_bounds: Default::default(), square_bounds: Default::default() }
        });
        let input = match &color {
            Some(c) => Some(c.input.clone()),
            None => input.map(|(initial, placeholder)| {
                cx.new(|cx| {
                    let mut s = InputState::new(window, cx).placeholder(placeholder).masked(masked);
                    s.set_value(initial, window, cx);
                    s
                })
            }),
        };
        let sub = input.as_ref().map(|i| {
            cx.subscribe_in(i, window, |this: &mut DialogView, input, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.press_primary(window, cx);
                } else if let InputEvent::Change = ev {
                    if let Some(color) = &this.color
                        && !color.syncing.get()
                        && let Some(hsv) = rf_win::accent::parse_hex(&input.read(cx).value()).map(color_hsv)
                    {
                        color.hsv.set(hsv);
                    }
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                    cx.notify();
                }
            })
        });
        let keyed = if input.is_some() { None } else { main_button(&buttons.iter().map(|b| b.kind).collect::<Vec<_>>()).or(Some(0)) };
        DialogView {
            title: title.into(),
            message: message.map(Into::into),
            error: None,
            input,
            color,
            choices,
            check,
            buttons,
            focus: cx.focus_handle(),
            keyed,
            _sub: sub,
        }
    });
    match view.read(cx).input.clone() {
        Some(i) => i.update(cx, |s, cx| s.focus(window, cx)),
        None => window.focus(&view.read(cx).focus.clone(), cx),
    }
    cx.set_global(Host(Some((window.window_handle(), view, restore))));
    window.refresh();
}

pub fn current(window: &Window, cx: &App) -> Option<Entity<DialogView>> {
    let (handle, view, _) = cx.try_global::<Host>()?.0.as_ref()?;
    (*handle == window.window_handle()).then(|| view.clone())
}

pub fn close(window: &mut Window, cx: &mut App) {
    let Some(Some((_, _, restore))) = cx.try_global::<Host>().map(|h| h.0.clone()) else { return };
    cx.set_global(Host(None));
    if let Some(f) = restore {
        window.focus(&f, cx);
    }
    window.refresh();
}

impl DialogView {
    fn value(&self, cx: &App) -> Option<String> {
        self.input.as_ref().map(|i| i.read(cx).value().to_string())
    }

    fn press(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix == self.buttons.len() && let Some(check) = &self.check {
            check.checked.set(!check.checked.get());
            cx.notify();
            return;
        }
        let Some(b) = self.buttons.get(ix) else { return };
        let (run, value) = (b.run.clone(), self.value(cx));
        match run(value, window, cx) {
            Ok(()) => close(window, cx),
            Err(e) => {
                self.error = Some(e.into());
                cx.notify();
            }
        }
    }

    /// Moves the keyboard to the next (`step` 1) or the previous (-1) button, round. From the text box it goes to the first or the
    /// last button, and the box gives up the keyboard.
    fn step(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.buttons.len() + usize::from(self.check.is_some());
        if n == 0 {
            return;
        }
        self.keyed = Some(next_button(self.keyed, step, n));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Enter: the dialog's main button, which is the `Primary` one or, in a question whose answer destroys something, the `Danger`
    /// one. WHY (issue 42: "When using Shift + Delete ... pressing Enter does not confirm the action"): Enter looked for `Primary`
    /// only, and the permanent delete's "Delete" is `Danger`, so Enter did nothing there. Explorer's own question takes Enter too.
    fn press_primary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = main_button(&self.buttons.iter().map(|b| b.kind).collect::<Vec<_>>()) {
            self.press(ix, window, cx);
        }
    }

    /// Sets the colour from a press or a drag on the hue bar or the saturation/value square.
    fn pick_color(&mut self, which: Drag, pos: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(color) = &self.color else { return };
        let bounds = match which {
            Drag::Hue => color.hue_bounds.get(),
            Drag::Square => color.square_bounds.get(),
        };
        let Some(bounds) = bounds else { return };
        let x = ((pos.x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
        let y = ((pos.y - bounds.origin.y) / bounds.size.height).clamp(0., 1.);
        let (h, s, v) = color.hsv.get();
        let next = match which {
            Drag::Hue => (x * 360., s, v),
            Drag::Square => (h, x, 1. - y),
        };
        color.hsv.set(next);
        if let Some(input) = &self.input {
            color.syncing.set(true);
            let hex = format!("#{:06X}", hsv_color(next.0, next.1, next.2));
            input.update(cx, |i, cx| i.set_value(hex, window, cx));
        }
        cx.notify();
    }

    /// The colour field: a preview, the hue bar and the saturation/value square.
    fn render_color(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let color = self.color.as_ref()?;
        let (h, s, v) = color.hsv.get();
        let (hue_bounds, square_bounds) = (color.hue_bounds.clone(), color.square_bounds.clone());
        let now = hsv_color(h, s, v);
        let hue_strip = h_flex().absolute().inset_0().children((0..6).map(|i| {
            let a = i as f32 * 60.;
            div().flex_1().h_full().bg(linear_gradient(
                90.,
                linear_color_stop(hsla(a / 360., 1., 0.5, 1.), 0.),
                linear_color_stop(hsla((a + 60.) / 360., 1., 0.5, 1.), 1.),
            ))
        }));
        Some(
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().size(px(24.)).rounded(px(4.)).border_1().border_color(p.border).bg(rgb(now)))
                        .child(div().text_xs().text_color(p.text_secondary).child(format!("#{now:06X}"))),
                )
                .child(
                    div()
                        .id("dlg-hue")
                        .relative()
                        .h(px(16.))
                        .w_full()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .child(hue_strip)
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(relative(h / 360.))
                                .w(px(3.))
                                .ml(px(-1.5))
                                .rounded_full()
                                .bg(white())
                                .border_1()
                                .border_color(p.border),
                        )
                        .child(canvas(move |bounds, _, _| hue_bounds.set(Some(bounds)), |_, _, _, _| {}).absolute().size_full())
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, window, cx| this.pick_color(Drag::Hue, ev.position, window, cx)))
                        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                            if ev.pressed_button == Some(MouseButton::Left) {
                                this.pick_color(Drag::Hue, ev.position, window, cx);
                            }
                        })),
                )
                .child(
                    div()
                        .id("dlg-sl")
                        .relative()
                        .h(px(150.))
                        .w_full()
                        .rounded(px(6.))
                        .overflow_hidden()
                        .bg(hsla(h / 360., 1., 0.5, 1.))
                        .child(div().absolute().inset_0().bg(linear_gradient(
                            90.,
                            linear_color_stop(white(), 0.),
                            linear_color_stop(hsla(0., 0., 1., 0.), 1.),
                        )))
                        .child(div().absolute().inset_0().bg(linear_gradient(
                            180.,
                            linear_color_stop(hsla(0., 0., 0., 0.), 0.),
                            linear_color_stop(black(), 1.),
                        )))
                        .child(
                            div()
                                .absolute()
                                .left(relative(s))
                                .top(relative(1. - v))
                                .size(px(12.))
                                .ml(px(-6.))
                                .mt(px(-6.))
                                .rounded_full()
                                .border_2()
                                .border_color(white())
                                .shadow_sm(),
                        )
                        .child(canvas(move |bounds, _, _| square_bounds.set(Some(bounds)), |_, _, _, _| {}).absolute().size_full())
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, window, cx| this.pick_color(Drag::Square, ev.position, window, cx)))
                        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                            if ev.pressed_button == Some(MouseButton::Left) {
                                this.pick_color(Drag::Square, ev.position, window, cx);
                            }
                        })),
                )
                .into_any_element(),
        )
    }
}

impl Render for DialogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        let mut buttons = h_flex().gap_2().justify_end();
        for (ix, b) in self.buttons.iter().enumerate() {
            let (bg, fg) = match b.kind {
                Kind::Primary => (p.accent, p.accent_text),
                Kind::Danger => (p.danger, p.accent_text),
                Kind::Normal => (p.hover, p.text),
            };
            let keyed = self.keyed == Some(ix);
            buttons = buttons.child(
                div()
                    .id(("dlg-btn", ix))
                    // the keyboard's button: a ring in the text's colour around it, outside its own fill
                    .when(keyed, |d| d.border_2().border_color(p.text))
                    .min_w(px(96.))
                    .h(px(32.))
                    .px_4()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(theme::RADIUS_SM)
                    .text_sm()
                    .bg(bg)
                    .text_color(fg)
                    .when(b.kind == Kind::Normal && !keyed, |d| d.border_1().border_color(p.border))
                    .hover(|s| s.opacity(0.9))
                    .active(|s| s.opacity(0.8))
                    .child(b.label.clone())
                    .on_click(cx.listener(move |this, _, window, cx| this.press(ix, window, cx))),
            );
        }
        let mut choice_rows = Vec::new();
        for (ci, c) in self.choices.iter().enumerate() {
            if c.visible.as_ref().is_some_and(|v| !v()) {
                continue;
            }
            let mut seg = h_flex().p(px(2.)).gap(px(2.)).rounded(theme::RADIUS_SM).bg(p.content_bg).border_1().border_color(p.border);
            let cur = c.selected.get();
            for (oi, o) in c.options.iter().enumerate() {
                let on = oi == cur;
                let cell = c.selected.clone();
                seg = seg.child(
                    div()
                        .id(SharedString::from(format!("dlg-ch-{ci}-{oi}")))
                        .flex_1()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .text_sm()
                        .when(on, |d| d.bg(p.card_bg).shadow_sm().font_weight(FontWeight::MEDIUM))
                        .when(!on, |d| d.text_color(p.text_secondary).hover(|s| s.bg(p.hover)))
                        .child(o.clone())
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cell.set(oi);
                            cx.notify();
                        })),
                );
            }
            choice_rows.push(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().text_color(p.text_secondary).child(c.label.clone()))
                    .child(seg),
            );
        }
        let check = self.check.as_ref().map(|check| {
            let on = check.checked.get();
            let keyed = self.keyed == Some(self.buttons.len());
            let me = cx.entity().downgrade();
            h_flex().id("dlg-check").h(px(40.)).gap_3().items_center().cursor_pointer()
                .role(Role::CheckBox).aria_label(check.label.clone()).aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when(keyed, |d| d.aria_active_descendant())
                .child(div().size(px(22.)).flex_shrink_0().rounded(px(4.)).border_2()
                    .border_color(if keyed { p.text } else if on { p.accent } else { p.text_secondary })
                    .bg(if on { p.accent } else { p.content_bg }).flex().items_center().justify_center()
                    .when(on, |d| d.child(gpui_kit::component::Icon::new(gpui_kit::assets::IconName::Check).size(px(16.)).text_color(p.accent_text))))
                .child(div().text_sm().whitespace_nowrap().child(check.label.clone()))
                .on_click(cx.listener(|this, _, window, cx| {
                    let ix = this.buttons.len();
                    this.keyed = Some(ix);
                    window.focus(&this.focus, cx);
                    this.press(ix, window, cx);
                }))
                .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                    let _ = me.update(cx, |this, cx| this.press(this.buttons.len(), window, cx));
                })
        });
        div()
            .id("dialog-layer")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.35))
            .track_focus(&self.focus)
            .key_context(crate::actions::DIALOG_CTX)
            .on_action(cx.listener(|this, _: &crate::actions::DialogNext, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::DialogPrev, window, cx| this.step(-1, window, cx)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                // (the text box keeps its own keys while it has the keyboard)
                let in_box = this.input.as_ref().is_some_and(|i| i.read(cx).focus_handle(cx).is_focused(window));
                match ev.keystroke.key.as_str() {
                    "escape" => {
                        close(window, cx);
                        cx.stop_propagation();
                    }
                    "left" | "up" if !in_box => {
                        this.step(-1, window, cx);
                        cx.stop_propagation();
                    }
                    "right" | "down" if !in_box => {
                        this.step(1, window, cx);
                        cx.stop_propagation();
                    }
                    // (not a HELD Enter: the press that asked the question, still down, must not answer it)
                    "enter" | "space" if !in_box && !ev.is_held => {
                        match this.keyed {
                            Some(ix) => this.press(ix, window, cx),
                            None if ev.keystroke.key == "enter" => this.press_primary(window, cx),
                            None => {}
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
            .child(
                v_flex()
                    .w(px(440.))
                    .rounded(theme::RADIUS)
                    .bg(p.card_bg)
                    .border_1()
                    .border_color(p.border)
                    .shadow_lg()
                    .overflow_hidden()
                    .text_color(p.text)
                    .child(
                        v_flex()
                            .p_6()
                            .gap_3()
                            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(self.title.clone()))
                            .children(self.message.clone().map(|m| div().text_sm().text_color(p.text_secondary).child(m)))
                            .children(self.render_color(&p, cx))
                            .children(self.input.as_ref().map(|i| {
                                div()
                                    .h(px(34.))
                                    .px_2()
                                    .flex()
                                    .items_center()
                                    .rounded(theme::RADIUS_SM)
                                    .bg(p.content_bg)
                                    .border_1()
                                    .border_color(if self.error.is_some() { p.danger } else { p.accent })
                                    .child(Input::new(i).appearance(false))
                            }))
                            .children(self.error.clone().map(|e| div().text_xs().text_color(p.danger).child(e)))
                            .children(choice_rows)
                            .children(check),
                    )
                    .child(div().px_6().py_4().bg(p.hover).border_t_1().border_color(p.divider).child(buttons))
                    .with_animation("dialog-in", Animation::new(std::time::Duration::from_millis(160)).with_easing(ease_out_quint()), |el, t| {
                        el.opacity(t).mt(px(10. * (1. - t)))
                    }),
            )
    }
}

/// The button after `from` going `step` (round); from none: the first going forward, the last going back.
fn next_button(from: Option<usize>, step: isize, n: usize) -> usize {
    match from {
        None if step >= 0 => 0,
        None => n - 1,
        Some(i) => (i as isize + step).rem_euclid(n as isize) as usize,
    }
}

/// Which button Enter presses: the first `Primary`, else the first `Danger`, else none.
fn main_button(kinds: &[Kind]) -> Option<usize> {
    kinds.iter().position(|k| *k == Kind::Primary).or_else(|| kinds.iter().position(|k| *k == Kind::Danger))
}

#[cfg(test)]
mod main_button_tests {
    use super::{Kind, main_button};

    #[test]
    fn a_colour_goes_to_hsv_and_back() {
        for c in [0x000000u32, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0x73A8B8, 0x125C77, 0x8C3A3A, 0xF7630C] {
            let (h, s, v) = super::color_hsv(c);
            assert_eq!(super::hsv_color(h, s, v), c, "{c:06X}");
        }
        assert_eq!(super::color_hsv(0xFF0000).0, 0.);
        assert!((super::color_hsv(0x00FF00).0 - 120.).abs() < 1e-4);
        assert!((super::color_hsv(0x0000FF).0 - 240.).abs() < 1e-4);
        assert_eq!(super::color_hsv(0x808080).1, 0., "a grey has no saturation");
        assert_eq!(super::hsv_color(360., 1., 1.), 0xFF0000, "360 degrees is red again");
        assert_eq!(super::hsv_color(0., 0., 0.), 0x000000);
    }

    #[test]
    fn the_keyboard_goes_round_the_buttons() {
        use super::next_button;
        assert_eq!((next_button(Some(0), 1, 2), next_button(Some(1), 1, 2)), (1, 0));
        assert_eq!((next_button(Some(0), -1, 2), next_button(None, 1, 3), next_button(None, -1, 3)), (1, 0, 2));
    }

    #[test]
    fn enter_presses_the_primary_button_else_the_danger_one() {
        assert_eq!(main_button(&[Kind::Normal, Kind::Primary]), Some(1));
        assert_eq!(main_button(&[Kind::Danger, Kind::Normal]), Some(0), "a permanent delete: Enter confirms it (issue 42)");
        assert_eq!(main_button(&[Kind::Danger, Kind::Primary]), Some(1), "a primary button wins over a danger one");
        assert_eq!(main_button(&[Kind::Normal]), None);
    }
}
