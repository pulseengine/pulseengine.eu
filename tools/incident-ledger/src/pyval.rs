//! A value with Python's semantics, the shape the ledger (YAML), the run JSON
//! and the units are held in, so each rule reads the way incident-ledger.py
//! writes it: truthiness, `==`, `<`, `str()`, `repr()` and `json.dumps` all
//! behave as in CPython. Taken from tools/seam-check/src/pyval.rs.

use std::fmt::Write as _;

#[derive(Clone, Debug)]
pub enum V {
    None,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    List(Vec<V>),
    /// Insertion-ordered, as a Python dict.
    Dict(Vec<(V, V)>),
}

/// The run cannot go on the way Python's would: Python raises an uncaught
/// exception (a traceback on stderr, exit 1, nothing on stdout).
#[derive(Debug)]
pub struct Crash(pub String);

impl V {
    pub fn s(x: &str) -> V {
        V::Str(x.to_string())
    }

    pub fn truthy(&self) -> bool {
        match self {
            V::None => false,
            V::Bool(b) => *b,
            V::Int(i) => *i != 0,
            V::Float(f) => *f != 0.0,
            V::Str(s) => !s.is_empty(),
            V::List(l) => !l.is_empty(),
            V::Dict(d) => !d.is_empty(),
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            V::None => "NoneType",
            V::Bool(_) => "bool",
            V::Int(_) => "int",
            V::Float(_) => "float",
            V::Str(_) => "str",
            V::List(_) => "list",
            V::Dict(_) => "dict",
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            V::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn is_dict(&self) -> bool {
        matches!(self, V::Dict(_))
    }

    pub fn is_list(&self) -> bool {
        matches!(self, V::List(_))
    }

    /// `d.get(key)` on a dict with a string key; None for a non-dict too.
    pub fn get(&self, key: &str) -> Option<&V> {
        match self {
            V::Dict(d) => d.iter().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        match self {
            V::Dict(d) => d.iter_mut().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// `d[key] = value`: replace in place, or append.
    pub fn set(&mut self, key: &str, value: V) {
        if let Some(slot) = self.get_mut(key) {
            *slot = value;
        } else if let V::Dict(d) = self {
            d.push((V::s(key), value));
        }
    }

    /// `d.get(key) or default`, as the truthy value.
    pub fn get_or<'a>(&'a self, key: &str) -> Option<&'a V> {
        self.get(key).filter(|v| v.truthy())
    }

    /// `x is hashable` for the value kinds a block can carry.
    pub fn hashable(&self) -> bool {
        !matches!(self, V::List(_) | V::Dict(_))
    }
}

/// Python `==` (numbers compare across bool/int/float, containers deeply).
impl PartialEq for V {
    fn eq(&self, other: &V) -> bool {
        fn num(v: &V) -> Option<f64> {
            match v {
                V::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
                V::Int(i) => Some(*i as f64),
                V::Float(f) => Some(*f),
                _ => None,
            }
        }
        match (self, other) {
            (V::None, V::None) => true,
            (V::Str(a), V::Str(b)) => a == b,
            (V::List(a), V::List(b)) => a == b,
            (V::Dict(a), V::Dict(b)) => {
                a.len() == b.len() && a.iter().all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2))
            }
            (V::Int(a), V::Int(b)) => a == b,
            (V::Bool(a), V::Bool(b)) => a == b,
            _ => match (num(self), num(other)) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            },
        }
    }
}

/// `for x in value` over `value or []`: a list yields items, a string its
/// characters, a dict its keys; a truthy number is a TypeError in Python.
pub fn iter_or_empty(v: Option<&V>) -> Result<Vec<V>, Crash> {
    match v {
        None => Ok(vec![]),
        Some(v) if !v.truthy() => Ok(vec![]),
        Some(V::List(l)) => Ok(l.clone()),
        Some(V::Str(s)) => Ok(s.chars().map(|c| V::Str(c.to_string())).collect()),
        Some(V::Dict(d)) => Ok(d.iter().map(|(k, _)| k.clone()).collect()),
        Some(other) => Err(Crash(format!("TypeError: '{}' object is not iterable", other.type_name()))),
    }
}

/// `needle in haystack` with a str needle.
pub fn py_in(needle: &str, hay: &V) -> Result<bool, Crash> {
    match hay {
        V::List(l) => Ok(l.iter().any(|x| x.as_str() == Some(needle))),
        V::Str(s) => Ok(s.contains(needle)),
        V::Dict(d) => Ok(d.iter().any(|(k, _)| k.as_str() == Some(needle))),
        other => Err(Crash(format!("TypeError: argument of type '{}' is not iterable", other.type_name()))),
    }
}

