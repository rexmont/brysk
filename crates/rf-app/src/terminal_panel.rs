//! The terminal panel under the file list: a real shell on a PTY (`portable-pty`), parsed by
//! `vt100` and drawn as a grid of coloured runs. Ctrl+` toggles it; while it has focus its keys
//! go to the shell.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt;
use gpui_kit::assets::IconName as L;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use parking_lot::Mutex;
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use vt100::Parser;

use crate::theme::{self, Palette};

const ROWS: u16 = 24;
const COLS: u16 = 120;
/// The padding of the grid inside the panel.
const PAD_X: f32 = 12.;
const PAD_Y: f32 = 4.;
/// The strip above the grid: the panel's name and its close button (the button used to float
/// over the first lines of output).
const HEADER_H: f32 = 32.;
/// The terminal's font, size, cell width and row height (a monospaced face: 0.6 em a cell).
fn font_of(cx: &App) -> (String, f32, f32, f32) {
    let s = cx.global::<crate::settings::Settings>();
    let family = s.terminal_font.clone().unwrap_or_else(|| "Menlo".into());
    let size = s.terminal_font_size.unwrap_or(12).clamp(8, 28) as f32;
    (family, size, size * 0.6, (size * 4.0 / 3.0).max(10.0))
}
const SCROLLBACK: usize = 2000;

const BG: u32 = 0x1E1E1E;
const FG: u32 = 0xD4D4D4;

pub struct TerminalPanel {
    parser: Parser,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Arc<Mutex<Box<dyn portable_pty::Child + Send + Sync>>>,
    #[allow(dead_code)]
    master: Box<dyn MasterPty + Send>,
    focus: FocusHandle,
    /// Rows scrolled up from the bottom (0 = live).
    scroll: usize,
    /// The selected cells: the press's anchor and the head, in (row, column).
    select: Option<((u16, u16), (u16, u16))>,
    /// A drag with the left button is choosing the selection now.
    selecting: bool,
    /// Where the grid was painted (a mouse position is read against it).
    grid_bounds: std::rc::Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    /// Rows the PTY and the grid are sized to now (the panel's top edge is dragged).
    rows: u16,
}

/// The drag payload of the panel's top edge.
#[derive(Clone)]
struct TerminalResize;

struct TerminalGhost;
impl Render for TerminalGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl Drop for TerminalPanel {
    fn drop(&mut self) {
        let _ = self.child.lock().kill();
    }
}

fn nonzero(n: u16) -> NonZeroU16 {
    NonZeroU16::new(n.max(1)).expect("non zero")
}

