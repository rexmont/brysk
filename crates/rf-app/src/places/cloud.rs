use std::path::{Path, PathBuf};

/// File Provider exposes one directory per account. Only inspect the roots,
/// never enumerate the files inside a provider.
pub(super) fn providers(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || !entry.path().is_dir() {
            continue;
        }
        let (provider, account) = name.split_once('-').unwrap_or((&name, ""));
        let label = match provider {
            "GoogleDrive" => "Google Drive",
            "OneDrive" | "Dropbox" => provider,
            _ => {
                folders.push((name.into_owned(), entry.path()));
                continue;
            }
        };
        let title = if account.is_empty() { label.to_owned() } else { format!("{label} ({account})") };
        folders.push((title, entry.path()));
    }
    folders.sort();
    folders
}

pub(super) fn same_folder(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    a == b || matches!((a.metadata(), b.metadata()), (Ok(x), Ok(y)) if (x.dev(), x.ino()) == (y.dev(), y.ino()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn discovers_accounts_and_ignores_hidden_entries_and_files() {
        let root = std::env::temp_dir().join(format!("brysk-cloud-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        assert!(providers(&root.join("missing")).is_empty());
        for name in ["OneDrive-Team-B", "GoogleDrive-personal", "OneDrive-A", "Dropbox", ".hidden", "Other-Cloud"] {
            fs::create_dir(root.join(name)).unwrap();
        }
        fs::write(root.join("file"), []).unwrap();
        fs::create_dir(root.join("Dropbox/nested")).unwrap();
        let entries = providers(&root);
        let names: Vec<_> = entries.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(names, ["Dropbox", "Google Drive (personal)", "OneDrive (A)", "OneDrive (Team-B)", "Other-Cloud"]);
        assert_eq!(entries[3].1, root.join("OneDrive-Team-B"));
        assert!(!same_folder(&entries[2].1, &entries[3].1));
        let alias = root.join("alias");
        std::os::unix::fs::symlink(&entries[0].1, &alias).unwrap();
        assert!(same_folder(&alias, &entries[0].1));
        fs::remove_dir_all(root).unwrap();
    }
}
