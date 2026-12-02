//! Export an editable document together with its referenced local raster images.
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Write};
use std::path::{Component, Path};
use std::sync::{Arc, Mutex};

use crate::{export, images, markdown, storage};

fn image_urls(text: &str) -> BTreeSet<String> {
    // Comrak resolves reference definitions. The HTML parser also sees inline
    // <img> tags, while examples in code and comments remain inert.
    let html = comrak::markdown_to_html(text, &markdown::comrak_options(markdown::Target::Export));
    let urls = Arc::new(Mutex::new(BTreeSet::new()));
    {
        let captured = urls.clone();
        ammonia::Builder::default()
            .url_relative(ammonia::UrlRelative::PassThrough)
            .attribute_filter(move |tag, attr, url| {
                if tag == "img"
                    && attr == "src"
                    && !url.starts_with("//")
                    && url::Url::parse(url).is_err()
                {
                    captured.lock().unwrap().insert(url.to_owned());
                }
                None
            })
            .clean(&html);
    }
    Arc::try_unwrap(urls).unwrap().into_inner().unwrap()
}

pub fn export_bundle(
    path: &Path,
    text: &str,
    source: Option<&Path>,
    expected: Option<&storage::Version>,
) -> Result<storage::Written, String> {
    if text.len() as u64 > crate::fileio::MAX_FILE_BYTES {
        return Err("The document exceeds the export size limit.".into());
    }
    let stem = source
        .and_then(Path::file_stem)
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled");
    let name = format!("{}.md", stem.replace(['\\', ':'], "-"));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(&name, options).map_err(|e| e.to_string())?;
    zip.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    let mut names = BTreeMap::new();
    let mut remaining = images::DOCUMENT_IMAGE_LIMIT;
    for url in image_urls(text) {
        let source = source.ok_or("Save the document first to include local images.")?;
        let relative = images::relative(&url)
            .ok_or_else(|| format!("Image must be inside the document folder: {url}"))?;
        let entry = relative
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => s.to_str(),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/");
        if entry.eq_ignore_ascii_case(&name) {
            return Err(format!(
                "An image and the Markdown document have the same archive name: {entry}"
            ));
        }
        if let Some(previous) = names.insert(entry.to_lowercase(), entry.clone()) {
            if previous == entry {
                continue;
            }
            return Err(format!(
                "Image names differ only in letter case: {previous} and {entry}"
            ));
        }
        let bytes = images::bundle_image(source, &relative, remaining).map_err(|_| {
            format!("Could not include {url}. Check the path, image format and size.")
        })?;
        remaining -= bytes.len();
        zip.start_file(entry, options).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    let bytes = zip.finish().map_err(|e| e.to_string())?.into_inner();
    export::write_export(path, &bytes, source, expected, export::Format::Bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn bundle_preserves_editable_markdown_and_resolves_only_referenced_local_images() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("my photo.png");
        std::fs::write(&image, b"\x89PNG\r\n\x1a\nphoto").unwrap();
        let md = "![one][id]\n\n[id]: my%20photo.png\n\n<img src='my%20photo.png'>\n\n`![sample](absent.png)`\n\n<!-- <img src='hidden.png'> -->\n\n![web](https://example.com/a.png)";
        let path = dir.path().join("copy.zip");
        let source = dir.path().join("My Note.md");
        export_bundle(&path, md, Some(&source), None).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
        assert_eq!(archive.len(), 2);
        let mut text = String::new();
        archive
            .by_name("My Note.md")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, md);
        assert!(archive.by_name("my photo.png").is_ok());
        let target = dir.path().join("missing.zip");
        assert!(export_bundle(&target, "![x](missing.png)", Some(&source), None).is_err());
        assert!(!target.exists());
    }
}
