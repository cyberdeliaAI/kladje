//! On-demand, read-only navigation. No index, background watcher or writes.
use crate::{fileio, images};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_VISITS: usize = 20_000;
const MAX_ENTRIES: usize = 2_000;
const MAX_MATCHES: usize = 500;
const MAX_DEPTH: usize = 32;
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const TOTAL_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Default, Serialize)]
pub struct Listing {
    folder: Option<PathBuf>,
    entries: Vec<Entry>,
    skipped: usize,
    truncated: bool,
}

#[derive(Serialize)]
struct Entry {
    name: String,
    path: PathBuf,
    directory: bool,
    #[serde(rename = "onlineOnly")]
    online_only: bool,
    line: Option<usize>,
    excerpt: Option<String>,
}

fn ordinary(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
        };
        if meta.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0 {
            return false;
        }
    }
    // Finder hides flagged items such as ~/Library.
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        if meta.st_flags() & libc::UF_HIDDEN != 0 {
            return false;
        }
    }
    // On Windows this covers symlinks and junctions. Other reparse points,
    // such as OneDrive's cloud files and folders, are ordinary entries.
    !meta.is_symlink()
}

// The webview may send child names, never an arbitrary root or a parent path.
fn child(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let path = Path::new(name);
    if name.starts_with('.')
        || !matches!(path.components().next(), Some(Component::Normal(n)) if n == name)
    {
        return Err("Invalid subfolder.".into());
    }
    let next = folder.join(name);
    if !next
        .symlink_metadata()
        .is_ok_and(|m| m.is_dir() && ordinary(&m))
    {
        return Err("Folder unavailable. Refresh the list or choose a folder.".into());
    }
    Ok(next)
}

enum Loaded {
    Text(String),
    Skipped,
    // The file no longer fits the total budget. The search stops there.
    OverBudget,
}

fn read_text(root: &Path, relative: &Path, budget: &mut u64) -> Loaded {
    // Use the same component-by-component no-follow open as local images.
    let Ok(file) = images::open_relative(root, relative) else {
        return Loaded::Skipped;
    };
    let Ok(meta) = file.metadata() else {
        return Loaded::Skipped;
    };
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Loaded::Skipped;
    }
    if meta.len() > *budget {
        return Loaded::OverBudget;
    }
    let limit = MAX_BYTES.min(*budget);
    let mut bytes = Vec::new();
    if file.take(limit + 1).read_to_end(&mut bytes).is_err() {
        return Loaded::Skipped;
    }
    *budget = budget.saturating_sub(bytes.len() as u64);
    if bytes.len() as u64 > limit {
        // The file grew while it was read.
        return if limit < MAX_BYTES {
            Loaded::OverBudget
        } else {
            Loaded::Skipped
        };
    }
    match fileio::decode(bytes) {
        Ok(decoded) => Loaded::Text(decoded.text),
        Err(_) => Loaded::Skipped,
    }
}

fn excerpt(line: &str, folded: &str, offset: usize) -> String {
    // Byte offsets in lowercased Unicode text may differ from the original.
    let skip = folded[..offset].chars().count().saturating_sub(22);
    let mut chars = line.chars().skip(skip);
    let mut snippet = if skip > 0 {
        "…".to_owned()
    } else {
        String::new()
    };
    snippet.extend(chars.by_ref().take(120));
    if chars.next().is_some() {
        snippet.push('…');
    }
    snippet
}

pub fn contents(
    root: &Path,
    children: &[String],
    query: &str,
    cancelled: impl Fn() -> bool,
) -> Result<Listing, String> {
    scan(
        root,
        children,
        query,
        cancelled,
        TOTAL_BYTES,
        fileio::online_only,
    )
}

