//! Statistics (wilson, rate, fmt_rate), timestamps (ts) and commit
//! classification (change_type, _norm_model, is_bot, model_class,
//! session_links), with the script's regular expressions written out as
//! matchers that keep `re`'s semantics (leftmost, greedy, non-overlapping
//! findall, Unicode \w \d \s).

use crate::pyval::{dict, Crash, V};
use crate::text::{self, eq_ignore_case, is_digit, is_space, is_word};
use std::collections::BTreeSet;

pub const Z95: f64 = 1.959963984540054;

// ── statistics ──────────────────────────────────────────────────────────────

/// Wilson score interval for k successes in n trials, or None for n == 0.
/// k > n is math.sqrt's domain error, as in the script.
pub fn wilson(k: i128, n: i128) -> Result<Option<(f64, f64)>, Crash> {
    if n <= 0 {
        return Ok(None);
    }
    let z = Z95;
    let nf = n as f64;
    let p = k as f64 / nf;
    let d = 1.0 + z * z / nf;
    let c = (p + z * z / ((2 * n) as f64)) / d;
    let arg = p * (1.0 - p) / nf + z * z / ((4 * n * n) as f64);
    if arg < 0.0 {
        return Err(Crash("ValueError: math domain error".into()));
    }
    let h = z * arg.sqrt() / d;
    let lo = c - h;
    let hi = c + h;
    // max(0.0, lo) and min(1.0, hi) return the first argument on a tie.
    Ok(Some((if lo > 0.0 { lo } else { 0.0 }, if hi < 1.0 { hi } else { 1.0 })))
}

/// `round(x, nd)`: correctly rounded, ties to even on the exact binary value.
pub fn py_round(x: f64, nd: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{:.*}", nd, x).parse().unwrap_or(x)
}

/// `100 * k / n` as Python computes it: an exact int over an int, rounded once.
fn per100(k: i128, n: i128) -> f64 {
    (100 * k) as f64 / n as f64
}

pub fn rate(k: i128, n: i128) -> Result<V, Crash> {
    Ok(match wilson(k, n)? {
        None => dict(vec![("k", V::Int(k)), ("n", V::Int(n)), ("per100", V::None), ("lo", V::None), ("hi", V::None)]),
        Some((lo, hi)) => dict(vec![
            ("k", V::Int(k)),
            ("n", V::Int(n)),
            ("per100", V::Float(py_round(per100(k, n), 4))),
            ("lo", V::Float(py_round(100.0 * lo, 4))),
            ("hi", V::Float(py_round(100.0 * hi, 4))),
        ]),
    })
}

/// `f"{x:.1f}"` for an int or a float.
fn f1(v: &V) -> Result<String, Crash> {
    match v {
        V::Float(f) => Ok(format!("{:.1}", f)),
        V::Int(i) => Ok(format!("{:.1}", *i as f64)),
        V::Bool(b) => Ok(if *b { "1.0".into() } else { "0.0".into() }),
        other => Err(Crash(format!("ValueError: Unknown format code 'f' for object of type '{}'", other.type_name()))),
    }
}

pub fn fmt_rate(r: &V) -> Result<String, Crash> {
    use crate::pyval::{item, py_str};
    let p = item(r, "per100")?;
    if matches!(p, V::None) {
        return Ok("n/a (n=0)".into());
    }
    Ok(format!(
        "{} [{}, {}] ({}/{})",
        f1(p)?,
        f1(item(r, "lo")?)?,
        f1(item(r, "hi")?)?,
        py_str(item(r, "k")?),
        py_str(item(r, "n")?)
    ))
}

// ── timestamps ──────────────────────────────────────────────────────────────

/// A parsed `datetime.fromisoformat(iso.replace("Z", "+00:00"))`: microseconds
/// since the epoch (UTC when aware, wall clock when naive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ts {
    pub micros: i128,
    pub aware: bool,
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn month_days(y: i64, m: u32) -> u32 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn bad(iso: &str) -> Crash {
    Crash(format!("ValueError: Invalid isoformat string: {}", crate::pyval::repr_str(iso)))
}