// ── repr / str ──────────────────────────────────────────────────────────────

/// `str.isprintable()` for one character. Exact for ASCII and Latin-1 and for
/// the format, separator and private-use ranges a block plausibly carries;
/// unassigned code points (category Cn) are not tabled and count as printable.
fn printable(c: char) -> bool {
    let u = c as u32;
    if u < 0x20 || (0x7f..0xa0).contains(&u) {
        return false;
    }
    if c == ' ' {
        return true;
    }
    let not = [
        (0xa0, 0xa0), (0xad, 0xad), (0x600, 0x605), (0x61c, 0x61c), (0x6dd, 0x6dd),
        (0x70f, 0x70f), (0x890, 0x891), (0x8e2, 0x8e2), (0x1680, 0x1680), (0x180e, 0x180e),
        (0x2000, 0x200f), (0x2028, 0x202f), (0x205f, 0x2064), (0x2066, 0x206f),
        (0x3000, 0x3000), (0xd800, 0xf8ff), (0xfeff, 0xfeff), (0xfff9, 0xfffb),
        (0x110bd, 0x110bd), (0x110cd, 0x110cd), (0x13430, 0x1343f), (0x1bca0, 0x1bca3),
        (0x1d173, 0x1d17a), (0xe0001, 0xe0001), (0xe0020, 0xe007f), (0xf0000, 0x10ffff),
    ];
    !not.iter().any(|(a, b)| (*a..=*b).contains(&u))
}

pub fn repr_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if printable(c) => out.push(c),
            c => {
                let u = c as u32;
                if u <= 0xff {
                    let _ = write!(out, "\\x{:02x}", u);
                } else if u <= 0xffff {
                    let _ = write!(out, "\\u{:04x}", u);
                } else {
                    let _ = write!(out, "\\U{:08x}", u);
                }
            }
        }
    }
    out.push(quote);
    out
}

/// `float.__repr__`: the shortest round-trip digits, in Python's layout
/// (scientific below 1e-4 and from 1e16 on).
pub fn repr_float(f: f64) -> String {
    if f.is_nan() {
        return "nan".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // Rust's {:e} is the shortest round-trip form: d[.ddd]e[-]x.
    let e = format!("{:e}", f.abs());
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let sign = if f < 0.0 { "-" } else { "" };
    let n = digits.len() as i32;
    let body = if (-4..16).contains(&exp) {
        if exp >= 0 {
            let int_len = exp + 1;
            if n <= int_len {
                format!("{}{}.0", digits, "0".repeat((int_len - n) as usize))
            } else {
                format!("{}.{}", &digits[..int_len as usize], &digits[int_len as usize..])
            }
        } else {
            format!("0.{}{}", "0".repeat((-exp - 1) as usize), digits)
        }
    } else {
        let m = if n > 1 { format!("{}.{}", &digits[..1], &digits[1..]) } else { digits.clone() };
        format!("{}e{}{:02}", m, if exp < 0 { "-" } else { "+" }, exp.abs())
    };
    format!("{}{}", sign, body)
}

pub fn repr(v: &V) -> String {
    match v {
        V::None => "None".into(),
        V::Bool(true) => "True".into(),
        V::Bool(false) => "False".into(),
        V::Int(i) => i.to_string(),
        V::Float(f) => repr_float(*f),
        V::Str(s) => repr_str(s),
        V::List(l) => format!("[{}]", l.iter().map(repr).collect::<Vec<_>>().join(", ")),
        V::Dict(d) => format!(
            "{{{}}}",
            d.iter().map(|(k, v)| format!("{}: {}", repr(k), repr(v))).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// `"%s" % v`
pub fn py_str(v: &V) -> String {
    match v {
        V::Str(s) => s.clone(),
        other => repr(other),
    }
}

// ── json.dumps ──────────────────────────────────────────────────────────────

fn json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    let _ = write!(out, "\\u{:04x}", unit);
                }
            }
        }
    }
    out.push('"');
}

fn json_key(k: &V) -> Result<String, Crash> {
    Ok(match k {
        V::Str(s) => s.clone(),
        V::Bool(true) => "true".into(),
        V::Bool(false) => "false".into(),
        V::None => "null".into(),
        V::Float(f) => json_float(*f),
        V::Int(i) => i.to_string(),
        other => return Err(Crash(format!("TypeError: keys must be str, int, float, bool or None, not {}", other.type_name()))),
    })
}

fn json_float(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else {
        repr_float(f)
    }
}

