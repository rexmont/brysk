//! The menu-bar icon, the macOS half of `rf-win::tray`.
//!
//! `NSStatusItem` with a menu: Open, New Window, Settings, Quit. The menu's actions go through
//! a small Objective-C target object, which calls the handler the app registered. Everything
//! here is main-thread AppKit, dispatched from the caller's worker thread.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSBitmapImageRep, NSImage, NSImageScaling, NSMenu, NSMenuDelegate, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength, NSEvent, NSEventMask};
use objc2_foundation::{MainThreadMarker, NSData, NSObject, NSSize, NSString};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEvent {
    Open,
    NewWindow,
    Settings,
    Quit,
    /// A folder of the menu's tree was chosen: open it in Çanta.
    OpenPath(std::path::PathBuf),
}

#[derive(Clone)]
pub struct Labels {
    pub tooltip: String,
    pub open: String,
    pub new_window: String,
    pub settings: String,
    pub quit: String,
    /// The title of the folder tree (the Desktop).
    pub desktop: String,
    /// The item that opens a folder of the tree.
    pub open_folder: String,
}

static HANDLER: Mutex<Option<Box<dyn Fn(TrayEvent) + Send + 'static>>> = Mutex::new(None);
static ITEM: AtomicUsize = AtomicUsize::new(0);
const ICON_WIDTH: u32 = 24;
const ICON_HEIGHT: u32 = 18;

fn mascot_bitmap(backing_scale: u32) -> Option<resvg::tiny_skia::Pixmap> {
    let tree = resvg::usvg::Tree::from_str(include_str!("../assets/menubar-mascot.svg"), &resvg::usvg::Options::default()).ok()?;
    let mut bitmap = resvg::tiny_skia::Pixmap::new(ICON_WIDTH * backing_scale, ICON_HEIGHT * backing_scale)?;
    let (width, height, padding) = (bitmap.width() as f32, bitmap.height() as f32, backing_scale as f32);
    let bounds = tree.root().abs_layer_bounding_box();
    let scale = ((width - 2. * padding) / bounds.width()).min((height - 2. * padding) / bounds.height());
    let x = (width - bounds.width() * scale) / 2. - bounds.x() * scale;
    let y = (height - bounds.height() * scale) / 2. - bounds.y() * scale;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(x, y);
    resvg::render(&tree, transform, &mut bitmap.as_mut());
    Some(bitmap)
}

fn mascot_image() -> Option<Retained<NSImage>> {
    let size = NSSize::new(ICON_WIDTH as f64, ICON_HEIGHT as f64);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    for backing_scale in [1, 2] {
        let png = mascot_bitmap(backing_scale)?.encode_png().ok()?;
        let rep = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &NSData::with_bytes(&png))?;
        rep.setSize(size);
        image.addRepresentation(&rep);
    }
    image.setTemplate(true);
    Some(image)
}

fn fire(event: TrayEvent) {
    let handler = HANDLER.lock().unwrap();
    if let Some(f) = handler.as_ref() {
        f(event);
    }
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class is only made/used on the
    // main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "RFRustyfilesTrayTarget"]
    #[ivars = ()]
    struct TrayTarget;

    unsafe impl NSObjectProtocol for TrayTarget {}

    impl TrayTarget {
        #[unsafe(method(open:))]
        fn open(&self, _sender: &AnyObject) {
            fire(TrayEvent::Open);
        }

        #[unsafe(method(newWindow:))]
        fn new_window(&self, _sender: &AnyObject) {
            fire(TrayEvent::NewWindow);
        }

        #[unsafe(method(settings:))]
        fn settings(&self, _sender: &AnyObject) {
            fire(TrayEvent::Settings);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: &AnyObject) {
            fire(TrayEvent::Quit);
        }

        #[unsafe(method(openPath:))]
        fn open_path(&self, sender: &NSMenuItem) {
            // the item carries its folder as an NSString in representedObject
            let obj: *mut AnyObject = unsafe { msg_send![sender, representedObject] };
            if obj.is_null() {
                return;
            }
            let path = unsafe { &*(obj.cast::<NSString>()) };
            fire(TrayEvent::OpenPath(std::path::PathBuf::from(path.to_string())));
        }

    }
);

impl TrayTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm);
        unsafe { msg_send![this, init] }
    }
}

impl TrayTree {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm);
        unsafe { msg_send![this, init] }
    }
}

