//! `glob.glob(pathname, recursive=True)`, ported from CPython's glob.py
//! (`_iglob`, `_glob0`, `_glob1`, `_glob2`, `_rlistdir`) with fnmatch's
//! `translate` for the wildcard parts. Same rules: `*` and `?` never match a
//! leading dot unless the pattern part starts with one, `**` is recursive only
//! as a whole path component, a literal part is checked with `lexists` (so on
//! a case-insensitive disk it matches in any case, spelled as the pattern
//! spells it), directories are followed through symlinks, unreadable
//! directories yield nothing. Names that are not UTF-8 are read lossily, the
//! one place this differs from Python's surrogateescape.

use std::collections::HashMap;
use std::fs;

fn has_magic(s: &str) -> bool {
    s.contains(['*', '?', '['])
}

fn is_hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// `os.path.split`
fn split(p: &str) -> (String, String) {
    let i = p.rfind('/').map(|i| i + 1).unwrap_or(0);
    let (head, tail) = (&p[..i], &p[i..]);
    let trimmed = head.trim_end_matches('/');
    let head = if trimmed.is_empty() { head } else { trimmed };
    (head.to_string(), tail.to_string())
}

/// `os.path.join(a, b)`
fn os_join(a: &str, b: &str) -> String {
    if b.starts_with('/') {
        b.to_string()
    } else if a.is_empty() || a.ends_with('/') {
        format!("{}{}", a, b)
    } else {
        format!("{}/{}", a, b)
    }
}

/// glob.py's `_join`: empty sides collapse.
fn join(a: &str, b: &str) -> String {
    if a.is_empty() || b.is_empty() {
        if a.is_empty() { b.to_string() } else { a.to_string() }
    } else {
        os_join(a, b)
    }
}

fn lexists(p: &str) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn isdir(p: &str) -> bool {
    fs::metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

/// `_listdir`: entry names, only directories (through symlinks) if dironly.
fn listdir(dirname: &str, dironly: bool) -> Vec<String> {
    let arg = if dirname.is_empty() { "." } else { dirname };
    let Ok(rd) = fs::read_dir(arg) else { return vec![] };
    let mut out = vec![];
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if dironly {
            let is_dir = match entry.file_type() {
                Ok(t) if t.is_symlink() => fs::metadata(entry.path()).map(|m| m.is_dir()).unwrap_or(false),
                Ok(t) => t.is_dir(),
                Err(_) => false,
            };
            if !is_dir {
                continue;
            }
        }
        out.push(name);
    }
    out
}

/// fnmatch.translate, as a Rust regex over one name.
fn translate(pat: &str) -> String {
    let p: Vec<char> = pat.chars().collect();
    let n = p.len();
    let mut res = String::from("^(?s:");
    let mut i = 0;
    while i < n {
        let c = p[i];
        i += 1;
        if c == '*' {
            res.push_str(".*");
            while i < n && p[i] == '*' {
                i += 1;
            }
        } else if c == '?' {
            res.push('.');
        } else if c == '[' {
            let mut j = i;
            if j < n && p[j] == '!' {
                j += 1;
            }
            if j < n && p[j] == ']' {
                j += 1;
            }
            while j < n && p[j] != ']' {
                j += 1;
            }
            if j >= n {
                res.push_str("\\[");
                continue;
            }
            // The set's chunks as fnmatch builds them; then every member is
            // emitted as an escaped code point, so no Rust class syntax
            // (nested sets, && or --) can be triggered by the pattern.
            let negate = p[i] == '!';
            let body_start = if negate { i + 1 } else { i };
            let mut ranges: Vec<(char, char)> = vec![];
            if !p[i..j].contains(&'-') {
                for &ch in &p[body_start..j] {
                    ranges.push((ch, ch));
                }
            } else {
                // chunks split at hyphens, as fnmatch._translate does
                let mut chunks: Vec<Vec<char>> = vec![];
                let mut ii = i;
                let mut k = if p[i] == '!' { i + 2 } else { i + 1 };
                loop {
                    let found = (k..j).find(|&x| p[x] == '-');
                    match found {
                        None => break,
                        Some(kk) => {
                            chunks.push(p[ii..kk].to_vec());
                            ii = kk + 1;
                            k = kk + 3;
                        }
                    }
                }
                let chunk = p[ii..j].to_vec();
                if !chunk.is_empty() {
                    chunks.push(chunk);
                } else if let Some(last) = chunks.last_mut() {
                    last.push('-');
                }
                let mut k = chunks.len();
                while k > 1 {
                    k -= 1;
                    let prev_last = *chunks[k - 1].last().unwrap_or(&'\0');
                    let cur_first = *chunks[k].first().unwrap_or(&'\0');
                    if prev_last > cur_first {
                        let mut merged = chunks[k - 1][..chunks[k - 1].len() - 1].to_vec();
                        merged.extend_from_slice(&chunks[k][1..]);
                        chunks[k - 1] = merged;
                        chunks.remove(k);
                    }
                }
                // '-'.join(chunks): the joins are ranges, chunk-internal
                // characters are literals. A leading '!' stays the negation.
                let mut flat: Vec<(char, bool)> = vec![]; // (char, is_range_hyphen)
                for (ci, ch) in chunks.iter().enumerate() {
                    if ci > 0 {
                        flat.push(('-', true));
                    }
                    for &c in ch {
                        flat.push((c, false));
                    }
                }
                let mut idx = if negate { 1 } else { 0 };
                while idx < flat.len() {
                    let (c, _) = flat[idx];
                    if idx + 2 < flat.len() && flat[idx + 1].1 {
                        ranges.push((c, flat[idx + 2].0));
                        idx += 3;
                    } else {
                        ranges.push((c, c));
                        idx += 1;
                    }
                }
            }
            i = j + 1;
            if ranges.is_empty() {
                res.push_str(if negate { "." } else { "[^\\x{0}-\\x{10FFFF}]" });
            } else {
                res.push('[');
                if negate {
                    res.push('^');
                }
                for (lo, hi) in ranges {
                    if lo == hi {
                        res.push_str(&format!("\\x{{{:X}}}", lo as u32));
                    } else {
                        res.push_str(&format!("\\x{{{:X}}}-\\x{{{:X}}}", lo as u32, hi as u32));
                    }
                }
                res.push(']');
            }
        } else {
            res.push_str(&regex::escape(&c.to_string()));
        }
    }
    res.push_str(")$");
    res
}

