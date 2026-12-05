//! `check_claim`, `_count` and `_side` from claim-check.py, rule for rule and
//! message for message. Where Python would raise (a missing key, a wrong type,
//! a bad pattern), this returns a Crash, and the caller exits 1 as Python's
//! traceback does.

use crate::pyglob::Globber;
use crate::pypath::{read_text, PPath};
use crate::pyre::{compile, Re};
use crate::pyval::{py_str, repr, repr_str, Crash, V};
use std::collections::HashMap;
use std::rc::Rc;

pub struct Ctx {
    pub root: PPath,
    /// What check_claim prints itself (the waiver lines), in order.
    pub out: String,
    globber: Globber,
    regexes: HashMap<(String, bool), Rc<Re>>,
    /// Files read with errors="ignore", by path: a run never changes them,
    /// so each is read once (Python re-reads; the text is the same).
    texts: HashMap<String, Rc<String>>,
}

fn crash<T>(msg: impl Into<String>) -> Result<T, Crash> {
    Err(Crash(msg.into()))
}

/// `d[key]` on a dict.
fn item<'a>(d: &'a V, key: &str) -> Result<&'a V, Crash> {
    match d {
        V::Dict(_) => d.get(key).ok_or_else(|| Crash(format!("KeyError: {}", repr_str(key)))),
        other => crash(format!("TypeError: {} indices must be integers", other.type_name())),
    }
}

/// `d.get(key, default)` where d must be a dict (`.get` on anything else is an AttributeError).
fn get<'a>(d: &'a V, key: &str) -> Result<Option<&'a V>, Crash> {
    match d {
        V::Dict(_) => Ok(d.get(key)),
        other => crash(format!("AttributeError: '{}' object has no attribute 'get'", other.type_name())),
    }
}

/// A str operand where Python needs one (`root / x`, `re.compile(x)`, `x in doc`).
fn as_str<'a>(v: &'a V, what: &str) -> Result<&'a str, Crash> {
    v.as_str().ok_or_else(|| Crash(format!("TypeError: {} must be str, not {}", what, v.type_name())))
}

/// `for x in v` (a list, a string's characters, a dict's keys).
fn iterate(v: &V) -> Result<Vec<V>, Crash> {
    match v {
        V::List(l) => Ok(l.clone()),
        V::Str(s) => Ok(s.chars().map(|c| V::Str(c.to_string())).collect()),
        V::Dict(d) => Ok(d.iter().map(|(k, _)| k.clone()).collect()),
        other => crash(format!("TypeError: '{}' object is not iterable", other.type_name())),
    }
}

fn num(v: &V) -> Option<f64> {
    match v {
        V::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        V::Int(i) => Some(*i as f64),
        V::Float(f) => Some(*f),
        _ => None,
    }
}

/// `n > v` / `n < v` for an int n, as Python compares int with bool/int/float.
fn cmp_num(n: usize, v: &V, greater: bool) -> Result<bool, Crash> {
    let r = match v {
        V::Int(i) => {
            if greater {
                (n as i128) > *i
            } else {
                (n as i128) < *i
            }
        }
        V::Bool(_) | V::Float(_) => {
            let x = num(v).unwrap_or(0.0);
            if greater {
                (n as f64) > x
            } else {
                (n as f64) < x
            }
        }
        other => {
            return crash(format!(
                "TypeError: '{}' not supported between instances of 'int' and '{}'",
                if greater { ">" } else { "<" },
                other.type_name()
            ))
        }
    };
    Ok(r)
}

/// Python's sort order for a set about to be sorted: str with str, numbers
/// with numbers; anything else with two or more members is a TypeError.
fn py_sorted(mut v: Vec<V>) -> Result<Vec<V>, Crash> {
    if v.len() <= 1 {
        return Ok(v);
    }
    if v.iter().all(|x| matches!(x, V::Str(_))) {
        v.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
        return Ok(v);
    }
    if v.iter().all(|x| num(x).is_some()) {
        v.sort_by(|a, b| num(a).partial_cmp(&num(b)).unwrap_or(std::cmp::Ordering::Equal));
        return Ok(v);
    }
    crash("TypeError: '<' not supported between these set members")
}

/// A Python set of hashable values: insertion with `==` (1 == 1.0 == True).
fn set_of(items: Vec<V>) -> Result<Vec<V>, Crash> {
    let mut out: Vec<V> = vec![];
    for x in items {
        if matches!(x, V::List(_) | V::Dict(_)) {
            return crash(format!("TypeError: unhashable type: '{}'", x.type_name()));
        }
        if !out.contains(&x) {
            out.push(x);
        }
    }
    Ok(out)
}

