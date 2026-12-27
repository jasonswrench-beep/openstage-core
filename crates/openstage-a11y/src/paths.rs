//! Paths inside what is checked (a site's folder, an EPUB, a Word file), always with `/` between parts.

use std::path::{Component, Path, PathBuf};

/// The folder part of a path: `a/b/c.html` gives `a/b`; `c.html` gives the empty string.
pub fn dir(path: &str) -> String {
    match path.rfind('/') {
        Some(i) => path[..i].to_string(),
        None => String::new(),
    }
}

/// A relative reference (`../css/site.css?v=2`) from a folder, made plain (`css/site.css`). `None` for a reference
/// that leaves the top (more `..` than folders), names another site or a drive, or is a `data:` address. A browser
/// reads `\` as `/`, and so does this: on Windows `\\server\share` in a page would otherwise reach another computer.
pub fn resolve(folder: &str, href: &str) -> Option<String> {
    let href = href.trim().replace('\\', "/");
    let href = href.as_str();
    let lower = href.to_ascii_lowercase();
    if href.is_empty() || lower.starts_with("data:") || lower.starts_with("//") || lower.contains("://") || lower.starts_with("mailto:") || lower.starts_with("javascript:") {
        return None;
    }
    let href = href.split(['?', '#']).next().unwrap_or("");
    let href = percent_decode(href);
    // What is left of these is a drive (`c:`), a second name for a file, or a `\` that was written as `%5C`.
    if href.contains(['\\', ':', '\0']) {
        return None;
    }
    let mut parts: Vec<&str> = if href.starts_with('/') { Vec::new() } else { folder.split('/').filter(|p| !p.is_empty()).collect() };
    for p in href.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

/// `resolve`, or the reference as it is when it cannot be resolved (for a finding's place).
pub fn join(folder: &str, href: &str) -> String {
    resolve(folder, href).unwrap_or_else(|| href.to_string())
}

/// Where a path made by `resolve` is on the disk, in a folder. `None` when the name would lead out of the folder on
/// this computer, whatever wrote it.
pub fn on_disk(folder: &Path, path: &str) -> Option<PathBuf> {
    let name = Path::new(path);
    let plain = !path.is_empty() && !path.contains(['\\', ':', '\0']) && name.components().all(|c| matches!(c, Component::Normal(_)));
    plain.then(|| folder.join(name))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hexval = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hexval(b[i + 1]), hexval(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_inside_the_top_only() {
        assert_eq!(resolve("OEBPS/text", "../css/a%20b.css?v=1").as_deref(), Some("OEBPS/css/a b.css"));
        assert_eq!(resolve("", "site.css").as_deref(), Some("site.css"));
        assert_eq!(resolve("a", "/top.css").as_deref(), Some("top.css"));
        assert_eq!(resolve("", "../out.css"), None);
        assert_eq!(resolve("a", "https://example.org/x.css"), None);
        // A page can't send Windows to another computer, a drive or a device.
        for bad in ["\\\\server\\share\\x.css", "/\\server/x.css", "\\/server/x.css", "%5C%5Cserver%5Cshare%5Cx.css", "a/%5C%5Cserver", "C:\\x.css", "c:x.css", "a/c%3A/x.css", "..\\out.css", "%2e%2e%5cout.css", "\\\\.\\pipe\\x", "x.css%00"] {
            assert_eq!(resolve("", bad), None, "{bad}");
        }
        assert_eq!(resolve("a", "css\\site.css").as_deref(), Some("a/css/site.css"));
        let top = Path::new("top");
        assert_eq!(on_disk(top, "a/b.css"), Some(top.join("a/b.css")));
        for bad in ["", "../x", "/x", "a/../../x", "\\\\server\\x", "c:/x", "c:x"] {
            assert_eq!(on_disk(top, bad), None, "{bad}");
        }
        assert_eq!(dir("a/b/c.html"), "a/b");
        assert_eq!(dir("c.html"), "");
    }
}