pub struct Globber {
    cache: HashMap<String, regex::Regex>,
}

impl Default for Globber {
    fn default() -> Self {
        Self::new()
    }
}

impl Globber {
    pub fn new() -> Globber {
        Globber { cache: HashMap::new() }
    }

    fn fnfilter(&mut self, names: Vec<String>, pat: &str) -> Vec<String> {
        let rx = self
            .cache
            .entry(pat.to_string())
            .or_insert_with(|| regex::Regex::new(&translate(pat)).unwrap_or_else(|_| regex::Regex::new("[^\\x{0}-\\x{10FFFF}]").unwrap()));
        names.into_iter().filter(|n| rx.is_match(n)).collect()
    }

    fn glob0(&self, dirname: &str, basename: &str) -> Vec<String> {
        if !basename.is_empty() {
            if lexists(&join(dirname, basename)) {
                return vec![basename.to_string()];
            }
        } else if isdir(dirname) {
            return vec![String::new()];
        }
        vec![]
    }

    fn glob1(&mut self, dirname: &str, pattern: &str, dironly: bool) -> Vec<String> {
        let mut names = listdir(dirname, dironly);
        if !is_hidden(pattern) {
            names.retain(|x| !is_hidden(x));
        }
        self.fnfilter(names, pattern)
    }

    fn rlistdir(&self, dirname: &str, dironly: bool, out: &mut Vec<String>, prefix: &str) {
        for x in listdir(dirname, dironly) {
            if is_hidden(&x) {
                continue;
            }
            let rel = join(prefix, &x);
            out.push(rel.clone());
            let path = if dirname.is_empty() { x.clone() } else { join(dirname, &x) };
            self.rlistdir(&path, dironly, out, &rel);
        }
    }

    fn glob2(&self, dirname: &str, dironly: bool) -> Vec<String> {
        let mut out = vec![];
        if dirname.is_empty() || isdir(dirname) {
            out.push(String::new());
        }
        self.rlistdir(dirname, dironly, &mut out, "");
        out
    }

    fn iglob(&mut self, pathname: &str, dironly: bool) -> Vec<String> {
        let (dirname, basename) = split(pathname);
        if !has_magic(pathname) {
            if !basename.is_empty() {
                if lexists(pathname) {
                    return vec![pathname.to_string()];
                }
            } else if isdir(&dirname) {
                return vec![pathname.to_string()];
            }
            return vec![];
        }
        if dirname.is_empty() {
            return if basename == "**" { self.glob2("", dironly) } else { self.glob1("", &basename, dironly) };
        }
        let dirs = if dirname != pathname && has_magic(&dirname) { self.iglob(&dirname, true) } else { vec![dirname.clone()] };
        let mut out = vec![];
        for d in dirs {
            let names = if has_magic(&basename) {
                if basename == "**" {
                    self.glob2(&d, dironly)
                } else {
                    self.glob1(&d, &basename, dironly)
                }
            } else {
                self.glob0(&d, &basename)
            };
            for name in names {
                out.push(os_join(&d, &name));
            }
        }
        out
    }

    /// `glob.glob(pathname, recursive=True)`
    pub fn glob(&mut self, pathname: &str) -> Vec<String> {
        let mut out = self.iglob(pathname, false);
        if (pathname.is_empty() || pathname.starts_with("**")) && out.first().map(|s| s.is_empty()).unwrap_or(false) {
            out.remove(0);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnmatch_translation() {
        let m = |pat: &str, name: &str| regex::Regex::new(&translate(pat)).unwrap().is_match(name);
        assert!(m("*.md", "a.md"));
        assert!(!m("*.md", "a.mdx"));
        assert!(m("[!a]x", "bx"));
        assert!(!m("[!a]x", "ax"));
        assert!(m("[a-c]", "b"));
        assert!(m("[]]", "]"));
        assert!(m("[a-]", "-"));
        assert!(m("[", "["));
        assert!(m("a[", "a["));
        assert!(!m("[z-a]x", "x"));
        assert!(m("?", "\n"));
    }

    #[test]
    fn path_helpers() {
        assert_eq!(split("a/b/c"), ("a/b".into(), "c".into()));
        assert_eq!(split("c"), ("".into(), "c".into()));
        assert_eq!(split("/c"), ("/".into(), "c".into()));
        assert_eq!(split("a//c"), ("a".into(), "c".into()));
        assert_eq!(os_join("a/", "b"), "a/b");
        assert_eq!(os_join("a", ""), "a/");
    }
}