/// Python `int(s)` compared with a set's size: whitespace, a sign,
/// underscores between digits and any Unicode decimal digit are accepted.
fn int_equals(s: &str, len: usize) -> Result<bool, Crash> {
    let bad = || Crash(format!("ValueError: invalid literal for int() with base 10: {}", repr_str(s)));
    let t = s.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c));
    let (neg, body) = match t.chars().next() {
        Some('-') => (true, &t[1..]),
        Some('+') => (false, &t[1..]),
        _ => (false, t),
    };
    if body.is_empty() || body.starts_with('_') || body.ends_with('_') || body.contains("__") {
        return Err(bad());
    }
    let mut digits = String::new();
    for c in body.chars() {
        if c == '_' {
            continue;
        }
        digits.push(char::from(b'0' + decimal_value(c).ok_or_else(bad)?));
    }
    let digits = digits.trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    if neg && digits != "0" {
        return Ok(false);
    }
    Ok(digits == len.to_string())
}

/// The value of a Unicode decimal digit (category Nd): Nd comes in runs of
/// ten from 0 to 9, so the value is the offset from the run's zero.
fn decimal_value(c: char) -> Option<u8> {
    if c.is_ascii_digit() {
        return Some(c as u8 - b'0');
    }
    let is_nd = |ch: char| {
        let mut b = [0u8; 4];
        fancy_regex::Regex::new(r"^\p{Nd}$").map(|r| r.is_match(ch.encode_utf8(&mut b)).unwrap_or(false)).unwrap_or(false)
    };
    if !is_nd(c) {
        return None;
    }
    let mut start = c as u32;
    while start > 0 {
        match char::from_u32(start - 1) {
            Some(p) if is_nd(p) => start -= 1,
            _ => break,
        }
    }
    Some(((c as u32 - start) % 10) as u8)
}

impl Ctx {
    pub fn new(root: PPath) -> Ctx {
        Ctx { root, out: String::new(), globber: Globber::new(), regexes: HashMap::new(), texts: HashMap::new() }
    }

    fn re(&mut self, pattern: &V, multiline: bool) -> Result<Rc<Re>, Crash> {
        let p = pattern
            .as_str()
            .ok_or_else(|| Crash(format!("TypeError: first argument must be string or compiled pattern, not {}", pattern.type_name())))?;
        let key = (p.to_string(), multiline);
        if let Some(r) = self.regexes.get(&key) {
            return Ok(r.clone());
        }
        let r = Rc::new(compile(p, multiline).map_err(Crash)?);
        self.regexes.insert(key, r.clone());
        Ok(r)
    }

    fn text(&mut self, p: &PPath) -> Result<Rc<String>, Crash> {
        let key = p.to_string();
        if let Some(t) = self.texts.get(&key) {
            return Ok(t.clone());
        }
        let t = Rc::new(read_text(p, true)?);
        self.texts.insert(key, t.clone());
        Ok(t)
    }

    /// `_count(pattern, globs, root)` -> (total, matched_any)
    pub fn count(&mut self, pattern: &V, globs: &V) -> Result<(usize, bool), Crash> {
        let rx = self.re(pattern, false)?;
        let globs = if matches!(globs, V::Str(_)) { vec![globs.clone()] } else { iterate(globs)? };
        let mut total = 0;
        let mut matched_any = false;
        for g in &globs {
            let pat = self.root.join(as_str(g, "glob")?).to_string();
            for f in self.globber.glob(&pat) {
                let p = PPath::new(&f);
                if p.is_file() {
                    matched_any = true;
                    total += rx.count(&self.text(&p)?)?;
                }
            }
        }
        Ok((total, matched_any))
    }

