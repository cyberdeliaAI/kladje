//! A style sheet of the user's own for the preview and exports. Every rule is
//! scoped to the document, so the sheet cannot restyle the editor or its
//! dialogs, and nothing in it may load from elsewhere: `url()` and
//! `image-set()` work with `data:` only and `@import` is dropped.
use std::io::Read;
use std::path::Path;

pub const LIMIT: u64 = 256 * 1024;
/// The document in the preview window.
pub const PREVIEW_ROOT: &str = "#preview";
/// The document in an exported HTML file.
pub const EXPORT_ROOT: &str = ".markdown-body";

/// Reads a `.css` file of at most [`LIMIT`] bytes.
pub fn read(path: &Path) -> Result<String, String> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("css"))
    {
        return Err("Choose a CSS file (.css).".into());
    }
    let file = std::fs::File::open(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "The style sheet is no longer there.".to_owned(),
        _ => format!("Kladje could not open the style sheet: {e}"),
    })?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Kladje could not read the style sheet: {e}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err("The style sheet is larger than 256 KB.".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "Save the style sheet as UTF-8.")?;
    Ok(text.trim_start_matches('\u{feff}').to_owned())
}

/// Everything up to (not including) `end` at nesting depth zero, skipping
/// strings and comments. Returns the text and the index after `end`.
fn until(css: &[char], mut i: usize, ends: &[char]) -> (String, usize) {
    let mut out = String::new();
    let mut depth = 0i32;
    while i < css.len() {
        let c = css[i];
        if c == '/' && css.get(i + 1) == Some(&'*') {
            i += 2;
            while i < css.len() && !(css[i] == '*' && css.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i += 2;
            continue;
        }
        if c == '"' || c == '\'' {
            out.push(c);
            i += 1;
            while i < css.len() && css[i] != c {
                if css[i] == '\\' && i + 1 < css.len() {
                    out.push(css[i]);
                    i += 1;
                }
                out.push(css[i]);
                i += 1;
            }
            if i < css.len() {
                out.push(c);
            }
            i += 1;
            continue;
        }
        if depth == 0 && ends.contains(&c) {
            return (out, i + 1);
        }
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    (out, i)
}

/// Splits on commas outside parentheses, brackets and strings.
fn selectors(list: &str) -> Vec<String> {
    let chars: Vec<char> = list.chars().collect();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (part, next) = until(&chars, i, &[',']);
        parts.push(part.trim().to_owned());
        i = next;
    }
    parts.into_iter().filter(|p| !p.is_empty()).collect()
}

fn scope_selector(selector: &str, root: &str) -> String {
    let mut rest = selector.trim();
    // html, body, :root and the document roots of other themes all mean the
    // document here. `.markdown-body h1` from a GitHub theme keeps working.
    let mut stripped = false;
    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(name) = [
            "html",
            "body",
            ":root",
            ".markdown-body",
            "#write",
            "#preview",
        ]
        .into_iter()
        .find(|name| {
            lower.starts_with(name)
                && lower[name.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| c.is_whitespace() || matches!(c, '>' | '+' | '~'))
        }) else {
            break;
        };
        rest = rest[name.len()..].trim_start();
        stripped = true;
        if let Some(after) = rest.strip_prefix('>') {
            if after.trim_start().is_empty() {
                break;
            }
            // `body > p` keeps meaning the document's own children.
            return format!("{root} > {}", after.trim_start());
        }
    }
    match (stripped, rest.is_empty()) {
        (true, true) => root.to_owned(),
        _ => format!("{root} {rest}"),
    }
}

const STATEMENTS: [&str; 3] = ["@import", "@charset", "@namespace"];
const GROUPS: [&str; 5] = ["@media", "@supports", "@container", "@layer", "@document"];

fn scope_rules(css: &[char], root: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < css.len() {
        let (prelude, next) = until(css, i, &['{', ';']);
        let ended_block = next > 0 && css.get(next - 1) == Some(&'{');
        let head = prelude.trim();
        i = next;
        if !ended_block {
            // A statement such as `@import url(x);` or `@layer base;`.
            let lower = head.to_ascii_lowercase();
            if !head.is_empty() && !STATEMENTS.iter().any(|s| lower.starts_with(s)) {
                out.push_str(head);
                out.push_str(";\n");
            }
            continue;
        }
        let (body, after) = until(css, i, &['}']);
        i = after;
        let lower = head.to_ascii_lowercase();
        if lower.starts_with('@') {
            if GROUPS.iter().any(|g| lower.starts_with(g)) {
                let inner: Vec<char> = body.chars().collect();
                out.push_str(&format!("{head} {{\n{}}}\n", scope_rules(&inner, root)));
            } else if !STATEMENTS.iter().any(|s| lower.starts_with(s)) {
                // @font-face, @keyframes, @page…: their contents name no elements.
                out.push_str(&format!("{head} {{{body}}}\n"));
            }
            continue;
        }
        let scoped: Vec<String> = selectors(head)
            .iter()
            .map(|s| scope_selector(s, root))
            .collect();
        if !scoped.is_empty() {
            out.push_str(&format!("{} {{{body}}}\n", scoped.join(", ")));
        }
    }
    out
}

