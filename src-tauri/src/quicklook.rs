//! The entry point of Kladje's Quick Look extension, which links this library
//! as a static library. Only built with the `quicklook` feature.
use std::ffi::{c_char, CStr};

/// Renders the Markdown file at `path`, a NUL-terminated UTF-8 path, as an HTML
/// page. Returns null when the file cannot be read; otherwise `*length` holds
/// the size and the caller frees the bytes with `kladje_quick_look_free`.
///
/// # Safety
/// `path` must point to a NUL-terminated string and `length` to a `usize`.
#[no_mangle]
pub unsafe extern "C" fn kladje_quick_look(path: *const c_char, length: *mut usize) -> *mut u8 {
    if path.is_null() || length.is_null() {
        return std::ptr::null_mut();
    }
    let html = std::panic::catch_unwind(|| {
        let path = unsafe { CStr::from_ptr(path) }.to_str().ok()?;
        crate::export::quick_look_html(std::path::Path::new(path)).ok()
    });
    let Ok(Some(html)) = html else {
        return std::ptr::null_mut();
    };
    let bytes = html.into_bytes().into_boxed_slice();
    unsafe { *length = bytes.len() };
    Box::into_raw(bytes).cast()
}

/// Frees bytes returned by `kladje_quick_look`.
///
/// # Safety
/// `pointer` and `length` must come from one call of `kladje_quick_look`.
#[no_mangle]
pub unsafe extern "C" fn kladje_quick_look_free(pointer: *mut u8, length: usize) {
    if !pointer.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(pointer, length)) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_point_returns_a_page_and_frees_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.md");
        std::fs::write(&path, "# Tide\n\n- [x] Done\n").unwrap();
        let c_path = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        let mut length = 0;
        let pointer = unsafe { kladje_quick_look(c_path.as_ptr(), &mut length) };
        assert!(!pointer.is_null());
        let html = unsafe { std::slice::from_raw_parts(pointer, length) }.to_vec();
        unsafe { kladje_quick_look_free(pointer, length) };
        let html = String::from_utf8(html).unwrap();
        assert!(
            html.contains("<h1")
                && html.contains("Tide")
                && html.contains("prefers-color-scheme: dark")
        );
        // A sample page for a visual check, when asked for.
        if let Some(out) = std::env::var_os("KLADJE_QUICK_LOOK_SAMPLE") {
            let sample = dir.path().join("sample.md");
            std::fs::write(
                &sample,
                "# Tide journal\n\n```python\nprint(\"high water\")  # a comment\n```\n",
            )
            .unwrap();
            std::fs::write(out, crate::export::quick_look_html(&sample).unwrap()).unwrap();
        }
        let missing = std::ffi::CString::new("/nowhere/x.md").unwrap();
        assert!(unsafe { kladje_quick_look(missing.as_ptr(), &mut length) }.is_null());
    }
}
