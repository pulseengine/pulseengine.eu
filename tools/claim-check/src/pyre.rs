//! Python `re` patterns, run on fancy-regex.
//!
//! claims.yaml holds Python patterns, and the real ones use lookahead and
//! lookbehind, so the engine is fancy-regex (backtracking, leftmost-first,
//! the same match order as CPython's sre). The pattern is translated first,
//! so that each construct means what it means in Python 3.14:
//!
//! - `\s` is `str.isspace()`: Rust's White_Space plus U+001C..U+001F
//! - `\w` is `str.isalnum()` or `_`: letters and numbers (`\p{L}\p{N}_`), not
//!   Rust's marks and connector punctuation; `\b` and `\B` follow it
//! - `\d` is `\p{Nd}` in both; under `(?a)` all of these are ASCII
//! - `$` without MULTILINE also matches before a final newline; `^` and `$`
//!   are emitted explicitly, so no Rust `m` flag is involved
//! - `\Z` and `\z` are end of text; `\0`, `\012` are octal; `\x`, `\u`, `\U`
//!   take exactly 2, 4 and 8 hex digits; other ASCII letters are errors
//! - `{` is a literal unless it forms a quantifier; `{,n}` is `{0,n}`
//! - in a class, `[` is a literal and `\b` is a backspace; every member is
//!   emitted as an escaped code point, so Rust's nested classes and `&&`,
//!   `--`, `~~` never trigger
//! - global flags apply to the whole pattern and only at its start;
//!   `(?x)` whitespace and comments are dropped here
//! - IGNORECASE: `i`, `I`, `İ` and `ı` match each other, as in sre
//!
//! Matching: `findall` and `search` iterate as sre does since 3.7: an empty
//! match right after a non-empty one is kept, and after an empty match at p
//! the next match may still start at p if it is not empty (`|a` and `.*?`
//! prefer the empty match first; see `Re::nonempty_at`).
//!
//! Known limits, each pinned by the equivalence test: `\N{...}` is refused;
//! a group repeated by a bounded quantifier whose last iteration matches
//! empty (`(a*?){,2}`) keeps its previous value where sre records the empty
//! one (spans and counts agree); a lookbehind wider than 64 characters at the
//! first character of a must-advance retry sees a shortened context.

use crate::pyval::{Crash, V};
use fancy_regex::{Regex, RegexBuilder};
use std::cell::RefCell;
use std::collections::HashMap;

const W_UNI: &str = "\\p{L}\\p{N}_";
const W_ASCII: &str = "0-9A-Za-z_";
const S_UNI: &str = "\\s\\x{1C}-\\x{1F}";
const S_ASCII: &str = "\\t\\n\\x{B}\\x{C}\\r\\x{20}";
const I_FAMILY: [char; 4] = ['i', 'I', '\u{130}', '\u{131}'];

#[derive(Clone, Copy, Default)]
struct Flags {
    i: bool,
    m: bool,
    s: bool,
    x: bool,
    a: bool,
}

fn err(msg: &str) -> String {
    format!("re.error: {}", msg)
}

fn hex(c: u32) -> String {
    format!("\\x{{{:X}}}", c)
}

struct T<'a> {
    p: &'a [char],
    i: usize,
}

impl T<'_> {
    fn peek(&self) -> Option<char> {
        self.p.get(self.i).copied()
    }
    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.i += 1;
        }
        c
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn hexdigits(&mut self, n: usize) -> Result<u32, String> {
        let mut s = String::new();
        while s.len() < n {
            match self.peek() {
                Some(c) if c.is_ascii_hexdigit() => {
                    s.push(c);
                    self.i += 1;
                }
                _ => break,
            }
        }
        if s.len() != n {
            return Err(err("incomplete escape"));
        }
        u32::from_str_radix(&s, 16).map_err(|_| err("bad escape"))
    }
    fn octdigits(&mut self, first: char, max_more: usize) -> u32 {
        let mut s = first.to_string();
        while s.len() < max_more + 1 {
            match self.peek() {
                Some(c) if ('0'..='7').contains(&c) => {
                    s.push(c);
                    self.i += 1;
                }
                _ => break,
            }
        }
        u32::from_str_radix(&s, 8).unwrap_or(0)
    }
}

