//! Python's `str` methods and the `re` character classes the script relies
//! on: `str.isspace()` (also `\s`), `\w`, `\d` with `int()` of its digits,
//! `strip()`, `split()`, `splitlines()` and `lower()`.

use crate::pyval::Crash;
use unicode_general_category::{get_general_category, GeneralCategory as G};

/// `str.isspace()`, and `\s` in a str pattern.
pub fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\x1c'..='\x1f'
            | ' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// `\w`: `str.isalnum()` or `_`, i.e. a letter or a number by category.
pub fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    matches!(
        get_general_category(c),
        G::UppercaseLetter
            | G::LowercaseLetter
            | G::TitlecaseLetter
            | G::ModifierLetter
            | G::OtherLetter
            | G::DecimalNumber
            | G::LetterNumber
            | G::OtherNumber
    )
}

/// `\d` (category Nd) with the digit's value, as `int()` reads it. Nd comes
/// in contiguous runs of ten starting at zero, so the value is the offset.
pub fn digit_value(c: char) -> Option<u32> {
    if c.is_ascii_digit() {
        return Some(c as u32 - '0' as u32);
    }
    if c.is_ascii() || get_general_category(c) != G::DecimalNumber {
        return None;
    }
    let mut start = c as u32;
    while let Some(p) = start.checked_sub(1).and_then(char::from_u32) {
        if get_general_category(p) != G::DecimalNumber {
            break;
        }
        start -= 1;
    }
    Some((c as u32 - start) % 10)
}

pub fn is_digit(c: char) -> bool {
    digit_value(c).is_some()
}

/// `int(s)` for a run of `\d` characters. Python's ints are unbounded; past
/// i128 this is a crash (a documented difference, never reached by a PR
/// number).
pub fn int_of_digits(s: &str) -> Result<i128, Crash> {
    let mut n: i128 = 0;
    for c in s.chars() {
        let d = digit_value(c).ok_or_else(|| Crash(format!("ValueError: invalid literal for int(): {}", s)))?;
        n = n
            .checked_mul(10)
            .and_then(|x| x.checked_add(d as i128))
            .ok_or_else(|| Crash("OverflowError: a PR number beyond 128 bits".into()))?;
    }
    Ok(n)
}

pub fn strip(s: &str) -> &str {
    s.trim_matches(is_space)
}

pub fn rstrip(s: &str) -> &str {
    s.trim_end_matches(is_space)
}

/// `s.split()`.
pub fn split_ws(s: &str) -> Vec<String> {
    s.split(is_space).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

/// `s.splitlines()` (no keepends).
pub fn splitlines(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&s[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' {
                if let Some(&(_, '\n')) = it.peek() {
                    it.next();
                    end += 1;
                }
            }
            start = end;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// `s.splitlines()[0] if s else ""`.
pub fn first_line(s: &str) -> &str {
    splitlines(s).first().copied().unwrap_or("")
}

/// `s.lower()` (full case mapping, final sigma included, as CPython).
pub fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// `s[:n]` by code point.
pub fn prefix(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// One literal character of a pattern compiled with re.IGNORECASE, as sre
/// matches it: ASCII case pairs, plus the non-ASCII letters whose simple case
/// mapping lands on an ASCII letter of these patterns (only `i` occurs).
pub fn eq_ignore_case(lit: char, c: char) -> bool {
    if c.eq_ignore_ascii_case(&lit) {
        return true;
    }
    match lit.to_ascii_lowercase() {
        'i' => c == '\u{130}' || c == '\u{131}',
        'k' => c == '\u{212a}',
        's' => c == '\u{17f}',
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitlines_as_python() {
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("a\n"), vec!["a"]);
        assert_eq!(splitlines("\n"), vec![""]);
        assert_eq!(splitlines("a\r\nb\rc\u{2028}d\x0be"), vec!["a", "b", "c", "d", "e"]);
    }

    #[test]
    fn digits() {
        assert_eq!(digit_value('7'), Some(7));
        assert_eq!(digit_value('\u{663}'), Some(3)); // ARABIC-INDIC DIGIT THREE
        assert_eq!(digit_value('\u{ff15}'), Some(5)); // FULLWIDTH DIGIT FIVE
        assert_eq!(digit_value('\u{1d7d8}'), Some(0)); // MATHEMATICAL DOUBLE-STRUCK ZERO
        assert_eq!(digit_value('\u{b2}'), None); // SUPERSCRIPT TWO is No, not Nd
        assert_eq!(int_of_digits("0\u{663}1").unwrap(), 31);
    }
}