fn scan(
    root: &Path,
    children: &[String],
    query: &str,
    cancelled: impl Fn() -> bool,
    mut budget: u64,
    online_only: impl Fn(&fs::Metadata) -> bool,
) -> Result<Listing, String> {
    if query.len() > 1024 || children.len() > MAX_DEPTH {
        return Err("Choose a shorter search or a more specific folder.".into());
    }
    let folder = children
        .iter()
        .try_fold(root.to_owned(), |base, name| child(&base, name))?;
    let needle = query.trim().to_lowercase();
    let searching = !needle.is_empty();
    let mut list = Listing {
        folder: Some(folder.clone()),
        ..Default::default()
    };
    if searching {
        let meta = folder
            .metadata()
            .map_err(|e| format!("Could not inspect this folder. {e}"))?;
        if online_only(&meta) {
            list.skipped += 1;
            return Ok(list);
        }
    }
    let mut queue = std::collections::VecDeque::from([PathBuf::new()]);
    let mut visits = 0;
    'scan: while let Some(dir) = queue.pop_front() {
        if cancelled() {
            return Ok(Listing::default());
        }
        let current = folder.join(&dir);
        if !dir.as_os_str().is_empty()
            && !current
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir() && ordinary(&m) && !online_only(&m))
        {
            list.skipped += 1;
            continue;
        }
        let iter = match fs::read_dir(current) {
            Ok(iter) => iter,
            Err(e) if dir.as_os_str().is_empty() => {
                return Err(format!("Could not read this folder. {e}"))
            }
            Err(_) => {
                list.skipped += 1;
                continue;
            }
        };
        for item in iter {
            if cancelled() {
                return Ok(Listing::default());
            }
            visits += 1;
            if visits > MAX_VISITS || budget == 0 {
                list.truncated = true;
                break 'scan;
            }
            let Ok(item) = item else {
                list.skipped += 1;
                continue;
            };
            let Ok(name) = item.file_name().into_string() else {
                list.skipped += 1;
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let relative = dir.join(&name);
            let Ok(kind) = item.file_type() else {
                list.skipped += 1;
                continue;
            };
            if !kind.is_dir() && (!kind.is_file() || !fileio::document_extension(&relative)) {
                continue;
            }
            let Ok(meta) = item.metadata() else {
                list.skipped += 1;
                continue;
            };
            if !ordinary(&meta) {
                continue;
            }
            if !searching {
                if list.entries.len() >= MAX_ENTRIES {
                    list.truncated = true;
                    break 'scan;
                }
                list.entries.push(Entry {
                    name,
                    path: item.path(),
                    directory: kind.is_dir(),
                    online_only: online_only(&meta),
                    line: None,
                    excerpt: None,
                });
                continue;
            }
            // Enumerating a virtual subfolder can also trigger a download.
            if online_only(&meta) {
                list.skipped += 1;
                continue;
            }
            if kind.is_dir() {
                if matches!(
                    name.as_str(),
                    "node_modules" | "target" | "vendor" | "dist" | "build"
                ) {
                    continue;
                }
                if relative.components().count() > MAX_DEPTH {
                    list.truncated = true;
                    continue;
                }
                queue.push_back(relative);
                continue;
            }
            let text = match read_text(
                root,
                item.path()
                    .strip_prefix(root)
                    .map_err(|_| "Invalid folder entry.")?,
                &mut budget,
            ) {
                Loaded::Text(text) => text,
                Loaded::Skipped => {
                    list.skipped += 1;
                    continue;
                }
                Loaded::OverBudget => {
                    list.truncated = true;
                    break 'scan;
                }
            };
            for (index, line) in text.replace("\r\n", "\n").split(['\r', '\n']).enumerate() {
                if index % 256 == 0 && cancelled() {
                    return Ok(Listing::default());
                }
                let line = line.trim();
                let folded = line.to_lowercase();
                if let Some(offset) = folded.find(&needle) {
                    if list.entries.len() >= MAX_MATCHES {
                        list.truncated = true;
                        break 'scan;
                    }
                    list.entries.push(Entry {
                        name: relative.to_string_lossy().into_owned(),
                        path: item.path(),
                        directory: false,
                        online_only: false,
                        line: Some(index + 1),
                        excerpt: Some(excerpt(line, &folded, offset)),
                    });
                }
            }
        }
    }
    list.entries
        .sort_by_cached_key(|e| (!e.directory, e.name.to_lowercase(), e.line));
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn list_one_level_and_search_saved_notes_recursively() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["Drafts", ".private", "node_modules"] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("A.MD"), "first\r\nCafé café\rCafé").unwrap();
        }
        fs::write(root.join("memo.txt"), b"\xff\xfeC\0a\0f\0\xe9\0").unwrap();
        for other in ["plain", "other.js", ".env.md"] {
            fs::write(root.join(other), "café").unwrap();
        }
        let list = contents(root, &[], "", || false).unwrap();
        assert_eq!(
            list.entries.iter().map(|e| &*e.name).collect::<Vec<_>>(),
            ["Drafts", "node_modules", "memo.txt"]
        );
        let list = contents(root, &[], "CAFÉ", || false).unwrap();
        assert_eq!(
            list.entries
                .iter()
                .map(|e| e.line.unwrap())
                .collect::<Vec<_>>(),
            [2, 3, 1]
        );
        assert_eq!(list.entries[0].excerpt.as_deref(), Some("Café café"));
        let list = contents(root, &["Drafts".into()], "café", || false).unwrap();
        assert_eq!(list.entries[0].name, "A.MD");
        assert_eq!(list.entries.len(), 2);
    }

    #[test]
    fn search_is_bounded_cancellable_and_ignores_binary_files() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("binary.md"), b"\0needle").unwrap();
        fs::File::create(root.join("large.md"))
            .unwrap()
            .set_len(MAX_BYTES + 1)
            .unwrap();
        assert_eq!(contents(root, &[], "needle", || false).unwrap().skipped, 2);
        fs::write(root.join("notes.md"), "needle\n".repeat(MAX_MATCHES + 1)).unwrap();
        assert!(contents(root, &[], "needle", || true)
            .unwrap()
            .entries
            .is_empty());
        let list = contents(root, &[], "needle", || false).unwrap();
        assert_eq!(list.entries.len(), MAX_MATCHES);
        assert!(list.truncated);
    }

    // The stand-ins are recognized by their inode, which std does not offer on
    // Windows. The attributes that mark a placeholder there are tested in fileio.rs.
    #[cfg(unix)]
    #[test]
    fn cloud_placeholders_are_listed_but_not_searched_or_descended_into() {
        use std::os::unix::fs::MetadataExt;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir(root.join("Cloud")).unwrap();
        fs::write(root.join("Cloud/inside.md"), "needle").unwrap();
        fs::write(root.join("remote.md"), "needle").unwrap();
        fs::write(root.join("local.md"), "local needle").unwrap();

        // Treat two specific entries as placeholders without a cloud account.
        let placeholders =
            ["Cloud", "remote.md"].map(|name| root.join(name).metadata().unwrap().ino());
        let scan_folder = |query: &str| {
            let placeholder = |meta: &fs::Metadata| placeholders.contains(&meta.ino());
            scan(root, &[], query, || false, TOTAL_BYTES, placeholder).unwrap()
        };
        let list = scan_folder("");
        let flags: Vec<_> = list
            .entries
            .iter()
            .map(|e| (e.name.as_str(), e.online_only))
            .collect();
        assert_eq!(
            flags,
            [("Cloud", true), ("local.md", false), ("remote.md", true)]
        );
        assert_eq!(list.skipped, 0);
        let found = scan_folder("needle");
        assert_eq!(found.skipped, 2);
        assert_eq!(found.entries.len(), 1);
        assert_eq!(found.entries[0].name, "local.md");
    }

    #[test]
    fn running_out_of_the_total_budget_reports_limit_reached() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for name in ["a.md", "b.md", "c.md"] {
            fs::write(root.join(name), "needle 123").unwrap();
        }
        let list = scan(root, &[], "needle", || false, 25, fileio::online_only).unwrap();
        assert_eq!(list.entries.len(), 2);
        assert_eq!(list.skipped, 0);
        assert!(list.truncated);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn folders_that_finder_hides_are_skipped() {
        use std::os::unix::ffi::OsStrExt;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for dir in ["Library", "Notes"] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("plan.md"), "needle").unwrap();
        }
        let hidden = std::ffi::CString::new(root.join("Library").as_os_str().as_bytes()).unwrap();
        assert_eq!(
            unsafe { libc::chflags(hidden.as_ptr(), libc::UF_HIDDEN) },
            0
        );
        let names = |list: Listing| list.entries.into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(names(contents(root, &[], "", || false).unwrap()), ["Notes"]);
        assert_eq!(
            names(contents(root, &[], "needle", || false).unwrap()),
            ["Notes/plan.md"]
        );
        assert!(contents(root, &["Library".into()], "", || false).is_err());
    }

    #[test]
    fn cannot_navigate_through_parent_or_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("notes");
        fs::create_dir(&root).unwrap();
        for invalid in ["..", ".", ".private", "/tmp", "dir/other"] {
            assert!(contents(&root, &[invalid.into()], "", || false).is_err());
        }
        fs::write(tmp.path().join("secret.md"), "needle").unwrap();
        crate::symlink::to_folder(tmp.path(), root.join("alias")).unwrap();
        crate::symlink::to_file(tmp.path().join("secret.md"), root.join("alias.md")).unwrap();
        assert!(contents(&root, &["alias".into()], "", || false).is_err());
        for query in ["", "needle"] {
            assert!(contents(&root, &[], query, || false)
                .unwrap()
                .entries
                .is_empty());
        }
    }
}