fn num_at(b: &[u8], i: usize, n: usize) -> Option<i64> {
    let s = b.get(i..i + n)?;
    if !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(s).ok()?.parse().ok()
}

/// `ts(iso)`: the ISO forms git (%cI) and GitHub write, and the forms
/// Python 3.9's `fromisoformat` reads: a date, optionally `T` or a space and
/// HH[:MM[:SS[.ffffff]]], optionally +HH:MM[:SS] (Z means +00:00).
pub fn ts(iso: &str) -> Result<Ts, Crash> {
    let s = iso.replace('Z', "+00:00");
    let b = s.as_bytes();
    let err = || bad(&s);
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(err());
    }
    let y = num_at(b, 0, 4).ok_or_else(err)?;
    let mo = num_at(b, 5, 2).ok_or_else(err)?;
    let d = num_at(b, 8, 2).ok_or_else(err)?;
    if !(1..=12).contains(&mo) || d < 1 || d > month_days(y, mo as u32) as i64 || y < 1 {
        return Err(err());
    }
    let mut micros: i128 = days_from_civil(y, mo, d) as i128 * 86_400_000_000;
    if b.len() == 10 {
        return Ok(Ts { micros, aware: false });
    }
    if b[10] != b'T' && b[10] != b' ' {
        return Err(err());
    }
    let rest = &s[11..];
    let (time, off) = match rest.find(['+', '-']) {
        Some(i) => (&rest[..i], Some(&rest[i..])),
        None => (rest, None),
    };
    let tb = time.as_bytes();
    let (mut mi, mut se, mut us) = (0i64, 0i64, 0i64);
    match tb.len() {
        2 | 5 | 8 => {}
        n if n > 9 && tb[8] == b'.' && (n == 12 || n == 15) => {}
        _ => return Err(err()),
    }
    let h = num_at(tb, 0, 2).ok_or_else(err)?;
    if tb.len() >= 5 {
        if tb[2] != b':' {
            return Err(err());
        }
        mi = num_at(tb, 3, 2).ok_or_else(err)?;
    }
    if tb.len() >= 8 {
        if tb[5] != b':' {
            return Err(err());
        }
        se = num_at(tb, 6, 2).ok_or_else(err)?;
    }
    if tb.len() > 9 {
        let frac = &time[9..];
        let v: i64 = num_at(tb, 9, frac.len()).ok_or_else(err)?;
        us = if frac.len() == 3 { v * 1000 } else { v };
    }
    if h > 23 || mi > 59 || se > 59 {
        return Err(err());
    }
    micros += (((h * 60 + mi) * 60 + se) * 1_000_000 + us) as i128;
    let Some(off) = off else {
        return Ok(Ts { micros, aware: false });
    };
    let ob = off.as_bytes();
    let sign: i128 = if ob[0] == b'-' { -1 } else { 1 };
    let (oh, om, os) = match ob.len() {
        6 if ob[3] == b':' => (num_at(ob, 1, 2), num_at(ob, 4, 2), Some(0)),
        9 if ob[3] == b':' && ob[6] == b':' => (num_at(ob, 1, 2), num_at(ob, 4, 2), num_at(ob, 7, 2)),
        _ => return Err(err()),
    };
    let (oh, om, os) = (oh.ok_or_else(err)?, om.ok_or_else(err)?, os.ok_or_else(err)?);
    if oh > 23 || om > 59 || os > 59 {
        return Err(err());
    }
    micros -= sign * (((oh * 60 + om) * 60 + os) as i128) * 1_000_000;
    Ok(Ts { micros, aware: true })
}

fn mixed() -> Crash {
    Crash("TypeError: can't compare offset-naive and offset-aware datetimes".into())
}