enum Item {
    Lit(u32),
    Range(u32, u32),
    Cat(String),
}

fn categories(c: char, a: bool) -> Option<(String, String)> {
    // (outside a class, inside a class)
    let (w, s) = if a { (W_ASCII, S_ASCII) } else { (W_UNI, S_UNI) };
    let d = if a { "0-9" } else { "\\d" };
    Some(match c {
        'd' => (format!("[{}]", d), d.to_string()),
        'D' => (format!("[^{}]", d), format!("[^{}]", d)),
        's' => (format!("[{}]", s), s.to_string()),
        'S' => (format!("[^{}]", s), format!("[^{}]", s)),
        'w' => (format!("[{}]", w), w.to_string()),
        'W' => (format!("[^{}]", w), format!("[^{}]", w)),
        _ => return None,
    })
}

fn char_of(u: u32) -> Result<char, String> {
    char::from_u32(u).ok_or_else(|| err("bad character code"))
}

/// A class escape (`_class_escape`): a literal or a category.
fn class_escape(t: &mut T, f: Flags) -> Result<Item, String> {
    let c = t.next().ok_or_else(|| err("bad escape (end of pattern)"))?;
    if let Some((_, inside)) = categories(c, f.a) {
        return Ok(Item::Cat(inside));
    }
    Ok(Item::Lit(match c {
        'a' => 7,
        'b' => 8,
        'f' => 0xC,
        'n' => 0xA,
        'r' => 0xD,
        't' => 9,
        'v' => 0xB,
        '\\' => '\\' as u32,
        'x' => t.hexdigits(2)?,
        'u' => t.hexdigits(4)?,
        'U' => {
            let u = t.hexdigits(8)?;
            char_of(u)?;
            u
        }
        'N' => return Err(err("\\N{...} is not supported by this port")),
        '0'..='7' => {
            let v = t.octdigits(c, 2);
            if v > 0o377 {
                return Err(err("octal escape value outside of range 0-0o377"));
            }
            v
        }
        c if c.is_ascii_alphanumeric() => return Err(err(&format!("bad escape \\{}", c))),
        c => c as u32,
    }))
}

fn i_family(u: u32) -> bool {
    I_FAMILY.iter().any(|c| *c as u32 == u)
}

fn class(t: &mut T, f: Flags) -> Result<String, String> {
    let negate = t.eat('^');
    let mut items: Vec<Item> = vec![];
    loop {
        let c = t.next().ok_or_else(|| err("unterminated character set"))?;
        if c == ']' && !items.is_empty() {
            break;
        }
        let code1 = if c == '\\' { class_escape(t, f)? } else { Item::Lit(c as u32) };
        if t.eat('-') {
            let that = t.next().ok_or_else(|| err("unterminated character set"))?;
            if that == ']' {
                items.push(code1);
                items.push(Item::Lit('-' as u32));
                break;
            }
            let code2 = if that == '\\' { class_escape(t, f)? } else { Item::Lit(that as u32) };
            match (code1, code2) {
                (Item::Lit(lo), Item::Lit(hi)) => {
                    if hi < lo {
                        return Err(err("bad character range"));
                    }
                    items.push(Item::Range(lo, hi));
                }
                _ => return Err(err("bad character range")),
            }
        } else {
            items.push(code1);
        }
    }
    let mut out = String::from("[");
    if negate {
        out.push('^');
    }
    let mut add_i = false;
    for it in &items {
        match it {
            Item::Lit(u) => {
                out.push_str(&hex(*u));
                add_i |= f.i && i_family(*u);
            }
            Item::Range(lo, hi) => {
                out.push_str(&format!("{}-{}", hex(*lo), hex(*hi)));
                add_i |= f.i && I_FAMILY.iter().any(|c| (*lo..=*hi).contains(&(*c as u32)));
            }
            Item::Cat(s) => out.push_str(s),
        }
    }
    if add_i {
        for c in I_FAMILY {
            out.push_str(&hex(c as u32));
        }
    }
    out.push(']');
    Ok(out)
}