/// `json.dumps(v, indent=..., separators=...)` with ensure_ascii and keys in
/// insertion order (no sort_keys), as CPython writes it.
pub struct Dumps {
    pub indent: Option<usize>,
    pub item_sep: &'static str,
    pub key_sep: &'static str,
}

/// `json.dumps(v, indent=1)`: the trend file.
pub const INDENT1: Dumps = Dumps { indent: Some(1), item_sep: ",", key_sep: ": " };
/// `json.dumps(v, separators=(",", ":"))`: the run JSON and the harness.
pub const COMPACT: Dumps = Dumps { indent: None, item_sep: ",", key_sep: ":" };

impl Dumps {
    pub fn dumps(&self, v: &V) -> Result<String, Crash> {
        let mut out = String::new();
        self.into(v, 0, &mut out)?;
        Ok(out)
    }

    fn nl(&self, level: usize, out: &mut String) {
        if let Some(n) = self.indent {
            out.push('\n');
            out.push_str(&" ".repeat(n * level));
        }
    }

    fn into(&self, v: &V, level: usize, out: &mut String) -> Result<(), Crash> {
        match v {
            V::None => out.push_str("null"),
            V::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            V::Int(i) => out.push_str(&i.to_string()),
            V::Float(f) => out.push_str(&json_float(*f)),
            V::Str(s) => json_str(s, out),
            V::List(l) => {
                if l.is_empty() {
                    out.push_str("[]");
                    return Ok(());
                }
                out.push('[');
                for (n, x) in l.iter().enumerate() {
                    if n > 0 {
                        out.push_str(self.item_sep);
                    }
                    self.nl(level + 1, out);
                    self.into(x, level + 1, out)?;
                }
                self.nl(level, out);
                out.push(']');
            }
            V::Dict(d) => {
                if d.is_empty() {
                    out.push_str("{}");
                    return Ok(());
                }
                out.push('{');
                for (n, (k, x)) in d.iter().enumerate() {
                    if n > 0 {
                        out.push_str(self.item_sep);
                    }
                    self.nl(level + 1, out);
                    json_str(&json_key(k)?, out);
                    out.push_str(self.key_sep);
                    self.into(x, level + 1, out)?;
                }
                self.nl(level, out);
                out.push('}');
            }
        }
        Ok(())
    }
}

// ── ordering, as Python's `<` ───────────────────────────────────────────────

fn num(v: &V) -> Option<f64> {
    match v {
        V::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        V::Int(i) => Some(*i as f64),
        V::Float(f) => Some(*f),
        _ => None,
    }
}

/// `a < b` ordering for the values the tool sorts (str, numbers, lists).
/// Any other pairing is Python's TypeError.
pub fn py_cmp(a: &V, b: &V) -> Result<std::cmp::Ordering, Crash> {
    use std::cmp::Ordering;
    match (a, b) {
        (V::Str(x), V::Str(y)) => Ok(x.cmp(y)),
        (V::Int(x), V::Int(y)) => Ok(x.cmp(y)),
        (V::List(x), V::List(y)) => {
            for (p, q) in x.iter().zip(y.iter()) {
                if p != q {
                    return py_cmp(p, q);
                }
            }
            Ok(x.len().cmp(&y.len()))
        }
        _ => match (num(a), num(b)) {
            (Some(x), Some(y)) => Ok(x.partial_cmp(&y).unwrap_or(Ordering::Equal)),
            _ => Err(Crash(format!(
                "TypeError: '<' not supported between instances of '{}' and '{}'",
                a.type_name(),
                b.type_name()
            ))),
        },
    }
}

/// `sorted(xs)`: stable; a TypeError when two items cannot be ordered.
pub fn py_sorted(mut xs: Vec<V>) -> Result<Vec<V>, Crash> {
    for w in xs.windows(2) {
        py_cmp(&w[0], &w[1])?;
    }
    for x in xs.iter().skip(1) {
        py_cmp(&xs[0], x)?;
    }
    let mut err = None;
    xs.sort_by(|a, b| match py_cmp(a, b) {
        Ok(o) => o,
        Err(e) => {
            err.get_or_insert(e);
            std::cmp::Ordering::Equal
        }
    });
    match err {
        Some(e) => Err(e),
        None => Ok(xs),
    }
}

/// `hash(x)` succeeds: lists and dicts are unhashable.
pub fn check_hashable(v: &V) -> Result<(), Crash> {
    if v.hashable() {
        Ok(())
    } else {
        Err(Crash(format!("TypeError: unhashable type: '{}'", v.type_name())))
    }
}

