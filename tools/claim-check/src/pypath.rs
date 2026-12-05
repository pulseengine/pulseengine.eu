//! `pathlib.PurePosixPath` as claim-check.py uses it: parsing (empty and `.`
//! parts dropped, `..` kept, `//` kept as its own anchor), `/`, `.parent`,
//! `relative_to` and `str()`. Every filesystem call goes through the `str()`
//! form, as Python's does, so `claims.yaml/` and `./claims.yaml` behave alike.
//! Plus `read_text()`: UTF-8 (the locale encoding on every runner we use),
//! strict or with `errors="ignore"`, and universal newlines.

use crate::pyval::Crash;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub struct PPath {
    /// "", "/" or "//".
    pub anchor: String,
    pub parts: Vec<String>,
}

impl PPath {
    pub fn new(s: &str) -> PPath {
        let anchor = if s.starts_with("//") && !s.starts_with("///") {
            "//"
        } else if s.starts_with('/') {
            "/"
        } else {
            ""
        };
        let parts = s.split('/').filter(|p| !p.is_empty() && *p != ".").map(String::from).collect();
        PPath { anchor: anchor.to_string(), parts }
    }

    /// `self / other`
    pub fn join(&self, other: &str) -> PPath {
        let o = PPath::new(other);
        if !o.anchor.is_empty() {
            return o;
        }
        let mut parts = self.parts.clone();
        parts.extend(o.parts);
        PPath { anchor: self.anchor.clone(), parts }
    }

    pub fn parent(&self) -> PPath {
        let mut p = self.clone();
        p.parts.pop();
        p
    }

    /// `self.relative_to(root)`; None where Python raises ValueError.
    pub fn relative_to(&self, root: &PPath) -> Option<PPath> {
        if self.anchor != root.anchor || self.parts.len() < root.parts.len() {
            return None;
        }
        if self.parts[..root.parts.len()] != root.parts[..] {
            return None;
        }
        Some(PPath { anchor: String::new(), parts: self.parts[root.parts.len()..].to_vec() })
    }

    pub fn exists(&self) -> bool {
        std::fs::metadata(self.to_string()).is_ok()
    }

    pub fn is_file(&self) -> bool {
        std::fs::metadata(self.to_string()).map(|m| m.is_file()).unwrap_or(false)
    }
}

impl fmt::Display for PPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.anchor.is_empty() && self.parts.is_empty() {
            return f.write_str(".");
        }
        write!(f, "{}{}", self.anchor, self.parts.join("/"))
    }
}

/// `bytes.decode("utf-8", errors="ignore")`: each maximal invalid subpart is
/// dropped, the rule CPython's decoder and Rust's `Utf8Error::error_len` share.
pub fn decode_ignore(mut b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    loop {
        match std::str::from_utf8(b) {
            Ok(s) => {
                out.push_str(s);
                return out;
            }
            Err(e) => {
                let ok = e.valid_up_to();
                out.push_str(std::str::from_utf8(&b[..ok]).unwrap_or_default());
                match e.error_len() {
                    Some(n) => b = &b[ok + n..],
                    None => return out,
                }
            }
        }
    }
}

/// Text mode's newline=None: "\r\n" and a lone "\r" both become "\n".
pub fn universal_newlines(s: String) -> String {
    if !s.contains('\r') {
        return s;
    }
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// `Path.read_text()` (strict) or `Path.read_text(errors="ignore")`.
pub fn read_text(p: &PPath, ignore_errors: bool) -> Result<String, Crash> {
    let path = p.to_string();
    let bytes = std::fs::read(&path).map_err(|e| Crash(format!("{}: {}", path, e)))?;
    let text = if ignore_errors {
        decode_ignore(&bytes)
    } else {
        String::from_utf8(bytes).map_err(|e| Crash(format!("UnicodeDecodeError in {}: {}", path, e)))?
    };
    Ok(universal_newlines(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pathlib_parsing() {
        for (s, want) in [
            ("", "."), (".", "."), ("./a", "a"), ("a//b/", "a/b"), ("a/./b", "a/b"), ("../a", "../a"),
            ("/x/y", "/x/y"), ("//x", "//x"), ("///x", "/x"), ("claims.yaml/", "claims.yaml"),
        ] {
            assert_eq!(PPath::new(s).to_string(), want, "{:?}", s);
        }
        assert_eq!(PPath::new("claims.yaml").parent().to_string(), ".");
        assert_eq!(PPath::new("/a/claims.yaml").parent().to_string(), "/a");
        assert_eq!(PPath::new(".").join("s/*/SKILL.md").to_string(), "s/*/SKILL.md");
        assert_eq!(PPath::new("/r").join("/abs").to_string(), "/abs");
        let rel = PPath::new("/r/s/a").relative_to(&PPath::new("/r")).unwrap();
        assert_eq!(rel.to_string(), "s/a");
        assert!(PPath::new("/s/a").relative_to(&PPath::new(".")).is_none());
        assert_eq!(PPath::new("s/a").relative_to(&PPath::new(".")).unwrap().to_string(), "s/a");
    }

    #[test]
    fn decoding_and_newlines() {
        assert_eq!(decode_ignore(b"a\xffb\xe2\x82c\xe2\x82"), "abc");
        assert_eq!(universal_newlines("a\r\nb\rc\n".into()), "a\nb\nc\n");
    }
}