/// Replaces `url(…)` and `image-set(…)` that point anywhere but `data:` with `none`.
fn local_only(css: &str) -> String {
    let chars: Vec<char> = css.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..chars.len().min(i + 20)]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        let function = ["url(", "image-set(", "-webkit-image-set("]
            .into_iter()
            .find(|f| rest.starts_with(f));
        let boundary = i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '-');
        if let (Some(function), true) = (function, boundary) {
            let (inner, next) = until(&chars, i + function.len(), &[')']);
            let target = inner
                .trim()
                .trim_matches(|c| c == '"' || c == '\'')
                .trim_start();
            if function == "url(" && target.to_ascii_lowercase().starts_with("data:") {
                out.push_str(&format!("url({inner})"));
            } else {
                out.push_str("none");
            }
            i = next;
            continue;
        }
        // Strings pass through whole, so text in `content: "url("` is left alone.
        if chars[i] == '"' || chars[i] == '\'' {
            let quote = chars[i];
            out.push(quote);
            i += 1;
            while i < chars.len() && chars[i] != quote {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                }
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                out.push(quote);
            }
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The sheet with every rule scoped to `root` and only `data:` sources left.
/// Safe to place inside a `<style>` element.
pub fn scoped(css: &str, root: &str) -> String {
    let chars: Vec<char> = css.chars().collect();
    local_only(&scope_rules(&chars, root)).replace("</", "<\\/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(css: &str) -> String {
        scoped(css, PREVIEW_ROOT)
    }

    #[test]
    fn rules_are_scoped_to_the_document() {
        assert_eq!(
            scope("h1, .note p { color: red }"),
            "#preview h1, #preview .note p { color: red }\n"
        );
        assert_eq!(
            scope("body { font-family: Georgia }"),
            "#preview { font-family: Georgia }\n"
        );
        assert_eq!(
            scope("html body > p { margin: 0 }"),
            "#preview > p { margin: 0 }\n"
        );
        assert_eq!(
            scope(":root { --accent: teal }"),
            "#preview { --accent: teal }\n"
        );
        assert_eq!(scope(".markdown-body h2 {}"), "#preview h2 {}\n");
        assert_eq!(scope("#write blockquote {}"), "#preview blockquote {}\n");
        assert_eq!(scope("bodyguard {}"), "#preview bodyguard {}\n");
        assert_eq!(
            scope("a[title=\"x, y\"] {}"),
            "#preview a[title=\"x, y\"] {}\n"
        );
        assert_eq!(scope(":is(h1, h2) {}"), "#preview :is(h1, h2) {}\n");
        assert_eq!(
            scoped("body { margin: 0 }", EXPORT_ROOT),
            ".markdown-body { margin: 0 }\n"
        );
    }

    #[test]
    fn at_rules_keep_their_meaning() {
        let css = "@charset \"utf-8\";\n@import url(theme.css);\n@media print { h1 { color: black } }\n\
                   @keyframes fade { from { opacity: 0 } to { opacity: 1 } }\n@font-face { font-family: X; src: local(Georgia) }\n@layer base;";
        assert_eq!(
            scope(css),
            "@media print {\n#preview h1 { color: black }\n}\n@keyframes fade { from { opacity: 0 } to { opacity: 1 } }\n\
             @font-face { font-family: X; src: local(Georgia) }\n@layer base;\n"
        );
    }

    #[test]
    fn nothing_loads_from_elsewhere() {
        let css = "p { background: url(https://example.com/a.png) no-repeat; } \
                   h1 { background-image: image-set(\"https://x/a.png\" 1x); } \
                   li::before { content: \"url(kept)\"; list-style-image: url( 'data:image/png;base64,AA' ); }";
        assert_eq!(
            scope(css),
            "#preview p { background: none no-repeat; }\n#preview h1 { background-image: none; }\n\
             #preview li::before { content: \"url(kept)\"; list-style-image: url( 'data:image/png;base64,AA' ); }\n"
        );
        assert_eq!(
            scope("p { color: red } /* </style><script> */ p::after { content: \"</style>\" }"),
            "#preview p { color: red }\n#preview p::after { content: \"<\\/style>\" }\n"
        );
    }

    #[test]
    fn only_small_css_files_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let css = dir.path().join("theme.css");
        std::fs::write(&css, "\u{feff}h1 { color: teal }").unwrap();
        assert_eq!(read(&css).unwrap(), "h1 { color: teal }");
        let other = dir.path().join("theme.txt");
        std::fs::write(&other, "h1 {}").unwrap();
        assert!(read(&other).is_err());
        std::fs::write(&css, vec![b'a'; LIMIT as usize + 1]).unwrap();
        assert!(read(&css).unwrap_err().contains("256 KB"));
        assert!(read(&dir.path().join("missing.css"))
            .unwrap_err()
            .contains("no longer"));
    }
}