fn lit(u: u32, f: Flags) -> String {
    if f.i && i_family(u) {
        return format!("[{}]", I_FAMILY.iter().map(|c| hex(*c as u32)).collect::<String>());
    }
    match char::from_u32(u) {
        Some(c) if c.is_alphanumeric() => c.to_string(),
        _ => hex(u),
    }
}

fn boundary(f: Flags, negated: bool, native: bool) -> String {
    if native && !f.a {
        // Rust's own \b, for texts where its \w and Python's agree (see Re).
        return if negated { "\\B".into() } else { "\\b".into() };
    }
    let w = if f.a { W_ASCII } else { W_UNI };
    if negated {
        format!("(?:(?<=[{w}])(?=[{w}])|(?<![{w}])(?![{w}]))")
    } else {
        format!("(?:(?<=[{w}])(?![{w}])|(?<![{w}])(?=[{w}]))")
    }
}

fn parse_flags(t: &mut T) -> (Vec<char>, Vec<char>) {
    let mut on = vec![];
    let mut off = vec![];
    while let Some(c) = t.peek() {
        if "aiLmsux".contains(c) {
            on.push(c);
            t.i += 1;
        } else {
            break;
        }
    }
    if t.eat('-') {
        while let Some(c) = t.peek() {
            if "imsx".contains(c) {
                off.push(c);
                t.i += 1;
            } else {
                break;
            }
        }
    }
    (on, off)
}

fn apply(mut f: Flags, on: &[char], off: &[char]) -> Flags {
    for c in on {
        match c {
            'i' => f.i = true,
            'm' => f.m = true,
            's' => f.s = true,
            'x' => f.x = true,
            'a' => f.a = true,
            'u' => f.a = false,
            _ => {}
        }
    }
    for c in off {
        match c {
            'i' => f.i = false,
            'm' => f.m = false,
            's' => f.s = false,
            'x' => f.x = false,
            _ => {}
        }
    }
    f
}

/// Translate a Python pattern (compiled with re.MULTILINE when `multiline`)
/// into fancy-regex syntax. Errors are Python's `re.error` cases.
/// `native_b` emits Rust's `\b`/`\B` instead of the exact lookaround form;
/// only valid on a text without a character where the two `\w` disagree.
/// A group a quantifier repeats gets `(?=)` at the start of its body. The
/// no-op lookahead keeps the loop in fancy-regex's backtracking VM, whose
/// handling of an iteration that matches empty is sre's (`(a*)*` on "a" leaves
/// group 1 empty, as in Python); delegated to the regex crate's automata it
/// can differ in the match and in the groups.
fn loop_body(out: &mut String, body: Option<usize>) {
    if let Some(at) = body {
        out.insert_str(at, "(?=)");
    }
}