use objc2::runtime::NSObjectProtocol;

fn item(title: &str, action: objc2::runtime::Sel, key: &str, target: &TrayTarget, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), Some(action), &NSString::from_str(key)) };
    let _: () = unsafe { msg_send![&*item, setTarget: target] };
    item
}

/// How deep and how wide the menu's folder tree grows: it is built at once, and a folder can
/// hold thousands of entries.
const TREE_DEPTH: usize = 3;
const TREE_BUDGET: usize = 250;

/// The Desktop folder, the tree's root.
fn desktop_dir() -> Option<std::path::PathBuf> {
    crate::known::known_folders().into_iter().find(|(k, _)| *k == crate::known::KnownFolder::Desktop).map(|(_, p)| p)
}

thread_local! {
    /// The addresses of the menus open now, outermost first: the double-click handler looks for the
    /// highlighted item there (a menu stays alive while it is open, so an address is enough).
    static TREE_OPEN: std::cell::RefCell<Vec<usize>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Tells the open menus apart (their delegate): a click with count 2 on a folder row opens that
/// folder in Çanta - a submenu's parent has no action of its own, so the double click is read
/// from the event.
fn install_double_click() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let handler = block2::RcBlock::new(|event: std::ptr::NonNull<NSEvent>| -> *mut NSEvent {
            let ev = unsafe { event.as_ref() };
            if ev.clickCount() == 2 {
                let open: Vec<usize> = TREE_OPEN.with(|t| t.borrow().clone());
                for addr in open.iter().rev() {
                    let menu = unsafe { &*(*addr as *const NSMenu) };
                    for it in menu.itemArray().iter() {
                        if !it.isHighlighted() {
                            continue;
                        }
                        let obj: *mut AnyObject = unsafe { msg_send![&*it, representedObject] };
                        if obj.is_null() {
                            continue;
                        }
                        // a folder row: its double click opens it in Çanta (a parent item's action never fires)
                        let path = unsafe { &*(obj.cast::<NSString>()) }.to_string();
                        fire(TrayEvent::OpenPath(std::path::PathBuf::from(path)));
                        for addr in open.iter().rev() {
                            unsafe { &*(*addr as *const NSMenu) }.cancelTracking();
                        }
                        return std::ptr::null_mut();
                    }
                }
            }
            event.as_ptr()
        });
        unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::LeftMouseDown, &handler) };
        // the monitor is the process's: its block lives as long as it does
        std::mem::forget(handler);
    });
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and the class is only made/used on the
    // main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name = "RFRustyfilesTrayTree"]
    #[ivars = ()]
    struct TrayTree;

    unsafe impl NSObjectProtocol for TrayTree {}

    unsafe impl NSMenuDelegate for TrayTree {
        #[unsafe(method(menuWillOpen:))]
        fn menu_will_open(&self, menu: &NSMenu) {
            TREE_OPEN.with(|t| t.borrow_mut().push(menu as *const NSMenu as usize));
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, menu: &NSMenu) {
            TREE_OPEN.with(|t| {
                let mut t = t.borrow_mut();
                let me = menu as *const NSMenu as usize;
                if let Some(i) = t.iter().rposition(|m| *m == me) {
                    t.remove(i);
                }
            });
        }
    }
);

/// One folder of the tree, with the folders under it.
struct Node {
    name: String,
    path: std::path::PathBuf,
    dirs: Vec<Node>,
}

/// The tree under `dir` as data, read off the main thread: up to `depth` levels, `budget`
/// folders in all, and no longer than the deadline (a folder on a dead network mount must not
/// freeze the window). Symlinks and aliases are not followed.
fn snapshot(dir: &std::path::Path, depth: usize, budget: &mut usize, deadline: std::time::Instant) -> Vec<Node> {
    if depth == 0 || *budget == 0 || std::time::Instant::now() > deadline {
        return Vec::new();
    }
    let mut dirs = read_dirs(dir, std::time::Duration::from_millis(1200));
    dirs.sort_by(|a, b| rf_core::sort::natural_cmp(&a.0, &b.0));
    let mut out = Vec::new();
    for (name, path) in dirs {
        if *budget == 0 || std::time::Instant::now() > deadline {
            break;
        }
        *budget -= 1;
        let kids = snapshot(&path, depth - 1, budget, deadline);
        out.push(Node { name, path, dirs: kids });
    }
    out
}

