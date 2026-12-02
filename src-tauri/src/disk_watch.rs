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
    let parent = path.parent().ok_or("File has no parent directory.")?;
    let target = path.to_owned();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        let relevant = match result {
            Ok(event) => {
                !matches!(event.kind, EventKind::Access(_))
                    && (event.need_rescan() || event.paths.iter().any(|entry| entry == &target))
            }
            Err(_) => true,
        };
        if relevant {
            changed();
        }
    })
    .map_err(|e| e.to_string())?;
    watcher
        .watch(parent, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;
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
}