pub fn translate(pattern: &str, multiline: bool, group_offset: usize, native_b: bool) -> Result<String, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut t = T { p: &chars, i: 0 };
    let mut f = Flags { m: multiline, ..Default::default() };
    // Global flags: only at the start (Python 3.11+), applying to everything.
    loop {
        let save = t.i;
        if t.eat('(') && t.eat('?') {
            let (on, off) = parse_flags(&mut t);
            if !on.is_empty() && off.is_empty() && t.eat(')') {
                f = apply(f, &on, &[]);
                continue;
            }
        }
        t.i = save;
        break;
    }
    let mut out = String::new();
    if f.i {
        out.push_str("(?i)");
    }
    // Each open group: the flags outside it, and for a group a quantifier can
    // repeat, where its body starts in `out`.
    let mut stack: Vec<(Flags, Option<usize>)> = vec![];
    // The body start of the group that just closed, while a quantifier may follow.
    let mut last_close: Option<usize> = None;
    while let Some(c) = t.next() {
        if f.x && !matches!(c, '\\' | '[') {
            if c.is_whitespace() {
                continue;
            }
            if c == '#' {
                while let Some(d) = t.next() {
                    if d == '\n' {
                        break;
                    }
                }
                continue;
            }
        }
        let closed = last_close.take();
        match c {
            '\\' => {
                let e = t.next().ok_or_else(|| err("bad escape (end of pattern)"))?;
                if let Some((outside, _)) = categories(e, f.a) {
                    out.push_str(&outside);
                    continue;
                }
                match e {
                    'A' => out.push_str("\\A"),
                    'Z' | 'z' => out.push_str("\\z"),
                    'b' => out.push_str(&boundary(f, false, native_b)),
                    'B' => out.push_str(&boundary(f, true, native_b)),
                    'a' => out.push_str(&hex(7)),
                    'f' => out.push_str(&hex(0xC)),
                    'n' => out.push_str(&hex(0xA)),
                    'r' => out.push_str(&hex(0xD)),
                    't' => out.push_str(&hex(9)),
                    'v' => out.push_str(&hex(0xB)),
                    'x' => out.push_str(&lit(t.hexdigits(2)?, f)),
                    'u' => out.push_str(&lit(t.hexdigits(4)?, f)),
                    'U' => {
                        let u = t.hexdigits(8)?;
                        char_of(u)?;
                        out.push_str(&lit(u, f));
                    }
                    'N' => return Err(err("\\N{...} is not supported by this port")),
                    '0' => {
                        let v = t.octdigits('0', 2);
                        out.push_str(&lit(v, f));
                    }
                    '1'..='9' => {
                        let mut num = e.to_string();
                        if let Some(d) = t.peek().filter(|d| d.is_ascii_digit()) {
                            t.i += 1;
                            num.push(d);
                            let third = t.peek().filter(|d| ('0'..='7').contains(d));
                            if e <= '7' && d <= '7' && third.is_some() {
                                t.i += 1;
                                num.push(third.unwrap_or('0'));
                                let v = u32::from_str_radix(&num, 8).unwrap_or(0);
                                if v > 0o377 {
                                    return Err(err("octal escape value outside of range 0-0o377"));
                                }
                                out.push_str(&lit(v, f));
                                continue;
                            }
                        }
                        let n: usize = num.parse().unwrap_or(0);
                        out.push_str(&format!("\\{}", n + group_offset));
                    }
                    e if e.is_ascii_alphanumeric() => return Err(err(&format!("bad escape \\{}", e))),
                    e => out.push_str(&lit(e as u32, f)),
                }
            }
            '[' => out.push_str(&class(&mut t, f)?),
            '.' => out.push_str(if f.s { "(?s:.)" } else { "(?-s:.)" }),
            '^' => out.push_str(if f.m { "(?m:^)" } else { "\\A" }),
            '$' => out.push_str(if f.m { "(?m:$)" } else { "(?=\\n?\\z)" }),
            '{' => {
                // A quantifier only if it parses as one; else a literal brace.
                let save = t.i;
                if t.peek() == Some('}') {
                    out.push_str("\\{");
                    continue;
                }
                let mut lo = String::new();
                while let Some(d) = t.peek().filter(|d| d.is_ascii_digit()) {
                    lo.push(d);
                    t.i += 1;
                }
                let hi;
                let comma = t.eat(',');
                if comma {
                    let mut h = String::new();
                    while let Some(d) = t.peek().filter(|d| d.is_ascii_digit()) {
                        h.push(d);
                        t.i += 1;
                    }
                    hi = h;
                } else {
                    hi = lo.clone();
                }
                if !t.eat('}') {
                    t.i = save;
                    out.push_str("\\{");
                    continue;
                }
                let lo = if lo.is_empty() { "0".to_string() } else { lo };
                let repeats = if comma { hi.is_empty() || hi.parse::<u64>().map(|h| h > 1).unwrap_or(true) } else { lo.parse::<u64>().map(|l| l > 1).unwrap_or(true) };
                if repeats {
                    loop_body(&mut out, closed);
                }
                if comma {
                    out.push_str(&format!("{{{},{}}}", lo, hi));
                } else {
                    out.push_str(&format!("{{{}}}", lo));
                }
            }
            '}' => out.push_str("\\}"),
            '(' => {
                if !t.eat('?') {
                    out.push('(');
                    stack.push((f, Some(out.len())));
                    continue;
                }
                match t.peek() {
                    Some(':') => {
                        t.i += 1;
                        out.push_str("(?:");
                        stack.push((f, Some(out.len())));
                    }
                    Some('P') => {
                        t.i += 1;
                        if t.eat('<') {
                            let mut name = String::new();
                            loop {
                                match t.next() {
                                    Some('>') => break,
                                    Some(ch) => name.push(ch),
                                    None => return Err(err("missing >, unterminated name")),
                                }
                            }
                            out.push_str(&format!("(?P<{}>", name));
                            stack.push((f, Some(out.len())));
                        } else if t.eat('=') {
                            let mut name = String::new();
                            loop {
                                match t.next() {
                                    Some(')') => break,
                                    Some(ch) => name.push(ch),
                                    None => return Err(err("missing ), unterminated name")),
                                }
                            }
                            out.push_str(&format!("(?P={})", name));
                        } else {
                            return Err(err("unknown extension ?P"));
                        }
                    }
                    Some('=') | Some('!') => {
                        let k = t.next().unwrap_or('=');
                        stack.push((f, None));
                        out.push_str(&format!("(?{}", k));
                    }
                    Some('<') => {
                        t.i += 1;
                        match t.next() {
                            Some(k @ ('=' | '!')) => {
                                stack.push((f, None));
                                out.push_str(&format!("(?<{}", k));
                            }
                            _ => return Err(err("unknown extension ?<")),
                        }
                    }
                    Some('#') => loop {
                        match t.next() {
                            Some(')') => break,
                            Some(_) => {}
                            None => return Err(err("missing ), unterminated comment")),
                        }
                    },
                    Some('>') => {
                        t.i += 1;
                        out.push_str("(?>");
                        stack.push((f, Some(out.len())));
                    }
                    Some('(') => {
                        t.i += 1;
                        let mut cond = String::new();
                        loop {
                            match t.next() {
                                Some(')') => break,
                                Some(ch) => cond.push(ch),
                                None => return Err(err("missing ), unterminated name")),
                            }
                        }
                        stack.push((f, None));
                        let cond = match cond.parse::<usize>() {
                            Ok(n) => (n + group_offset).to_string(),
                            Err(_) => cond,
                        };
                        out.push_str(&format!("(?({})", cond));
                    }
                    _ => {
                        let (on, off) = parse_flags(&mut t);
                        if on.is_empty() && off.is_empty() {
                            return Err(err("unknown extension"));
                        }
                        if t.eat(')') {
                            return Err(err("global flags not at the start of the expression"));
                        }
                        if !t.eat(':') {
                            return Err(err("missing -, : or )"));
                        }
                        let outer = f;
                        let nf = apply(f, &on, &off);
                        let mut g = String::from("(?");
                        if nf.i && !f.i {
                            g.push('i');
                        }
                        if !nf.i && f.i {
                            g.push_str("-i");
                        }
                        g.push(':');
                        out.push_str(&g);
                        stack.push((outer, Some(out.len())));
                        f = nf;
                    }
                }
            }
            ')' => {
                let (outer, body) = stack.pop().ok_or_else(|| err("unbalanced parenthesis"))?;
                f = outer;
                out.push(')');
                last_close = body;
            }
            '*' | '+' => {
                loop_body(&mut out, closed);
                out.push(c);
            }
            '?' | '|' => out.push(c),
            c => out.push_str(&lit(c as u32, f)),
        }
    }
    if !stack.is_empty() {
        return Err(err("missing ), unterminated subpattern"));
    }
        Ok(out)
}