impl TerminalPanel {
    pub fn new(dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize { rows: ROWS, cols: COLS, pixel_width: 0, pixel_height: 0 })
            .expect("a terminal can be opened");
        let mut cmd = CommandBuilder::new_default_prog();
        if dir.is_dir() {
            cmd.cwd(dir);
        }
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).expect("a shell starts");
        drop(pair.slave);
        let writer = pair.master.take_writer().expect("the terminal is writable");
        let mut reader = pair.master.try_clone_reader().expect("the terminal is readable");

        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Vec<u8>>();
        std::thread::Builder::new()
            .name("rf-terminal".into())
            .spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if tx.unbounded_send(buf[..n].to_vec()).is_err() {
                                break;
                            }
                        }
                    }
                }
            })
            .ok();

        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        cx.spawn(async move |this, cx| {
            while let Some(bytes) = rx.next().await {
                if this
                    .update(cx, |v, cx| {
                        v.parser.process(&bytes);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        Self {
            parser: Parser::new(nonzero(ROWS), nonzero(COLS), SCROLLBACK),
            writer: Arc::new(Mutex::new(writer)),
            child: Arc::new(Mutex::new(child)),
            master: pair.master,
            focus,
            scroll: 0,
            select: None,
            selecting: false,
            grid_bounds: Default::default(),
            rows: ROWS,
        }
    }

    /// Sizes the parser and the PTY to `rows` lines (the grid follows the panel's height).
    fn resize(&mut self, rows: u16, cx: &mut Context<Self>) {
        if rows == self.rows {
            return;
        }
        self.rows = rows;
        self.parser.set_size(nonzero(rows), nonzero(COLS));
        let _ = self.master.resize(PtySize { rows, cols: COLS, pixel_width: 0, pixel_height: 0 });
        self.select = None;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// The selection in reading order (`None` when nothing is chosen).
    fn selection(&self) -> Option<((u16, u16), (u16, u16))> {
        let (a, b) = self.select?;
        Some(if (a.0, a.1) <= (b.0, b.1) { (a, b) } else { (b, a) })
    }

    /// Whether the cell is inside the selection (the range is linear: from the anchor to the head).
    fn selected(&self, r: u16, c: u16) -> bool {
        let Some(((r0, c0), (r1, c1))) = self.selection() else { return false };
        if r < r0 || r > r1 {
            return false;
        }
        if r0 == r1 {
            return c >= c0 && c <= c1;
        }
        (r == r0 && c >= c0) || (r == r1 && c <= c1) || (r > r0 && r < r1)
    }

    /// The cell under a window position (the grid's place and font are known from the last paint).
    fn cell_at(&self, pos: Point<Pixels>, cx: &App) -> (u16, u16) {
        let (_, _, char_w, row_h) = font_of(cx);
        let Some(b) = self.grid_bounds.get() else { return (0, 0) };
        let x = (f32::from(pos.x - b.origin.x) - PAD_X).max(0.);
        let y = (f32::from(pos.y - b.origin.y) - PAD_Y).max(0.);
        (((y / row_h) as u16).min(ROWS - 1), ((x / char_w) as u16).min(COLS - 1))
    }

    /// The selected text to the clipboard (as the screen has it now).
    fn copy_selection(&self, cx: &mut App) {
        let Some(((r0, c0), (r1, c1))) = self.selection() else { return };
        let screen = self.parser.screen();
        let mut lines: Vec<String> = Vec::new();
        for r in r0..=r1 {
            let start = if r == r0 { c0 } else { 0 };
            let end = if r == r1 { c1 } else { COLS - 1 };
            let mut line = String::new();
            for c in start..=end {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                if cell.has_contents() {
                    line.push_str(&cell.contents());
                } else {
                    line.push(' ');
                }
            }
            lines.push(line.trim_end().to_string());
        }
        let text = lines.join("\n");
        if !text.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// The clipboard's text to the shell.
    fn paste(&mut self, cx: &mut App) {
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            self.write(text.as_bytes());
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut w = self.writer.lock();
        let _ = w.write_all(bytes);
        let _ = w.flush();
        self.scroll = 0;
        self.parser.screen_mut().set_scrollback(0);
    }

    fn key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let mut out: Vec<u8> = Vec::new();
        // Cmd+C / Cmd+V: the terminal's selection and the clipboard (Ctrl+C stays the shell's interrupt)
        if k.modifiers.platform && k.key == "c" {
            self.copy_selection(cx);
            cx.stop_propagation();
            return;
        }
        if k.modifiers.platform && k.key == "v" {
            self.paste(cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // the line-editing keys a terminal gives the shell: Option deletes a word, Cmd the line
        // (a shell reads them as the control keys it knows)
        if k.modifiers.alt && k.key == "backspace" {
            out.extend_from_slice(&[0x1b, 0x7f]);
        } else if k.modifiers.platform && k.key == "backspace" {
            out.push(0x15);
        } else if k.modifiers.platform && k.key == "left" {
            out.push(0x01);
        } else if k.modifiers.platform && k.key == "right" {
            out.push(0x05);
        } else if k.modifiers.platform && k.key == "k" {
            out.push(0x0b);
        } else {
        match k.key.as_str() {
            "enter" => out.push(b'\r'),
            "backspace" => out.push(0x7f),
            "tab" => out.extend_from_slice(b"\t"),
            "escape" => out.push(0x1b),
            "up" => out.extend_from_slice(b"\x1b[A"),
            "down" => out.extend_from_slice(b"\x1b[B"),
            "right" => out.extend_from_slice(b"\x1b[C"),
            "left" => out.extend_from_slice(b"\x1b[D"),
            "home" => out.extend_from_slice(b"\x1b[H"),
            "end" => out.extend_from_slice(b"\x1b[F"),
            "pageup" => out.extend_from_slice(b"\x1b[5~"),
            "pagedown" => out.extend_from_slice(b"\x1b[6~"),
            "delete" => out.extend_from_slice(b"\x1b[3~"),
            "space" => out.push(b' '),
            _ => {
                if k.modifiers.control {
                    if let Some(c) = k.key.chars().next() {
                        out.push((c.to_ascii_uppercase() as u8) & 0x1f);
                    }
                } else if let Some(text) = &k.key_char {
                    out.extend_from_slice(text.as_bytes());
                } else if !k.modifiers.platform && !k.modifiers.alt {
                    out.extend_from_slice(k.key.as_bytes());
                }
            }
        }
        }
        if !out.is_empty() {
            self.write(&out);
            cx.stop_propagation();
            cx.notify();
        }
    }
}

/// xterm's 256 colours: 16 named, a 6×6×6 cube, then grey.
fn index_color(i: u8) -> u32 {
    const BASE: [u32; 16] = [
        0x000000, 0xCD0000, 0x00CD00, 0xCDCD00, 0x0000EE, 0xCD00CD, 0x00CDCD, 0xE5E5E5, 0x7F7F7F, 0xFF0000, 0x00FF00,
        0xFFFF00, 0x5C5CFF, 0xFF00FF, 0x00FFFF, 0xFFFFFF,
    ];
    if (i as usize) < 16 {
        return BASE[i as usize];
    }
    if i < 232 {
        let i = i as u32 - 16;
        let f = |x: u32| if x == 0 { 0 } else { 55 + x * 40 };
        return (f(i / 36) << 16) | (f((i % 36) / 6) << 8) | f(i % 6);
    }
    let v = 8 + (i as u32 - 232) * 10;
    (v << 16) | (v << 8) | v
}

fn color(c: vt100::Color, default: u32) -> u32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) => index_color(i),
        vt100::Color::Rgb(r, g, b) => (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
    }
}

impl Render for TerminalPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(_window);
        let (family, size, char_w, row_h) = font_of(cx);
        // the panel's height (`None` = 24 rows): its top edge is dragged, the status bar below is fixed
        let max_h = (f32::from(_window.viewport_size().height) - 180.).max(140.);
        let default_h = HEADER_H + PAD_Y * 2. + row_h * ROWS as f32;
        let height = cx
            .global::<crate::settings::Settings>()
            .terminal_height
            .map(|h| h as f32)
            .unwrap_or(default_h)
            .clamp(HEADER_H + PAD_Y * 2. + row_h * 3., max_h);
        let visible_rows = (((height - HEADER_H - PAD_Y * 2.) / row_h).floor() as i64).clamp(3, 60) as u16;
        if visible_rows != self.rows {
            self.resize(visible_rows, cx);
        }
        let rows = self.rows;
        let screen = self.parser.screen();
        let (cursor_row, cursor_col) = screen.cursor_position();
        let cursor_visible = !screen.hide_cursor();
        let mut lines: Vec<AnyElement> = Vec::new();
        for r in 0..rows {
            // one span per run of cells sharing colours (and selection), not one per cell
            let mut runs: Vec<(String, u32, u32, bool)> = Vec::new();
            for c in 0..COLS {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let (fg, bg) = (color(cell.fgcolor(), FG), color(cell.bgcolor(), BG));
                // a space stays a space: a run that ends in one would lose it before the next run,
                // and the prompt and what is typed would touch
                let text = if cell.has_contents() { cell.contents().to_string() } else { "\u{00A0}".into() };
                let sel = self.selected(r, c);
                match runs.last_mut() {
                    Some((s, f, b, x)) if *f == fg && *b == bg && *x == sel => s.push_str(&text),
                    _ => runs.push((text, fg, bg, sel)),
                }
            }
            lines.push(
                h_flex()
                    .h(px(row_h))
                    .font_family(family.clone())
                    .text_size(px(size))
                    .whitespace_nowrap()
                    .children(runs.into_iter().map(|(text, fg, bg, sel)| {
                        div()
                            .text_color(gpui_kit::rgb(fg))
                            .when(bg != BG, |d| d.bg(gpui_kit::rgb(bg)))
                            // the selection is the app's own colour, over the cell's
                            .when(sel, |d| d.bg(p.selection))
                            .child(text)
                    }))
                    .into_any_element(),
            );
        }
        let close = div()
            .id("terminal-close")
            .size(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::RADIUS_SM)
            .cursor_pointer()
            .hover(|s| s.bg(gpui_kit::rgb(0x3A3A3A)))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(TerminalEvent::Close)))
            .child(Icon::new(L::X).size(px(12.)).text_color(gpui_kit::rgb(0xAAAAAA)));
        let bounds = self.grid_bounds.clone();
        v_flex()
            .id("terminal-panel")
            .relative()
            .track_focus(&self.focus)
            .on_drag_move(cx.listener(|_, e: &DragMoveEvent<TerminalResize>, _, cx| {
                // the bottom (above the status bar) stays, the top follows the pointer
                let h = (f32::from(e.bounds.bottom()) - f32::from(e.event.position.y)).clamp(120., 900.);
                let cur = cx.global::<crate::settings::Settings>().terminal_height.unwrap_or(0) as f32;
                if (cur - h).abs() > 1. {
                    crate::settings::update_live(cx, |s| s.terminal_height = Some(h.round() as u32));
                }
            }))
            .on_key_down(cx.listener(|v, ev: &KeyDownEvent, _, cx| v.key_down(ev, cx)))
            .on_scroll_wheel(cx.listener(|v, ev: &ScrollEvent, _, cx| {
                let (_, _, _, row_h) = font_of(cx);
                let dy = match ev.delta {
                    ScrollDelta::Pixels(pt) => f32::from(pt.y) / (row_h * 2.),
                    ScrollDelta::Lines(l) => l.y,
                };
                let max = v.parser.screen().scrollback();
                if dy > 0. {
                    v.scroll = (v.scroll + dy.ceil() as usize).min(max);
                } else {
                    v.scroll = v.scroll.saturating_sub((-dy).ceil() as usize);
                }
                v.parser.screen_mut().set_scrollback(v.scroll);
                cx.notify();
            }))
            .w_full()
            .h(px(height))
            .flex_shrink_0()
            .rounded_t(theme::RADIUS)
            .overflow_hidden()
            .border_t_1()
            .border_color(p.border)
            .bg(gpui_kit::rgb(BG))
            .text_color(gpui_kit::rgb(FG))
            // the strip above the grid: the panel's name and its close button (which used to float
            // over the first lines of output)
            .child(
                h_flex()
                    .h(px(HEADER_H))
                    .flex_shrink_0()
                    .px_3()
                    .gap_2()
                    .items_center()
                    .bg(gpui_kit::rgb(0x252526))
                    .border_b_1()
                    .border_color(gpui_kit::rgb(0x333333))
                    .child(Icon::new(L::Terminal).size(px(14.)).text_color(gpui_kit::rgb(0xAAAAAA)))
                    .child(div().text_sm().text_color(gpui_kit::rgb(0xCCCCCC)).child("Terminal"))
                    .child(div().flex_1())
                    .child(close),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_1()
                    .overflow_hidden()
                    .px(px(PAD_X))
                    .py(px(PAD_Y))
                    // a press picks the keyboard and starts a selection; dragging extends it
                    .on_mouse_down(MouseButton::Left, cx.listener(|v, ev: &MouseDownEvent, window, cx| {
                        window.focus(&v.focus, cx);
                        let cell = v.cell_at(ev.position, cx);
                        v.select = Some((cell, cell));
                        v.selecting = true;
                        cx.notify();
                    }))
                    .on_mouse_move(cx.listener(|v, ev: &MouseMoveEvent, _, cx| {
                        if !v.selecting || ev.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        let cell = v.cell_at(ev.position, cx);
                        if let Some((anchor, _)) = v.select {
                            v.select = Some((anchor, cell));
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|v, _, _, cx| {
                        v.selecting = false;
                        cx.notify();
                    }))
                    // where the grid is (the mouse position is read against it)
                    .child(canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {}).absolute().size_full())
                    .children(lines)
                    // the cursor: an outlined block on its own cell, blinking while the window has the keyboard
                    .when(cursor_visible && self.scroll == 0 && cursor_row < rows, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(PAD_X + f32::from(cursor_col) * char_w))
                                .top(px(PAD_Y + f32::from(cursor_row) * row_h))
                                .w(px(char_w))
                                .h(px(row_h - 2.))
                                .rounded(px(1.))
                                .bg(gpui_kit::rgb(FG))
                                .with_animation(
                                    ("term-cursor", 0usize),
                                    Animation::new(std::time::Duration::from_millis(1060)).repeat().with_easing(|t| if t < 0.5 { 1.0 } else { 0.0 }),
                                    |el, t| el.opacity(t),
                                ),
                        )
                    }),
            )
            // the top edge: dragged up or down to change the panel's height
            .child(
                div()
                    .id("terminal-resize")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(6.))
                    .cursor_row_resize()
                    .hover(|s| s.bg(gpui_kit::rgb(0x444444)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_drag(TerminalResize, |_, _, _, cx| cx.new(|_| TerminalGhost)),
            )
    }
}

/// What the panel asks of the window that holds it.
#[derive(Clone, Copy, Debug)]
pub enum TerminalEvent {
    Close,
}
impl EventEmitter<TerminalEvent> for TerminalPanel {}
