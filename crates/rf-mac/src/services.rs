//! macOS Services: the context-menu actions other apps register with the system (Fileee's
//! "Convert with Filee", for one). Finder shows them in its Services menu; Çanta lists the
//! ones the user enabled for context menus and runs them on the selection.

use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardWriting, NSPerformService};
use objc2_foundation::{NSArray, NSString, NSURL};

/// The service titles enabled for context menus, in the order pbs lists them. pbs keeps them
/// in `~/Library/Preferences/pbs.plist` under `NSServicesStatus`, one entry per service named
/// `"<bundle id> - <menu title> - <message>"`; this is the same list the system Services menu
/// is built from.
pub fn items() -> Vec<String> {
    let Ok(home) = std::env::var("HOME") else { return Vec::new() };
    let path = std::path::PathBuf::from(home).join("Library/Preferences/pbs.plist");
    let Ok(value) = plist::Value::from_file(&path) else { return Vec::new() };
    let Some(status) = value.as_dictionary().and_then(|d| d.get("NSServicesStatus")).and_then(|v| v.as_dictionary()) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for (key, entry) in status {
        let enabled = entry
            .as_dictionary()
            .and_then(|d| d.get("enabled_context_menu"))
            .and_then(|b| b.as_boolean())
            .unwrap_or(false);
        if !enabled {
            continue;
        }
        let parts: Vec<&str> = key.split(" - ").collect();
        let Some(title) = parts.get(1).map(|t| t.trim()).filter(|t| !t.is_empty()) else { continue };
        if !out.iter().any(|t| t == title) {
            out.push(title.to_string());
        }
    }
    out
}

/// Runs the service `title` on `paths`: its pasteboard holds them as file URLs.
pub fn perform(title: &str, paths: &[PathBuf]) -> anyhow::Result<()> {
    let pb = NSPasteboard::pasteboardWithName(&NSString::from_str("com.pishguy.chanta.services"));
    pb.clearContents();
    let urls: Vec<Retained<NSURL>> =
        paths.iter().map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy()))).collect();
    let objects: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> =
        urls.iter().map(|u| ProtocolObject::from_retained(u.clone())).collect();
    let arr = NSArray::from_retained_slice(&objects);
    anyhow::ensure!(pb.writeObjects(&arr), "the service pasteboard could not be written");
    anyhow::ensure!(NSPerformService(&NSString::from_str(title), Some(&pb)), "the service could not run: {title}");
    Ok(())
}
