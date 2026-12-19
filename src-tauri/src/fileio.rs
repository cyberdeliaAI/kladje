//! Document input, reversible decoding and explicit output formats.
use crate::storage::{self, Version, Written};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Latin1,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Eol {
    Lf,
    Crlf,
    Cr,
    Mixed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TextFormat {
    pub encoding: Encoding,
    pub eol: Eol,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    separators: String,
}

pub struct Decoded {
    pub text: String,
    pub format: TextFormat,
}

#[derive(Serialize)]
pub struct Opened {
    path: PathBuf,
    pub content: String,
    format: TextFormat,
    pub version: Version,
}

// Only automatic reads use this check. Opening a document explicitly may
// ask the system's cloud provider to retrieve it.
pub(crate) fn online_only(meta: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        dataless(meta.st_flags())
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        requires_recall(meta.file_attributes())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = meta;
        false
    }
}

#[cfg(target_os = "macos")]
fn dataless(flags: u32) -> bool {
    // Darwin <sys/stat.h>, see Apple TN3150. The libc crate omits this flag.
    const SF_DATALESS: u32 = 0x4000_0000;
    flags & SF_DATALESS != 0
}

#[cfg(windows)]
fn requires_recall(attributes: u32) -> bool {
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    };
    attributes
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
            | FILE_ATTRIBUTE_RECALL_ON_OPEN)
        != 0
}

pub(crate) fn document_extension(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ["md", "markdown", "mdown", "mkd", "mdx", "txt"]
            .iter()
            .any(|candidate| ext.eq_ignore_ascii_case(candidate))
    })
}

pub fn markdown_path(path: &Path) -> Result<(), String> {
    // An explicitly opened document can also have no extension.
    if path.extension().is_none_or(|ext| ext.is_empty()) || document_extension(path) {
        Ok(())
    } else {
        Err(format!("“{}” is not a supported text document. Open Markdown or plain text, or import HTML and Word files.", storage::document_name(path)))
    }
}

fn open_bounded(path: &Path, limit: u64) -> Result<Opened, String> {
    markdown_path(path)?;
    let (bytes, version) = storage::read_bounded(path, limit)?;
    markdown_path(version.target())?;
    let decoded = decode(bytes)?;
    Ok(Opened {
        path: path.to_owned(),
        content: decoded.text,
        format: decoded.format,
        version,
    })
}

pub fn open_document(path: &Path) -> Result<Opened, String> {
    open_bounded(path, MAX_FILE_BYTES)
}

pub fn comparison_text(path: &Path) -> Result<String, String> {
    open_bounded(path, 512 * 1024).map(|file| file.content)
}

pub(crate) struct DocumentExcerpt {
    pub markdown: String,
    pub truncated: bool,
}

/// None means the document is online only. Check even recent documents,
/// which may have been evicted since the folder was listed.
pub(crate) fn document_excerpt(path: &Path) -> Result<Option<DocumentExcerpt>, String> {
    const PREFIX_BYTES: usize = 8 * 1024;
    const EXCERPT_CHARS: usize = 1200;
    markdown_path(path)?;
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if online_only(&meta) {
        return Ok(None);
    }
    let (mut bytes, target, truncated) = storage::read_prefix(path, PREFIX_BYTES)?;
    markdown_path(&target)?;
    if truncated {
        // Ignore a character cut by the preview boundary. Full reads still
        // validate the complete document using the same decoder.
        if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
            let end = bytes.len();
            let unit = [bytes[end - 2], bytes[end - 1]];
            let value = if bytes[0] == 0xff {
                u16::from_le_bytes(unit)
            } else {
                u16::from_be_bytes(unit)
            };
            if (0xd800..=0xdbff).contains(&value) {
                bytes.truncate(end - 2);
            }
        } else if let Err(error) = std::str::from_utf8(&bytes) {
            if error.error_len().is_none() {
                bytes.truncate(error.valid_up_to());
            }
        }
    }
    let decoded = decode(bytes)?;
    let normalized = decoded.text.replace("\r\n", "\n").replace('\r', "\n");
    let text = normalized.trim();
    let end = text
        .char_indices()
        .nth(EXCERPT_CHARS)
        .map_or(text.len(), |(index, _)| index);
    Ok(Some(DocumentExcerpt {
        markdown: text[..end].trim_end().to_owned(),
        truncated: end < text.len() || truncated,
    }))
}

pub fn read_text(path: &Path) -> Result<Decoded, String> {
    let (bytes, _) = storage::read(path)?;
    decode(bytes)
}

fn valid_text(text: &str) -> Result<(), String> {
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err("This file contains binary or unsupported control characters.".into());
    }
    Ok(())
}

