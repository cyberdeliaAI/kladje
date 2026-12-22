use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use tauri::{Emitter, State, WebviewWindow};

#[derive(Default)]
pub(crate) struct Watches(Mutex<HashMap<String, RecommendedWatcher>>);

impl Watches {
    pub fn remove(&self, label: &str) {
        if let Ok(mut watches) = self.0.lock() {
            watches.remove(label);
        }
    }
}

/// Watch the parent so an atomic replacement or delete/recreate keeps working.
/// The normal conflict check still owns every reload and overwrite decision.
#[tauri::command(async)]
pub(crate) fn watch_document(
    window: WebviewWindow,
    docs: crate::Windows<'_>,
    watches: State<'_, Watches>,
    path: Option<String>,
) -> Result<bool, String> {
    let mut active = watches
        .0
        .lock()
        .map_err(|_| "Could not access file watches.")?;
    let path = path.as_deref().map(Path::new);
    if crate::lock(&docs)?.get(window.label())?.source_path() != path {
        return Ok(false);
    }
    active.remove(window.label());
    let Some(path) = path else {
        return Ok(false);
    };
    let receiver = window.clone();
    let watcher = watch_path(path, move || {
        let _ = receiver.emit_to(receiver.label(), "document-disk-event", ());
    })?;
    active.insert(window.label().to_owned(), watcher);
    Ok(true)
}

fn watch_path(
    path: &Path,
    changed: impl Fn() + Send + 'static,
) -> Result<RecommendedWatcher, String> {
    let name = path.file_name().ok_or("File has no name.")?;
    let parent = path.parent().ok_or("File has no parent directory.")?;
    // Events carry the resolved path. Follow the entry as it was opened and,
    // when it is a link, also the file behind it.
    let mut targets = vec![parent.canonicalize().map_err(|e| e.to_string())?.join(name)];
    if let Ok(real) = kladje::storage::target(path) {
        if real != targets[0] {
            targets.push(real);
        }
    }
    let mut folders: Vec<_> = targets
        .iter()
        .filter_map(|target| target.parent().map(Path::to_owned))
        .collect();
    folders.dedup();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        let relevant = match result {
            Ok(event) => {
                !matches!(event.kind, EventKind::Access(_))
                    && (event.need_rescan()
                        || event.paths.iter().any(|entry| targets.contains(entry)))
            }
            Err(_) => true,
        };
        if relevant {
            changed();
        }
    })
    .map_err(|e| e.to_string())?;
    for folder in folders {
        watcher
            .watch(&folder, RecursiveMode::NonRecursive)
            .map_err(|e| e.to_string())?;
    }
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::mpsc, time::Duration};

    #[test]
    fn observes_replacement_and_subsequent_edits() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().canonicalize().unwrap();
        let target = parent.join("note.md");
        fs::write(&target, "first").unwrap();
        let (send, receive) = mpsc::channel();
        let _watcher = watch_path(&target, move || {
            let _ = send.send(());
        })
        .unwrap();
        let mut replacement = tempfile::NamedTempFile::new_in(&parent).unwrap();
        std::io::Write::write_all(&mut replacement, b"second").unwrap();
        replacement.persist(&target).unwrap();
        receive
            .recv_timeout(Duration::from_secs(8))
            .expect("replacement event");
        for _ in receive.try_iter() {}
        fs::write(target, "third").unwrap();
        receive
            .recv_timeout(Duration::from_secs(8))
            .expect("change after replacement");
    }

    /// The system reports canonical paths, so a document opened through a link
    /// must be matched by where it really is.
    #[cfg(unix)]
    #[test]
    fn observes_changes_to_a_document_opened_through_a_link() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().canonicalize().unwrap().join("real");
        fs::create_dir(&real).unwrap();
        let note = real.join("note.md");
        let elsewhere = tempfile::tempdir().unwrap();
        let folder = elsewhere.path().join("folder");
        let file = elsewhere.path().join("linked.md");
        symlink(&real, &folder).unwrap();
        symlink(&note, &file).unwrap();
        for opened in [folder.join("note.md"), file] {
            fs::write(&note, "first").unwrap();
            let (send, receive) = mpsc::channel();
            let _watcher = watch_path(&opened, move || {
                let _ = send.send(());
            })
            .unwrap();
            // Events of the write above may still arrive. Wait them out.
            while receive.recv_timeout(Duration::from_secs(1)).is_ok() {}
            fs::write(&note, "second").unwrap();
            receive
                .recv_timeout(Duration::from_secs(8))
                .unwrap_or_else(|_| panic!("no event for {}", opened.display()));
        }
    }
}