/// The folders of `dir`, read on a thread of their own so a mount that does not answer costs
/// `timeout` and not the window (the thread is left behind, waiting).
fn read_dirs(dir: &std::path::Path, timeout: std::time::Duration) -> Vec<(String, std::path::PathBuf)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let shown = dir.to_path_buf();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                // file_type() is the entry's own (a link is not followed)
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    out.push((e.file_name().to_string_lossy().into_owned(), e.path()));
                }
            }
        }
        let _ = tx.send(out);
    });
    match rx.recv_timeout(timeout) {
        Ok(list) => list,
        Err(_) => {
            log::warn!("tray tree: {} did not answer in {timeout:?}", shown.display());
            Vec::new()
        }
    }
}

/// Fills `menu` with the snapshot: each folder is a submenu of its own (the folder itself to
/// open, then its folders). Main thread only, and quick: no disk is read here.
fn fill_menu(menu: &NSMenu, nodes: &[Node], open_label: &str, target: &TrayTarget, delegate: &ProtocolObject<dyn NSMenuDelegate>, mtm: MainThreadMarker) {
    for n in nodes {
        let path = NSString::from_str(&n.path.to_string_lossy());
        let sub = NSMenu::new(mtm);
        sub.setTitle(&NSString::from_str(&n.name));
        sub.setDelegate(Some(delegate));
        let open = item(open_label, sel!(openPath:), "", target, mtm);
        let _: () = unsafe { msg_send![&*open, setRepresentedObject: &*path] };
        sub.addItem(&open);
        if !n.dirs.is_empty() {
            sub.addItem(&NSMenuItem::separatorItem(mtm));
            fill_menu(&sub, &n.dirs, open_label, target, delegate, mtm);
        }
        let parent = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(&n.name), None, &NSString::from_str("")) };
        // the row's own folder, read by the double-click handler (a parent item's action never fires)
        let _: () = unsafe { msg_send![&*parent, setRepresentedObject: &*path] };
        parent.setSubmenu(Some(&sub));
        menu.addItem(&parent);
    }
}

/// Shows the menu-bar icon (once).
pub fn show(labels: Labels) {
    dispatch2::DispatchQueue::main().exec_async(move || {
        let Some(mtm) = MainThreadMarker::new() else { return };
        if ITEM.load(Ordering::Relaxed) != 0 {
            return;
        }
        log::info!("tray: creating the menu-bar item");
        // kept for the process: the menu's items point at it weakly, and the folder tree is
        // added later from another thread
        let target: &'static TrayTarget = Box::leak(Box::new(TrayTarget::new(mtm)));
        let menu = NSMenu::new(mtm);
        menu.setTitle(&NSString::from_str(&labels.tooltip));
        menu.addItem(&item(&labels.open, sel!(open:), "", target, mtm));
        menu.addItem(&item(&labels.new_window, sel!(newWindow:), "", target, mtm));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        if !labels.settings.is_empty() {
            menu.addItem(&item(&labels.settings, sel!(settings:), "", &target, mtm));
            menu.addItem(&NSMenuItem::separatorItem(mtm));
        }
        menu.addItem(&item(&labels.quit, sel!(quit:), "q", &target, mtm));

        let bar = NSStatusBar::systemStatusBar();
        let status = bar.statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = status.button(mtm) {
            if let Some(image) = mascot_image() {
                button.setImageScaling(NSImageScaling::ScaleNone);
                button.setImage(Some(&image));
            }
            button.setToolTip(Some(&NSString::from_str(&labels.tooltip)));
        }
        status.setMenu(Some(&menu));
        ITEM.store(Retained::into_raw(status) as usize, Ordering::Relaxed);
        log::info!("tray: menu-bar item shown");
        // The Desktop's folder tree (like the app's own folder tree) is walked on a thread of
        // its own: a folder on a slow or dead mount must not hold the window, and the menu is
        // there at once without it. It is put in when it is ready.
        let desktop = labels.desktop.clone();
        let open_label = labels.open_folder.clone();
        install_double_click();
        std::thread::spawn(move || {
            let Some(root) = desktop_dir() else { return };
            // The first read can come before the system's own permission question was answered (or while
            // iCloud is bringing the folder in): try again for a while, and stop as soon as there is a tree.
            let mut nodes = Vec::new();
            for _ in 0..20 {
                let mut budget = TREE_BUDGET;
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(4);
                nodes = snapshot(&root, TREE_DEPTH, &mut budget, deadline);
                if !nodes.is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(3));
            }
            dispatch2::DispatchQueue::main().exec_async(move || {
                let Some(mtm) = MainThreadMarker::new() else { return };
                let raw = ITEM.load(Ordering::Relaxed);
                if raw == 0 {
                    return;
                }
                // the status item is never freed (hide() lets it go), so the address stays good
                let status = unsafe { &*(raw as *const NSStatusItem) };
                let Some(menu) = status.menu(mtm) else { return };
                // a target of this thread's own (the handler is the process's; the first one is not sent here)
                let target: &'static TrayTarget = Box::leak(Box::new(TrayTarget::new(mtm)));
                let tree_obj: &'static TrayTree = Box::leak(Box::new(TrayTree::new(mtm)));
                let delegate = ProtocolObject::from_ref(tree_obj);
                let tree = NSMenu::new(mtm);
                tree.setTitle(&NSString::from_str(&desktop));
                tree.setDelegate(Some(delegate));
                fill_menu(&tree, &nodes, &open_label, target, delegate, mtm);
                let parent = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(&desktop), None, &NSString::from_str("")) };
                parent.setSubmenu(Some(&tree));
                // after "Open" and "New window" and their separator
                menu.insertItem_atIndex(&parent, 3);
                menu.insertItem_atIndex(&NSMenuItem::separatorItem(mtm), 4);
            });
        });
    });
}

