//! Kladje's core: Markdown rendering, file handling, import and export.
//! Kept free of any GUI code so it can be tested (and reused) on its own.

pub mod bundle;
pub mod docx;
pub mod export;
pub mod fileio;
pub mod folders;
pub mod history;
pub mod import;
pub mod markdown;
pub mod preferences;
#[cfg(feature = "quicklook")]
pub mod quicklook;
pub mod recovery;
pub mod storage;
pub mod style;
#[cfg(test)]
mod symlink;
pub mod updates;
pub mod versions;

pub mod images;