/// `a < b` for two parsed timestamps.
pub fn ts_lt(a: Ts, b: Ts) -> Result<bool, Crash> {
    if a.aware != b.aware {
        return Err(mixed());
    }
    Ok(a.micros < b.micros)
}

/// `(a - b).days`
pub fn ts_days(a: Ts, b: Ts) -> Result<i128, Crash> {
    if a.aware != b.aware {
        return Err(Crash("TypeError: can't subtract offset-naive and offset-aware datetimes".into()));
    }
    Ok((a.micros - b.micros).div_euclid(86_400_000_000))
}

// ── patterns ────────────────────────────────────────────────────────────────

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn lit_at(c: &[char], i: usize, lit: &str, icase: bool) -> Option<usize> {
    let mut j = i;
    for l in lit.chars() {
        let x = *c.get(j)?;
        if !(x == l || (icase && eq_ignore_case(l, x))) {
            return None;
        }
        j += 1;
    }
    Some(j)
}

/// CONV `^(\w+)(\([^)]*\))?!?:` on the subject: the type word.
fn conv_word(subject: &str) -> Option<String> {
    let c = chars(subject);
    let mut i = 0;
    while i < c.len() && is_word(c[i]) {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let word: String = c[..i].iter().collect();
    let mut j = i;
    if c.get(j) == Some(&'(') {
        if let Some(close) = c[j + 1..].iter().position(|x| *x == ')') {
            let k = j + 1 + close + 1;
            let mut t = k;
            if c.get(t) == Some(&'!') {
                t += 1;
            }
            if c.get(t) == Some(&':') {
                return Some(word);
            }
        }
        return None;
    }
    if c.get(j) == Some(&'!') {
        j += 1;
    }
    if c.get(j) == Some(&':') {
        Some(word)
    } else {
        None
    }
}

pub const KNOWN_TYPES: [&str; 11] =
    ["feat", "fix", "docs", "ci", "chore", "refactor", "test", "build", "perf", "revert", "style"];

pub fn change_type(subject: &str) -> String {
    if subject.starts_with("Revert ") {
        return "revert".into();
    }
    match conv_word(subject) {
        None => "non-conventional".into(),
        Some(w) => {
            let t = text::lower(&w);
            if KNOWN_TYPES.contains(&t.as_str()) {
                t
            } else {
                "other".into()
            }
        }
    }
}

/// PR_SUBJ `\(#(\d+)\)\s*$` searched in a subject (one line, no newline).
pub fn pr_subj(subject: &str) -> Option<String> {
    let c = chars(subject);
    // leftmost match: try every "(#" in order
    for i in 0..c.len() {
        if c[i] != '(' || c.get(i + 1) != Some(&'#') {
            continue;
        }
        let mut j = i + 2;
        while j < c.len() && is_digit(c[j]) {
            j += 1;
        }
        if j == i + 2 || c.get(j) != Some(&')') {
            continue;
        }
        // \s*$: everything after the ")" is whitespace ("$" before a final
        // "\n" is covered, "\n" being whitespace)
        if c[j + 1..].iter().all(|x| is_space(*x)) {
            return Some(c[i + 2..j].iter().collect());
        }
    }
    None
}

/// PR_MERGE `^Merge pull request #(\d+)`.
pub fn pr_merge(subject: &str) -> Option<String> {
    let rest = subject.strip_prefix("Merge pull request #")?;
    let d: String = rest.chars().take_while(|c| is_digit(*c)).collect();
    if d.is_empty() {
        None
    } else {
        Some(d)
    }
}

/// CO_CLAUDE `(?im)^\s*co-authored-by:\s*claude\b([^<\n]*)<`, findall.
pub fn co_claude(msg: &str) -> Vec<String> {
    let c = chars(msg);
    let mut out = vec![];
    let mut p = 0;
    while p <= c.len() {
        if !(p == 0 || c[p - 1] == '\n') {
            p += 1;
            continue;
        }
        let try_at = |p: usize| -> Option<(String, usize)> {
            let mut i = p;
            while i < c.len() && is_space(c[i]) {
                i += 1;
            }
            let mut i = lit_at(&c, i, "co-authored-by:", true)?;
            while i < c.len() && is_space(c[i]) {
                i += 1;
            }
            let i = lit_at(&c, i, "claude", true)?;
            if i < c.len() && is_word(c[i]) {
                return None;
            }
            let mut j = i;
            while j < c.len() && c[j] != '<' && c[j] != '\n' {
                j += 1;
            }
            if c.get(j) == Some(&'<') {
                Some((c[i..j].iter().collect(), j + 1))
            } else {
                None
            }
        };
        match try_at(p) {
            Some((g, end)) => {
                out.push(g);
                p = end;
            }
            None => p += 1,
        }
    }
    out
}

const SESSION_PREFIX: &str = "https://claude.ai/code/session_";

/// SESSION `https://claude\.ai/code/session_[A-Za-z0-9]+`, findall.
pub fn sessions_in(msg: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = msg;
    while let Some(i) = rest.find(SESSION_PREFIX) {
        let after = &rest[i + SESSION_PREFIX.len()..];
        let n = after.bytes().take_while(u8::is_ascii_alphanumeric).count();
        if n > 0 {
            out.push(rest[i..i + SESSION_PREFIX.len() + n].to_string());
            rest = &after[n..];
        } else {
            rest = &rest[i + 1..];
        }
    }
    out
}

/// GENERATED `(?i)generated with \[?claude code`, search.
pub fn generated(msg: &str) -> bool {
    let c = chars(msg);
    (0..c.len()).any(|i| {
        lit_at(&c, i, "generated with ", true)
            .map(|j| if c.get(j) == Some(&'[') { j + 1 } else { j })
            .and_then(|j| lit_at(&c, j, "claude code", true))
            .is_some()
    })
}

/// REVERTS `This reverts commit ([0-9a-f]{7,40})`, findall.
pub fn reverts(msg: &str) -> Vec<String> {
    const P: &str = "This reverts commit ";
    let mut out = vec![];
    let mut rest = msg;
    while let Some(i) = rest.find(P) {
        let after = &rest[i + P.len()..];
        let n = after.bytes().take_while(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')).count().min(40);
        if n >= 7 {
            out.push(after[..n].to_string());
            rest = &after[n..];
        } else {
            rest = &rest[i + 1..];
        }
    }
    out
}

/// REVERT_SUBJ `^Revert "(.+)"` matched on a first line.
pub fn revert_subj(line: &str) -> Option<String> {
    let rest = line.strip_prefix("Revert \"")?;
    let c = chars(rest);
    // `.` stops at "\n"; the greedy group ends at the last quote before it
    let lim = c.iter().position(|x| *x == '\n').unwrap_or(c.len());
    let q = c[..lim].iter().rposition(|x| *x == '"')?;
    if q == 0 {
        return None; // `.+` needs one character
    }
    Some(c[..q].iter().collect())
}

/// PR_REF `(?<![\w/])#(\d+)\b`, findall, as ints.
pub fn pr_refs(line: &str) -> Result<Vec<i128>, Crash> {
    let c = chars(line);
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if c[i] == '#' && (i == 0 || !(is_word(c[i - 1]) || c[i - 1] == '/')) {
            let mut j = i + 1;
            while j < c.len() && is_digit(c[j]) {
                j += 1;
            }
            if j > i + 1 && (j == c.len() || !is_word(c[j])) {
                let d: String = c[i + 1..j].iter().collect();
                out.push(text::int_of_digits(&d)?);
                i = j;
                continue;
            }
        }
        i += 1;
    }
    Ok(out)
}

/// GH_PR_URL `^https://github\.com/pulseengine/[\w.-]+/pull/\d+$`, match.
pub fn gh_pr_url(s: &str) -> bool {
    fn full(s: &str) -> bool {
        let Some(rest) = s.strip_prefix("https://github.com/pulseengine/") else {
            return false;
        };
        let c: Vec<char> = rest.chars().collect();
        let n = c.iter().take_while(|x| is_word(**x) || **x == '.' || **x == '-').count();
        if n == 0 {
            return false;
        }
        let tail: String = c[n..].iter().collect();
        match tail.strip_prefix("/pull/") {
            Some(d) => !d.is_empty() && d.chars().all(is_digit),
            None => false,
        }
    }
    full(s) || s.strip_suffix('\n').is_some_and(full)
}

/// URL `https://\S+`, search.
pub fn has_url(s: &str) -> bool {
    let mut rest = s;
    while let Some(i) = rest.find("https://") {
        let after = &rest[i + 8..];
        if after.chars().next().is_some_and(|c| !is_space(c)) {
            return true;
        }
        rest = &rest[i + 1..];
    }
    false
}

// ── commit classification ───────────────────────────────────────────────────

pub fn norm_model(s: &str) -> String {
    // re.sub(r"\([^)]*\)", "", s)
    let c = chars(s);
    let mut kept = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '(' {
            if let Some(close) = c[i + 1..].iter().position(|x| *x == ')') {
                i = i + 1 + close + 1;
                continue;
            }
        }
        kept.push(c[i]);
        i += 1;
    }
    let low = text::lower(text::strip(&kept));
    // re.sub(r"\s+", "-", s)
    let mut out = String::new();
    let mut in_ws = false;
    for ch in low.chars() {
        if is_space(ch) {
            if !in_ws {
                out.push('-');
            }
            in_ws = true;
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

pub fn is_bot(name: &str, email: &str) -> bool {
    name.ends_with("[bot]") || email.contains("[bot]@") || email.contains("dependabot") || email.contains("renovate")
}

/// messages: commit bodies; authors: (name, email) pairs of the unit.
pub fn model_class(messages: &[String], authors: &[(String, String)]) -> String {
    if !authors.is_empty() && authors.iter().all(|(n, e)| is_bot(n, e)) {
        return "bot".into();
    }
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut agent = false;
    for m in messages {
        for g in co_claude(m) {
            agent = true;
            let s = norm_model(&g);
            if !s.is_empty() {
                named.insert(s);
            }
        }
        if !sessions_in(m).is_empty() || generated(m) {
            agent = true;
        }
    }
    if authors.iter().any(|(_, e)| text::lower(e).ends_with("anthropic.com")) {
        agent = true;
    }
    if named.len() > 1 {
        return "mixed".into();
    }
    if let Some(n) = named.into_iter().next() {
        return format!("claude-{}", n);
    }
    if agent { "claude-unnamed" } else { "human-only" }.into()
}

pub fn session_links(messages: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in messages {
        for s in sessions_in(m) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns() {
        assert_eq!(pr_subj("feat: x (#12)"), Some("12".into()));
        assert_eq!(pr_subj("feat: x (#12) "), Some("12".into()));
        assert_eq!(pr_subj("feat: x (#12) y"), None);
        assert_eq!(pr_refs("see #1, a/#2, x#3, #4a, (#5)").unwrap(), vec![1, 5]);
        assert_eq!(co_claude("x\n\nCo-Authored-By: Claude Opus 4.8 (1M context) <a@b>"), vec![" Opus 4.8 (1M context) "]);
        assert_eq!(norm_model(" Opus 4.8 (1M context) "), "opus-4.8");
        assert_eq!(revert_subj("Revert \"a \"b\"\" (#3)"), Some("a \"b\"".into()));
        assert!(gh_pr_url("https://github.com/pulseengine/r/pull/2\n"));
        assert!(!gh_pr_url("https://github.com/pulseengine/r/pull/2\n\n"));
        assert!(has_url("x https://a"));
        assert!(!has_url("https:// a"));
        assert_eq!(change_type("feat(x)!: y"), "feat");
        assert_eq!(change_type("Update readme"), "non-conventional");
    }
}