/// How far back the must-advance retry keeps context for lookbehind, `\b`
/// and `(?m:^)` (characters). A lookbehind wider than this, evaluated at the
/// first character of such a retry, is the one place it can differ.
const RETRY_CONTEXT: usize = 64;

pub struct Re {
    rx: Regex,
    /// The same pattern with Rust's native `\b`, used on texts where Rust's
    /// `\w` and Python's agree on every character: the lookaround form of
    /// `\b` runs in fancy-regex's backtracking VM and is several times slower.
    fast: Option<Regex>,
    pub groups: usize,
    /// The pattern translated with its groups shifted by one, for the retry.
    tr1: String,
    retry: RefCell<HashMap<usize, Regex>>,
}

fn build(tr: &str) -> Result<Regex, String> {
    RegexBuilder::new(tr)
        .backtrack_limit(usize::MAX / 2)
        .build()
        .map_err(|e| err(&format!("{} (translated: {})", e, tr)))
}

pub fn compile(pattern: &str, multiline: bool) -> Result<Re, String> {
    let tr = translate(pattern, multiline, 0, false)?;
    let rx = build(&tr)?;
    let groups = rx.captures_len() - 1;
    let tr_fast = translate(pattern, multiline, 0, true)?;
    let fast = if tr_fast != tr { Some(build(&tr_fast)?) } else { None };
    let tr1 = translate(pattern, multiline, 1, false)?;
    Ok(Re { rx, fast, groups, tr1, retry: RefCell::new(HashMap::new()) })
}

