//! Earlier versions of saved documents. After a save, the saved text is kept
//! in Kladje's own data folder, never beside the document. Versions thin out
//! with age: one per five minutes today, one per day for a month, one per week
//! after that, and none after 90 days. Each document keeps at most 100
//! versions and 20 MiB.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

const MINUTE: u64 = 60 * 1000;
const DAY: u64 = 24 * 60 * MINUTE;
/// Saves closer together than this replace the latest version.
const INTERVAL: u64 = 5 * MINUTE;
const MAX_VERSIONS: usize = 100;
const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// Larger documents are not kept as versions.
pub const MAX_VERSION_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Version {
    /// Milliseconds since the Unix epoch, also the version's name.
    pub time: u64,
    pub bytes: u64,
}

pub struct Store {
    root: PathBuf,
}

/// The folder of a document's versions: a digest of its path, so file names
/// never appear in Kladje's data folder.
fn key(document: &Path) -> String {
    let digest = Sha256::digest(document.to_string_lossy().as_bytes());
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn folder(&self, document: &Path) -> PathBuf {
        self.root.join(key(document))
    }

    /// Versions of `document`, newest first.
    pub fn list(&self, document: &Path) -> Result<Vec<Version>, String> {
        let Ok(entries) = std::fs::read_dir(self.folder(document)) else {
            return Ok(Vec::new());
        };
        let mut versions: Vec<Version> = entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let time = name.strip_suffix(".md")?.parse().ok()?;
                Some(Version {
                    time,
                    bytes: entry.metadata().ok()?.len(),
                })
            })
            .collect();
        versions.sort_by_key(|v| std::cmp::Reverse(v.time));
        Ok(versions)
    }

    pub fn read(&self, document: &Path, time: u64) -> Result<String, String> {
        let path = self.folder(document).join(format!("{time}.md"));
        let bytes = std::fs::read(path).map_err(|_| "This version is no longer available.")?;
        String::from_utf8(bytes).map_err(|_| "This version could not be read.".into())
    }

    /// Keeps `text`, saved at `now`, as the newest version of `document`.
    pub fn record(&self, document: &Path, text: &str, now: u64) -> Result<(), String> {
        if text.len() > MAX_VERSION_BYTES {
            return Ok(());
        }
        let folder = self.folder(document);
        let versions = self.list(document)?;
        if let Some(latest) = versions.first() {
            if self.read(document, latest.time).ok().as_deref() == Some(text) {
                return Ok(());
            }
            // Autosave writes often; a burst of saves keeps only its last text.
            if now.saturating_sub(latest.time) < INTERVAL && latest.time <= now {
                let _ = std::fs::remove_file(folder.join(format!("{}.md", latest.time)));
            }
        }
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let mut file = tempfile::NamedTempFile::new_in(&folder).map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        file.persist(folder.join(format!("{now}.md")))
            .map_err(|e| e.to_string())?;
        self.thin(document, now)
    }

    /// Applies the age rules and the limits of the module description.
    fn thin(&self, document: &Path, now: u64) -> Result<(), String> {
        let folder = self.folder(document);
        let mut kept: Vec<Version> = Vec::new();
        let mut buckets = std::collections::HashSet::new();
        for version in self.list(document)? {
            let age = now.saturating_sub(version.time);
            let bucket = if age < DAY {
                Some((0, version.time / INTERVAL))
            } else if age < 30 * DAY {
                Some((1, version.time / DAY))
            } else if age < 90 * DAY {
                Some((2, version.time / (7 * DAY)))
            } else {
                None
            };
            // Newest first, so the first version in each period is its last.
            let keep = bucket.is_some_and(|b| buckets.insert(b));
            if keep {
                kept.push(version);
            } else {
                let _ = std::fs::remove_file(folder.join(format!("{}.md", version.time)));
            }
        }
        let mut total = 0;
        for (index, version) in kept.iter().enumerate() {
            total += version.bytes;
            if index > 0 && (index >= MAX_VERSIONS || total > MAX_BYTES) {
                let _ = std::fs::remove_file(folder.join(format!("{}.md", version.time)));
            }
        }
        Ok(())
    }

    /// A document moved: its versions move with it.
    pub fn moved(&self, from: &Path, to: &Path) -> Result<(), String> {
        let (old, new) = (self.folder(from), self.folder(to));
        if !old.exists() || old == new {
            return Ok(());
        }
        if new.exists() {
            std::fs::remove_dir_all(&new).map_err(|e| e.to_string())?;
        }
        std::fs::rename(old, new).map_err(|e| e.to_string())
    }

    /// Removes the versions of every document.
    pub fn clear(&self) -> Result<(), String> {
        match std::fs::remove_dir_all(&self.root) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(store: &Store, doc: &Path) -> Vec<u64> {
        store
            .list(doc)
            .unwrap()
            .into_iter()
            .map(|v| v.time)
            .collect()
    }

    #[test]
    fn saves_become_versions_without_repeats_or_bursts() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("versions"));
        let doc = Path::new("/notes/tide.md");
        let start = 1_800_000_000_000;
        store.record(doc, "one", start).unwrap();
        store.record(doc, "one", start + 10 * MINUTE).unwrap();
        assert_eq!(
            times(&store, doc),
            [start],
            "the same text is not kept twice"
        );
        store.record(doc, "two", start + 10 * MINUTE).unwrap();
        store.record(doc, "three", start + 11 * MINUTE).unwrap();
        assert_eq!(
            times(&store, doc),
            [start + 11 * MINUTE, start],
            "a burst keeps its last save"
        );
        assert_eq!(store.read(doc, start + 11 * MINUTE).unwrap(), "three");
        assert_eq!(store.read(doc, start).unwrap(), "one");
        assert!(store.read(doc, 5).is_err());
        // Nothing of the path is visible in the data folder.
        let names: Vec<String> = std::fs::read_dir(dir.path().join("versions"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().all(|n| !n.contains("tide") && n.len() == 32));
    }

    #[test]
    fn older_versions_thin_out_and_expire() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let doc = Path::new("/notes/tide.md");
        let now = 1_800_000_000_000;
        // Two a day for forty days, then today's save.
        for day in (1..=40).rev() {
            for hour in [9, 17] {
                let time = now - day * DAY + hour * 60 * MINUTE;
                std::fs::create_dir_all(store.folder(doc)).unwrap();
                std::fs::write(
                    store.folder(doc).join(format!("{time}.md")),
                    format!("{day}-{hour}"),
                )
                .unwrap();
            }
        }
        store.record(doc, "today", now).unwrap();
        let kept = times(&store, doc);
        assert_eq!(kept[0], now);
        // One per day within the month, one per week after it.
        let month: Vec<_> = kept
            .iter()
            .filter(|t| now - **t >= DAY && now - **t < 30 * DAY)
            .collect();
        let days: std::collections::HashSet<_> = month.iter().map(|t| **t / DAY).collect();
        assert_eq!(days.len(), month.len(), "one version per day");
        assert!(month.len() >= 25, "{}", month.len());
        let older: Vec<_> = kept.iter().filter(|t| now - **t >= 30 * DAY).collect();
        assert!(older.len() <= 3, "{}", older.len());
        // A version past 90 days goes.
        let ancient = now - 100 * DAY;
        std::fs::write(store.folder(doc).join(format!("{ancient}.md")), "old").unwrap();
        store.record(doc, "later", now + DAY).unwrap();
        assert!(!times(&store, doc).contains(&ancient));
    }

    #[test]
    fn versions_follow_a_move_and_can_be_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("versions"));
        let (from, to) = (Path::new("/notes/a.md"), Path::new("/archive/b.md"));
        store.record(from, "text", 1_000_000).unwrap();
        store.moved(from, to).unwrap();
        assert!(store.list(from).unwrap().is_empty());
        assert_eq!(store.read(to, 1_000_000).unwrap(), "text");
        store.moved(Path::new("/nowhere.md"), to).unwrap();
        store.clear().unwrap();
        assert!(store.list(to).unwrap().is_empty());
        store.clear().unwrap();
    }

    #[test]
    fn large_documents_are_not_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf());
        let doc = Path::new("/big.md");
        store
            .record(doc, &"x".repeat(MAX_VERSION_BYTES + 1), 1)
            .unwrap();
        assert!(store.list(doc).unwrap().is_empty());
    }
}
