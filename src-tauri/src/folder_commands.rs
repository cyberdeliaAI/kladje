use crate::{lock, Windows};
use kladje::folders::{contents, Listing};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::WebviewWindow;
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub struct Folders {
    chosen: Option<PathBuf>,
    generation: u64,
    active: Option<Arc<()>>,
}

// Only the native picker can grant a root other than the document's parent.
#[tauri::command(async)]
pub fn choose_folder(
    window: WebviewWindow,
    docs: Windows<'_>,
    reset: bool,
) -> Result<bool, String> {
    let folder = if reset {
        None
    } else {
        let Some(folder) = window
            .dialog()
            .file()
            .set_parent(&window)
            .set_title("Open Folder")
            .blocking_pick_folder()
        else {
            return Ok(false);
        };
        Some(folder.into_path().map_err(|e| e.to_string())?)
    };
    let mut docs = lock(&docs)?;
    let browser = &mut docs.get(window.label())?.folders;
    browser.chosen = folder;
    browser.active = None;
    Ok(true)
}

#[tauri::command]
pub fn cancel_folder_search(
    window: WebviewWindow,
    docs: Windows<'_>,
    request: u64,
) -> Result<(), String> {
    let mut docs = lock(&docs)?;
    let browser = &mut docs.get(window.label())?.folders;
    if request >= browser.generation {
        browser.generation = request;
        browser.active = None;
    }
    Ok(())
}

#[tauri::command]
pub async fn folder_contents(
    window: WebviewWindow,
    docs: Windows<'_>,
    children: Vec<String>,
    query: String,
    request: Option<u64>,
) -> Result<Listing, String> {
    let (root, token) = {
        let mut docs = lock(&docs)?;
        let doc = docs.get(window.label())?;
        let parent = doc.source_path().and_then(Path::parent).map(Path::to_owned);
        let browser = &mut doc.folders;
        if let Some(request) = request {
            if request <= browser.generation {
                return Ok(Listing::default());
            }
            browser.generation = request;
            let token = Arc::new(());
            let weak = Arc::downgrade(&token);
            browser.active = Some(token);
            (browser.chosen.clone().or(parent), Some(weak))
        } else {
            // Quick Open only needs immediate siblings, independent of sidebar navigation.
            if !children.is_empty() || !query.is_empty() {
                return Err("Invalid Quick Open request.".into());
            }
            (parent.or_else(|| browser.chosen.clone()), None)
        }
    };
    let Some(root) = root else {
        return Ok(Listing::default());
    };
    // Closing the window or changing the query drops the strong reference.
    tauri::async_runtime::spawn_blocking(move || {
        contents(&root, &children, &query, || {
            token.as_ref().is_some_and(|t| t.strong_count() == 0)
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