fn run_err(e: fancy_regex::Error) -> Crash {
    Crash(format!("regex runtime error: {}", e))
}

fn next_char(text: &str, pos: usize) -> usize {
    text[pos..].chars().next().map(|c| pos + c.len_utf8()).unwrap_or(text.len() + 1)
}

/// A character where Rust's `\w` and Python's (`\p{L}\p{N}_`) disagree:
/// marks, connector punctuation, join controls and alphabetic symbols on
/// Rust's side, other numbers (², ½) on Python's.
fn words_disagree(text: &str) -> bool {
    use std::sync::OnceLock;
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    let rx = RX.get_or_init(|| {
        regex::Regex::new(r"[[\w--[\p{L}\p{N}_]][[\p{L}\p{N}_]--\w]]").expect("detector")
    });
    !text.is_ascii() && rx.is_match(text)
}

/// Group spans (absolute byte offsets) of one match, group 0 first.
type Spans = Vec<Option<(usize, usize)>>;

impl Re {
    fn spans(&self, caps: &fancy_regex::Captures<str>, shift: usize, base: usize) -> Spans {
        (0..=self.groups)
            .map(|i| {
                let g = if i == 0 && shift == 0 { caps.get(0) } else { caps.get(i + shift) };
                g.map(|m| (base + m.start(), base + m.end()))
            })
            .collect()
    }

    /// sre's must-advance search at `p`: the first match, in the pattern's own
    /// priority order, that starts at p and is not empty. Run anchored on a
    /// slice that keeps up to RETRY_CONTEXT characters before p as context:
    /// `\A.{k}(P)(?<!\A.{k})` matches P at p and refuses an end at p.
    fn nonempty_at(&self, text: &str, p: usize) -> Result<Option<Spans>, Crash> {
        let before: Vec<usize> = text[..p].char_indices().map(|(i, _)| i).collect();
        let k = before.len().min(RETRY_CONTEXT);
        let q = if k == 0 { p } else { before[before.len() - k] };
        let mut cache = self.retry.borrow_mut();
        if !cache.contains_key(&k) {
            let tr = format!("\\A(?s:.){{{k}}}({})(?<!\\A(?s:.){{{k}}})", self.tr1, k = k);
            let rx = build(&tr).map_err(Crash)?;
            cache.insert(k, rx);
        }
        let rx = &cache[&k];
        let caps = rx.captures(&text[q..]).map_err(run_err)?;
        Ok(caps.map(|c| {
            let mut s = self.spans(&c, 1, q);
            s[0] = c.get(1).map(|m| (q + m.start(), q + m.end()));
            s
        }))
    }