/// Takes the icon away.
pub fn hide() {
    dispatch2::DispatchQueue::main().exec_async(|| {
        let raw = ITEM.swap(0, Ordering::Relaxed);
        if raw == 0 {
            return;
        }
        let Some(mtm) = MainThreadMarker::new() else { return };
        let item = unsafe { Retained::from_raw(raw as *mut objc2_app_kit::NSStatusItem) };
        if let Some(item) = item {
            NSStatusBar::systemStatusBar().removeStatusItem(&item);
            // a tree still being walked on another thread may hold the item's address: it
            // checks the address and lets a small object go rather than risk it
            std::mem::forget(item);
        }
        let _ = mtm;
    });
}

/// The handler for the menu's items (the newest caller wins).
pub fn set_handler(f: impl Fn(TrayEvent) + Send + 'static) {
    *HANDLER.lock().unwrap() = Some(Box::new(f));
}

pub fn notify(_title: &str, _body: &str) {
    // Notifications need UNUserNotificationCenter and the user's permission; later.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn what_the_desktop_tree_has() {
        let root = desktop_dir().expect("a Desktop");
        let started = std::time::Instant::now();
        let mut budget = TREE_BUDGET;
        let nodes = snapshot(&root, TREE_DEPTH, &mut budget, started + std::time::Duration::from_secs(3));
        eprintln!("{} nodes, {} left, {:?}", nodes.len(), budget, started.elapsed());
        for n in &nodes {
            eprintln!("{} ({} children)", n.name, n.dirs.len());
        }
    }

    #[test]
    fn mascot_has_padding_at_standard_and_retina_resolutions() {
        for scale in [1, 2] {
            let bitmap = mascot_bitmap(scale).unwrap();
            let (width, height) = (bitmap.width(), bitmap.height());
            assert_eq!((width, height), (24 * scale, 18 * scale));
            let alpha = |x: u32, y: u32| bitmap.data()[((y * width + x) * 4 + 3) as usize];
            assert!(bitmap.data().chunks_exact(4).any(|p| p[3] > 0));
            for x in 0..width {
                for inset in 0..scale {
                    assert_eq!((alpha(x, inset), alpha(x, height - 1 - inset)), (0, 0));
                }
            }
            for y in 0..height {
                assert_eq!((alpha(0, y), alpha(width - 1, y)), (0, 0));
            }
            let occupied_columns = (0..width).filter(|&x| (0..height).any(|y| alpha(x, y) > 0)).count();
            assert!(occupied_columns >= (20 * scale) as usize, "mascot should fill the wider canvas");
        }
    }

    #[test]
    fn mascot_image_preserves_logical_size_and_both_resolutions() {
        let image = mascot_image().unwrap();
        assert!(image.isTemplate());
        assert_eq!(image.size(), NSSize::new(24., 18.));
        let reps = image.representations();
        assert_eq!(reps.len(), 2);
        assert!(reps.iter().all(|rep| rep.size() == NSSize::new(24., 18.)));
    }
}