    /// `_side(spec, root)` -> (names, error)
    fn side(&mut self, spec: &V) -> Result<(Vec<V>, Option<String>), Crash> {
        let has = |k: &str| -> Result<bool, Crash> {
            match spec {
                V::Dict(_) => Ok(spec.has(k)),
                V::Str(s) => Ok(s.contains(k)),
                V::List(l) => Ok(l.iter().any(|x| x.as_str() == Some(k))),
                other => crash(format!("TypeError: argument of type '{}' is not iterable", other.type_name())),
            }
        };
        if has("glob")? {
            let name = match get(spec, "name")? {
                Some(v) => v.clone(),
                None => V::s(r"([^/]+?)(?:\.[^/.]+)?$"),
            };
            let rx = self.re(&name, false)?;
            let g = item(spec, "glob")?;
            let pat = self.root.join(as_str(g, "glob")?).to_string();
            let mut names = vec![];
            for f in self.globber.glob(&pat) {
                let rel = PPath::new(&f)
                    .relative_to(&self.root)
                    .ok_or_else(|| Crash(format!("ValueError: {} is not relative to {}", f, self.root)))?;
                if let Some(groups) = rx.search(&rel.to_string())? {
                    if rx.groups < 1 {
                        return crash("IndexError: no such group");
                    }
                    names.push(match &groups[1] {
                        Some(s) => V::Str(s.clone()),
                        None => V::None,
                    });
                }
            }
            let names = set_of(names)?;
            let e = if names.is_empty() { Some(format!("side matched NO paths: glob {}", repr(g))) } else { None };
            return Ok((names, e));
        }
        if has("file")? {
            let file = item(spec, "file")?;
            let p = self.root.join(as_str(file, "file")?);
            if !p.exists() {
                return Ok((vec![], Some(format!("side file not found: {}", py_str(file)))));
            }
            let mut text = read_text(&p, true)?;
            if let Some(after) = get(spec, "after")?.filter(|v| v.truthy()) {
                let a = as_str(after, "after")?;
                match text.find(a) {
                    None => {
                        return Ok((vec![], Some(format!("section start {} not found in {}", repr(after), py_str(file)))))
                    }
                    Some(i) => text = text[i + a.len()..].to_string(),
                }
            }
            if let Some(before) = get(spec, "before")?.filter(|v| v.truthy()) {
                let b = as_str(before, "before")?;
                if let Some(j) = text.find(b) {
                    text.truncate(j);
                }
            }
            let pattern = item(spec, "pattern")?.clone();
            let rx = self.re(&pattern, true)?;
            let names = set_of(rx.findall(&text)?)?;
            let e = if names.is_empty() { Some(format!("side pattern matched NOTHING in {}", py_str(file))) } else { None };
            return Ok((names, e));
        }
        Ok((vec![], Some("side needs either glob or file".into())))
    }