pub(crate) fn decode(bytes: Vec<u8>) -> Result<Decoded, String> {
    use Encoding::*;
    let invalid = || "Invalid text encoding. The original file has been left untouched.".to_owned();
    let (text, encoding) = if let Some(raw) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        (
            std::str::from_utf8(raw).map_err(|_| invalid())?.to_owned(),
            Utf8Bom,
        )
    } else if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let (pairs, remainder) = bytes[2..].as_chunks::<2>();
        if !remainder.is_empty() {
            return Err(invalid());
        }
        let little = bytes[0] == 0xff;
        let units = pairs.iter().map(|pair| {
            if little {
                u16::from_le_bytes(*pair)
            } else {
                u16::from_be_bytes(*pair)
            }
        });
        let text: Result<String, _> = char::decode_utf16(units).collect();
        (
            text.map_err(|_| invalid())?,
            if little { Utf16Le } else { Utf16Be },
        )
    } else {
        for signature in [
            b"%PDF-".as_slice(),
            b"GIF87a",
            b"GIF89a",
            b"RIFF",
            b"PK\x03\x04",
            b"\x89PNG",
            b"\xff\xd8\xff",
        ] {
            if bytes.starts_with(signature) {
                return Err("This appears to be a binary file.".into());
            }
        }
        match String::from_utf8(bytes) {
            Ok(s) => (s, Utf8),
            Err(e) => (e.into_bytes().into_iter().map(char::from).collect(), Latin1),
        }
    };
    valid_text(&text)?;
    let mut separators = String::new();
    let mut chars = text.bytes().peekable();
    while let Some(b) = chars.next() {
        match b {
            b'\r' if chars.next_if_eq(&b'\n').is_some() => separators.push('w'),
            b'\r' => separators.push('r'),
            b'\n' => separators.push('n'),
            _ => (),
        }
    }
    let first = separators.bytes().next().unwrap_or(b'n');
    let eol = if separators.bytes().any(|c| c != first) {
        Eol::Mixed
    } else {
        separators.clear();
        match first {
            b'w' => Eol::Crlf,
            b'r' => Eol::Cr,
            _ => Eol::Lf,
        }
    };
    Ok(Decoded {
        text,
        format: TextFormat {
            encoding,
            eol,
            separators,
        },
    })
}

impl TextFormat {
    fn encode(&self, content: &str) -> Result<Vec<u8>, String> {
        valid_text(content)?;
        if content.contains('\r') {
            return Err("Expected normalized editor text.".into());
        }
        let text =
            match self.eol {
                Eol::Lf => std::borrow::Cow::Borrowed(content),
                Eol::Cr => content.replace('\n', "\r").into(),
                Eol::Crlf => content.replace('\n', "\r\n").into(),
                Eol::Mixed => {
                    let mut endings = self.separators.bytes();
                    let mut output = String::with_capacity(content.len());
                    for line in content.split_inclusive('\n') {
                        if let Some(line) = line.strip_suffix('\n') {
                            output.push_str(line);
                            output.push_str(match endings.next() {
                                Some(b'n') => "\n",
                                Some(b'r') => "\r",
                                Some(b'w') => "\r\n",
                                _ => return Err(
                                    "Choose a line ending for this edited mixed-ending document."
                                        .into(),
                                ),
                            });
                        } else {
                            output.push_str(line);
                        }
                    }
                    if endings.next().is_some() {
                        return Err(
                            "Choose a line ending for this edited mixed-ending document.".into(),
                        );
                    }
                    output.into()
                }
            };
        use Encoding::*;
        let bytes = match self.encoding {
            Utf8 => text.into_owned().into_bytes(),
            Utf8Bom => [b"\xef\xbb\xbf".as_slice(), text.as_bytes()].concat(),
            Utf16Le | Utf16Be => {
                let little = self.encoding == Utf16Le;
                let mut out = if little {
                    vec![0xff, 0xfe]
                } else {
                    vec![0xfe, 0xff]
                };
                for unit in text.encode_utf16() {
                    out.extend(if little {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    });
                }
                out
            }
            Latin1 => text
                .chars()
                .map(|c| u8::try_from(c as u32))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| {
                    "This text requires a Unicode encoding. Choose UTF-8 before saving."
                })?,
        };
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err("The encoded document exceeds the 64 MiB limit.".into());
        }
        Ok(bytes)
    }
}

pub fn copy_document(path: &Path, content: &str, format: &TextFormat) -> Result<Written, String> {
    markdown_path(path)?;
    let copy = storage::protected_copy(path, &format.encode(content)?)?;
    if !copy.confirmed {
        return Err(copy.warning.unwrap_or_else(|| {
            format!(
                "Could not confirm the copy at {}. Your original document is still open.",
                copy.version.target().display()
            )
        }));
    }
    Ok(copy)
}