    /// The matches `re.finditer` yields, as sre (3.7+) iterates: after an
    /// empty match at p, the next match must not be empty at p; a non-empty
    /// one at p is still taken, then the search moves on one character.
    fn main_rx(&self, text: &str) -> &Regex {
        match &self.fast {
            Some(fast) if !words_disagree(text) => fast,
            _ => &self.rx,
        }
    }

    fn each<F: FnMut(&Spans) -> Result<(), Crash>>(&self, text: &str, mut f: F) -> Result<(), Crash> {
        let rx = self.main_rx(text);
        let mut pos = 0usize;
        let mut must_advance = false;
        while pos <= text.len() {
            if must_advance {
                must_advance = false;
                if let Some(s) = self.nonempty_at(text, pos)? {
                    f(&s)?;
                    pos = s[0].map(|(_, e)| e).unwrap_or(pos);
                    continue;
                }
                pos = next_char(text, pos);
                if pos > text.len() {
                    break;
                }
            }
            let Some(caps) = rx.captures_from_pos(text, pos).map_err(run_err)? else { break };
            let s = self.spans(&caps, 0, 0);
            let (st, en) = s[0].unwrap_or((pos, pos));
            f(&s)?;
            must_advance = st == en;
            pos = en;
        }
        Ok(())
    }

    /// `len(re.findall(...))`
    pub fn count(&self, text: &str) -> Result<usize, Crash> {
        let mut n = 0;
        self.each(text, |_| {
            n += 1;
            Ok(())
        })?;
        Ok(n)
    }

    /// `re.findall(...)`: the whole match, group 1, or a tuple of all groups
    /// ('' for a group that did not take part).
    pub fn findall(&self, text: &str) -> Result<Vec<V>, Crash> {
        let mut out = vec![];
        let g = self.groups;
        self.each(text, |s| {
            let grp = |i: usize| V::Str(s[i].map(|(a, b)| text[a..b].to_string()).unwrap_or_default());
            out.push(match g {
                0 => grp(0),
                1 => grp(1),
                _ => V::List((1..=g).map(grp).collect()),
            });
            Ok(())
        })?;
        Ok(out)
    }

    /// `re.search(...)`: for a match, each group's text (None if it did not take part).
    pub fn search(&self, text: &str) -> Result<Option<Vec<Option<String>>>, Crash> {
        let caps = self.main_rx(text).captures(text).map_err(run_err)?;
        Ok(caps.map(|c| (0..=self.groups).map(|i| c.get(i).map(|m| m.as_str().to_string())).collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(p: &str, s: &str) -> usize {
        compile(p, false).unwrap().count(s).unwrap()
    }

    #[test]
    fn python_semantics() {
        assert_eq!(n(r"a*", "baaa"), 3);
        assert_eq!(n(r"|a", "a"), 3);
        assert_eq!(n(r".*?", "ab"), 5);
        assert_eq!(n(r"x*|a", "ab"), 4);
        assert_eq!(n(r"\s", "\u{1c} \u{a0}"), 3);
        assert_eq!(n(r"\w", "Ⓐ²\u{301}_"), 2);
        assert_eq!(n(r"\bx\b", "x éx x"), 2);
        assert_eq!(n(r"a$", "a\n"), 1);
        assert_eq!(n(r"a$", "a\n\n"), 0);
        assert_eq!(n(r"(?m)^a$", "a\na\n"), 2);
        assert_eq!(n(r"x{,2}y", "xxy"), 1);
        assert_eq!(n(r"a{", "a{"), 1);
        assert_eq!(n(r"[[]", "["), 1);
        assert_eq!(n(r"[a&&b]", "&"), 1);
        assert_eq!(n(r"\101", "A"), 1);
        assert_eq!(n(r"(?i)i", "İıIi"), 4);
        assert_eq!(n(r"(?<!n't )x", "n't x x"), 1);
        assert_eq!(n(r"(?x) a b # c", "ab"), 1);
        assert!(compile(r"\q", false).is_err());
        assert!(compile(r"a(?i)b", false).is_err());
    }
}