    /// `check_claim(c, root)` -> the claim's failure lines.
    pub fn check_claim(&mut self, c: &V) -> Result<Vec<String>, Crash> {
        let mut fails = vec![];
        let doc_v = item(c, "doc")?;
        let doc_path = self.root.join(as_str(doc_v, "doc")?);
        let doc = if doc_path.exists() { read_text(&doc_path, true)? } else { String::new() };
        if !doc_path.exists() {
            return Ok(vec![format!("doc not found: {}", py_str(doc_v))]);
        }

        let text = get(c, "text")?.cloned().unwrap_or(V::None);
        if text.truthy() && !doc.contains(as_str(&text, "'in <string>' left operand")?) {
            fails.push(format!("claim text not found verbatim in {}: \"{}\"", py_str(doc_v), py_str(&text)));
        }

        let evidence = match get(c, "evidence")? {
            None => vec![],
            Some(v) => iterate(v)?,
        };
        for ev in &evidence {
            let kind = get(ev, "kind")?.cloned().unwrap_or(V::None);
            let k = kind.as_str().unwrap_or("\u{0}not-a-str");
            match k {
                "verbatim" => {
                    let s = match ev.get("text") {
                        Some(v) => v.clone(),
                        None => text.clone(),
                    };
                    if s.truthy() && !doc.contains(as_str(&s, "'in <string>' left operand")?) {
                        fails.push(format!("verbatim string absent from {}: \"{}\"", py_str(doc_v), py_str(&s)));
                    }
                }
                "file-exists" => {
                    let path = item(ev, "path")?;
                    if !self.root.join(as_str(path, "path")?).exists() {
                        fails.push(format!("evidence file missing: {}", py_str(path)));
                    }
                }
                "count-max" | "count-min" | "no-new" => {
                    let pattern = item(ev, "pattern")?.clone();
                    let globs = item(ev, "glob")?.clone();
                    let (n, matched) = self.count(&pattern, &globs)?;
                    if !matched {
                        fails.push(format!("predicate matched NO files (measures nothing): glob {}", py_str(&globs)));
                        continue;
                    }
                    match k {
                        "count-max" => {
                            let max = item(ev, "max")?;
                            if cmp_num(n, max, true)? {
                                fails.push(format!(
                                    "trusted base grew: {} > recorded max {}  [/{}/]  — update the claim, not the number",
                                    n,
                                    py_str(max),
                                    py_str(&pattern)
                                ));
                            }
                        }
                        "count-min" => {
                            let min = item(ev, "min")?;
                            if cmp_num(n, min, false)? {
                                fails.push(format!(
                                    "claim evidence absent: {} < required min {}  [/{}/]  — the doc asserts it; the source no longer carries it",
                                    n,
                                    py_str(min),
                                    py_str(&pattern)
                                ));
                            }
                        }
                        _ => {
                            let zero = V::Int(0);
                            let recorded = ev.get("recorded").unwrap_or(&zero);
                            if cmp_num(n, recorded, true)? {
                                fails.push(format!(
                                    "new unproven obligations: {} > recorded {}  [/{}/]",
                                    n,
                                    py_str(recorded),
                                    py_str(&pattern)
                                ));
                            }
                        }
                    }
                }
                "set-equal" => {
                    let (left, el) = self.side(&item(ev, "left")?.clone())?;
                    let (right, er) = self.side(&item(ev, "right")?.clone())?;
                    for e in [&el, &er].into_iter().flatten() {
                        fails.push(format!("{}  — an empty side compares nothing", e));
                    }
                    if el.is_none() && er.is_none() {
                        let waive = match ev.get("waive") {
                            Some(v) => iterate(v)?,
                            None => vec![],
                        };
                        let waived = set_of(waive)?;
                        for w in py_sorted(waived.clone())? {
                            self.out.push_str(&format!("    waived (debt, printed every run): {}\n", py_str(&w)));
                        }
                        let only = |a: &Vec<V>, b: &Vec<V>| -> Vec<V> {
                            a.iter().filter(|x| !b.contains(x) && !waived.contains(x)).cloned().collect()
                        };
                        let only_l = only(&left, &right);
                        let only_r = only(&right, &left);
                        for (side, label) in [(only_l, "in left but not right"), (only_r, "in right but not left")] {
                            if side.is_empty() {
                                continue;
                            }
                            let sorted = py_sorted(side)?;
                            if sorted.iter().any(|x| !matches!(x, V::Str(_))) {
                                return crash("TypeError: sequence item: expected str instance");
                            }
                            let joined: Vec<&str> = sorted.iter().filter_map(|x| x.as_str()).collect();
                            fails.push(format!("{}: {}", label, joined.join(", ")));
                        }
                    }
                }
                "count-equals" => {
                    let (names, es) = self.side(&item(ev, "set")?.clone())?;
                    let number = item(ev, "number")?.clone();
                    let file = item(&number, "file")?.clone();
                    let p = self.root.join(as_str(&file, "file")?);
                    // Python evaluates number["pattern"] only when the file
                    // exists, or later in the not-found message.
                    let m = if p.exists() {
                        let pattern = item(&number, "pattern")?.clone();
                        let rx = self.re(&pattern, false)?;
                        rx.search(&read_text(&p, true)?)?.map(|g| (rx.groups, g))
                    } else {
                        None
                    };
                    if let Some(es) = es {
                        fails.push(format!("{}  — an empty side compares nothing", es));
                    } else if let Some((groups, g)) = m {
                        if groups < 1 {
                            return crash("IndexError: no such group");
                        }
                        let Some(stated) = g[1].clone() else {
                            return crash("TypeError: int() argument must be a string, not 'NoneType'");
                        };
                        if !int_equals(&stated, names.len())? {
                            fails.push(format!("{} states {}, the source holds {}", py_str(&file), stated, names.len()));
                        }
                    } else {
                        let pattern = item(&number, "pattern")?;
                        fails.push(format!("stated number not found: /{}/ in {}", py_str(pattern), py_str(&file)));
                    }
                }
                _ => fails.push(format!("unknown evidence kind: {}", repr(&kind))),
            }
        }
        Ok(fails)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_int() {
        assert!(int_equals("2", 2).unwrap());
        assert!(int_equals(" 0_2 ", 2).unwrap());
        assert!(int_equals("٢", 2).unwrap());
        assert!(int_equals("-0", 0).unwrap());
        assert!(!int_equals("-2", 2).unwrap());
        assert!(int_equals("1__0", 10).is_err());
        assert!(int_equals("x", 1).is_err());
        assert!(!int_equals("99999999999999999999999999999999999999999", 1).unwrap());
    }
}
