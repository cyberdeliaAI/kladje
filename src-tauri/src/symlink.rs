//! Symbolic links for the tests. Windows has a call for each kind and only allows
//! them in an elevated process, as on GitHub's runners, or in Developer Mode.
#[cfg(unix)]
pub use std::os::unix::fs::{symlink as to_file, symlink as to_folder};
#[cfg(windows)]
pub use std::os::windows::fs::{symlink_dir as to_folder, symlink_file as to_file};