/// `d[key]` with a str key: KeyError when absent, TypeError on a non-dict.
pub fn item<'a>(d: &'a V, key: &str) -> Result<&'a V, Crash> {
    match d {
        V::Dict(_) => d.get(key).ok_or_else(|| Crash(format!("KeyError: {}", repr_str(key)))),
        V::List(_) => Err(Crash("TypeError: list indices must be integers or slices, not str".into())),
        V::Str(_) => Err(Crash("TypeError: string indices must be integers".into())),
        other => Err(Crash(format!("TypeError: '{}' object is not subscriptable", other.type_name()))),
    }
}

/// `d.get(key)` on something that must be a dict (AttributeError otherwise).
pub fn dget<'a>(d: &'a V, key: &str) -> Result<Option<&'a V>, Crash> {
    match d {
        V::Dict(_) => Ok(d.get(key)),
        other => Err(Crash(format!("AttributeError: '{}' object has no attribute 'get'", other.type_name()))),
    }
}

/// `for x in v`: items of a list, characters of a str, keys of a dict.
pub fn py_iter(v: &V) -> Result<Vec<V>, Crash> {
    match v {
        V::List(l) => Ok(l.clone()),
        V::Str(s) => Ok(s.chars().map(|c| V::Str(c.to_string())).collect()),
        V::Dict(d) => Ok(d.iter().map(|(k, _)| k.clone()).collect()),
        other => Err(Crash(format!("TypeError: '{}' object is not iterable", other.type_name()))),
    }
}

/// `str(v) if v else ""`, i.e. `str(d.get(k) or "")`.
pub fn str_or_empty(v: Option<&V>) -> String {
    match v {
        Some(x) if x.truthy() => py_str(x),
        _ => String::new(),
    }
}

/// `len(x)` for the values the tool measures.
pub fn py_len(v: &V) -> Result<usize, Crash> {
    match v {
        V::List(l) => Ok(l.len()),
        V::Dict(d) => Ok(d.len()),
        V::Str(s) => Ok(s.chars().count()),
        other => Err(Crash(format!("TypeError: object of type '{}' has no len()", other.type_name()))),
    }
}

/// `dict(x)`: a copy of a dict, or a dict built from pairs.
pub fn py_dict(v: &V) -> Result<V, Crash> {
    match v {
        V::Dict(_) => Ok(v.clone()),
        other => {
            let mut out = V::Dict(vec![]);
            for item in py_iter(other)? {
                let pair = py_iter(&item)?;
                if pair.len() != 2 {
                    return Err(Crash("ValueError: dictionary update sequence element has wrong length".into()));
                }
                check_hashable(&pair[0])?;
                dict_set(&mut out, pair[0].clone(), pair[1].clone());
            }
            Ok(out)
        }
    }
}

/// `d[k] = v` with any hashable key (Python equality, so 1 == 1.0 == True).
pub fn dict_set(d: &mut V, k: V, v: V) {
    if let V::Dict(items) = d {
        if let Some(slot) = items.iter_mut().find(|(x, _)| *x == k) {
            slot.1 = v;
        } else {
            items.push((k, v));
        }
    }
}

/// `k in d` with any key.
pub fn dict_has(d: &V, k: &V) -> bool {
    match d {
        V::Dict(items) => items.iter().any(|(x, _)| x == k),
        _ => false,
    }
}

pub fn dict(items: Vec<(&str, V)>) -> V {
    V::Dict(items.into_iter().map(|(k, v)| (V::s(k), v)).collect())
}

pub fn list_of_str(xs: &[String]) -> V {
    V::List(xs.iter().map(|x| V::Str(x.clone())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_repr_matches_python() {
        for (f, want) in [
            (0.2, "0.2"), (1.0, "1.0"), (1e16, "1e+16"), (1.5e16, "1.5e+16"), (123456789012345.6, "123456789012345.6"),
            (0.0001, "0.0001"), (0.00001, "1e-05"), (1.25e-7, "1.25e-07"), (-2.5, "-2.5"), (1e22, "1e+22"),
            (100.0, "100.0"), (9999999999999998.0, "9999999999999998.0"),
        ] {
            assert_eq!(repr_float(f), want, "{}", f);
        }
    }

    #[test]
    fn str_repr_matches_python() {
        assert_eq!(repr_str("a"), "'a'");
        assert_eq!(repr_str("it's"), "\"it's\"");
        assert_eq!(repr_str("'\""), "'\\'\"'");
        assert_eq!(repr_str("a\nb\x01\u{a0}é\u{2028}"), "'a\\nb\\x01\\xa0é\\u2028'");
    }
}