pub fn write_document(
    path: &Path,
    content: &str,
    format: &TextFormat,
    expected: Option<&Version>,
) -> Result<Written, String> {
    markdown_path(path)?;
    if let Some(existing) = expected {
        markdown_path(existing.target())?;
        // Save As may point to an existing file with a misleading extension.
        read_text(path)?;
    }
    storage::replace(path, &format.encode(content)?, expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn only_dataless_files_need_retrieval_on_macos() {
        assert!(dataless(0x4000_0000 | libc::UF_HIDDEN));
        assert!(!dataless(libc::UF_HIDDEN));
        assert!(!dataless(0));
    }

    #[cfg(windows)]
    #[test]
    fn local_cloud_copies_remain_readable_on_windows() {
        use windows_sys::Win32::Storage::FileSystem::*;
        for flag in [
            FILE_ATTRIBUTE_OFFLINE,
            FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
            FILE_ATTRIBUTE_RECALL_ON_OPEN,
        ] {
            assert!(requires_recall(flag | FILE_ATTRIBUTE_REPARSE_POINT));
        }
        assert!(!requires_recall(
            FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_UNPINNED
        ));
        assert!(!requires_recall(FILE_ATTRIBUTE_NORMAL));
    }

    #[test]
    fn quick_open_reads_an_excerpt_when_the_byte_limit_cuts_unicode() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("notes.md");
        let utf8 = format!("\u{feff}{}📝", "a".repeat(8188));
        std::fs::write(&path, utf8).unwrap();
        let excerpt = document_excerpt(&path).unwrap().unwrap();
        assert_eq!(excerpt.markdown, "a".repeat(1200));
        assert!(excerpt.truncated);

        let text = format!("{}📝", "b".repeat(4094));
        let mut utf16 = vec![0xff, 0xfe];
        utf16.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(&path, utf16).unwrap();
        let excerpt = document_excerpt(&path).unwrap().unwrap();
        assert_eq!(excerpt.markdown, "b".repeat(1200));
        assert!(excerpt.truncated);

        std::fs::write(&path, "# Café\r\n\r\nFirst paragraph.").unwrap();
        let excerpt = document_excerpt(&path).unwrap().unwrap();
        assert_eq!(excerpt.markdown, "# Café\n\nFirst paragraph.");
        assert!(!excerpt.truncated);
    }
    #[test]
    fn comparison_reads_supported_text_with_a_separate_small_limit() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("note.md");
        std::fs::write(&path, b"\xff\xfeH\0i\0").unwrap();
        assert_eq!(comparison_text(&path).unwrap(), "Hi");
        std::fs::write(&path, vec![b'a'; 512 * 1024 + 1]).unwrap();
        assert!(comparison_text(&path).unwrap_err().contains("512 KiB"));
        assert_eq!(open_document(&path).unwrap().content.len(), 512 * 1024 + 1);
    }

    #[test]
    fn round_trips_encodings_boms_and_line_endings() {
        for bytes in [
            b"\xef\xbb\xbfalpha\r\nbeta\r\n".to_vec(),
            "nø\n世界".as_bytes().to_vec(),
            vec![0xff, 0xfe, 0x68, 0, 0x0d, 0, 0x0a, 0],
            vec![0xfe, 0xff, 0, 0x68, 0, 0x0d],
            b"caf\xe9\r".to_vec(),
            b"a\r\nb\nc\rd\r\n".to_vec(),
            vec![],
        ] {
            let d = decode(bytes.clone()).unwrap();
            let normalized = d.text.replace("\r\n", "\n").replace('\r', "\n");
            assert_eq!(d.format.encode(&normalized).unwrap(), bytes);
        }
        let mixed = decode(b"a\r\nb\nc".to_vec()).unwrap().format;
        assert_eq!(mixed.encode("x\ny\nz").unwrap(), b"x\r\ny\nz");
        assert!(mixed.encode("x\ny").is_err());
        assert!(decode(b"caf\xe9".to_vec())
            .unwrap()
            .format
            .encode("😀")
            .is_err());
    }

    #[test]
    fn rejects_binary_or_lossy_input_and_protects_existing_targets() {
        for bytes in [
            b"abc\0def".as_slice(),
            b"%PDF-1.7",
            b"GIF89a",
            &[0xff, 0xfe, 0x61],
            &[0xff, 0xfe, 0x00, 0xd8],
        ] {
            assert!(decode(bytes.to_vec()).is_err());
        }
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("pretend.md");
        std::fs::write(&path, b"%PDF-1.7").unwrap();
        assert!(open_document(&path).is_err());
        let expected = storage::version(&path).unwrap();
        let format = decode(vec![]).unwrap().format;
        assert!(write_document(&path, "other", &format, expected.as_ref()).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"%PDF-1.7");
        assert!(markdown_path(Path::new("photo.png")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn markdown_alias_cannot_turn_an_unsupported_text_format_into_an_editable_file() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("drawing.svg");
        let alias = dir.path().join("note.md");
        std::fs::write(&source, "<svg/>").unwrap();
        std::os::unix::fs::symlink(&source, &alias).unwrap();
        assert!(open_document(&alias).is_err());
        let existing = storage::version(&alias).unwrap();
        assert!(write_document(
            &alias,
            "text",
            &decode(vec![]).unwrap().format,
            existing.as_ref()
        )
        .is_err());
        assert_eq!(std::fs::read(source).unwrap(), b"<svg/>");
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("doc.md");
        let format = decode(vec![]).unwrap().format;
        let first = write_document(&file, "one", &format, None).unwrap();
        write_document(&file, "two", &format, Some(&first.version)).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), b"two");
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
}
