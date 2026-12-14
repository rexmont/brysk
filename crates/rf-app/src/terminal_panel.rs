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
const ROW_H: f32 = 16.;
const FONT: f32 = 12.;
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
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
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
        let screen = self.parser.screen();
        let (cursor_row, cursor_col) = screen.cursor_position();
        let cursor_visible = !screen.hide_cursor();
        let mut lines: Vec<AnyElement> = Vec::new();
        for r in 0..ROWS {
            // one span per run of cells sharing colours, not one per cell
            let mut runs: Vec<(String, u32, u32)> = Vec::new();
            for c in 0..COLS {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let (fg, bg) = (color(cell.fgcolor(), FG), color(cell.bgcolor(), BG));
                let text = if cell.has_contents() { cell.contents().to_string() } else { " ".into() };
                match runs.last_mut() {
                    Some((s, f, b)) if *f == fg && *b == bg => s.push_str(&text),
                    _ => runs.push((text, fg, bg)),
                }
            }
            lines.push(
                h_flex()
                    .h(px(ROW_H))
                    .font_family("Menlo")
                    .text_size(px(FONT))
                    .whitespace_nowrap()
                    .children(runs.into_iter().map(|(text, fg, bg)| {
                        div()
                            .text_color(gpui_kit::rgb(fg))
                            .when(bg != BG, |d| d.bg(gpui_kit::rgb(bg)))
                            .child(text)
                    }))
                    .into_any_element(),
            );
        }
        v_flex()
            .id("terminal-panel")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|v, ev: &KeyDownEvent, _, cx| v.key_down(ev, cx)))
            .on_scroll_wheel(cx.listener(|v, ev: &ScrollEvent, _, cx| {
                let dy = match ev.delta {
                    ScrollDelta::Pixels(pt) => f32::from(pt.y) / (ROW_H * 2.),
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
            .h(px(ROW_H * ROWS as f32))
            .flex_shrink_0()
            .overflow_hidden()
            .px_3()
            .py_1()
            .bg(gpui_kit::rgb(BG))
            .text_color(gpui_kit::rgb(FG))
            .relative()
            .children(lines)
            .when(cursor_visible, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(12. + f32::from(cursor_col) * 6.6))
                        .top(px(4. + f32::from(cursor_row) * ROW_H))
                        .w(px(7.))
                        .h(px(ROW_H - 2.))
                        .bg(gpui_kit::rgb(FG))
                        .opacity(0.55),
                )
            })
            // the strip's own little header, drawn over the top right
            .child(
                h_flex()
                    .absolute()
                    .top(px(4.))
                    .right(px(8.))
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("terminal-close")
                            .size(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(theme::RADIUS_SM)
                            .cursor_pointer()
                            .hover(|s| s.bg(gpui_kit::rgb(0x3A3A3A)))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(TerminalEvent::Close)))
                            .child(Icon::new(L::X).size(px(12.)).text_color(gpui_kit::rgb(0xAAAAAA))),
                    ),
            )
    }
}

/// What the panel asks of the window that holds it.
#[derive(Clone, Copy, Debug)]
pub enum TerminalEvent {
    Close,
}
impl EventEmitter<TerminalEvent> for TerminalPanel {}
