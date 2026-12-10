//! Just enough HTML for the built site: Zola's minified output (unquoted
//! attributes included), read for three things. The text of `<main>` as
//! markdown, for pages whose template renders data the markdown does not
//! hold; the `<link rel=alternate type=text/markdown>` a page advertises; and
//! its JSON-LD blocks.

use std::collections::BTreeMap;

/// The contents of `<main …>…</main>`, if any.
pub fn main_of(html: &str) -> Option<&str> {
    let start = find_tag(html, "main", 0)?;
    let open_end = start + html[start..].find('>')? + 1;
    let close = html.rfind("</main>")?;
    (close >= open_end).then(|| &html[open_end..close])
}

fn find_tag(html: &str, name: &str, from: usize) -> Option<usize> {
    let lower = html.to_ascii_lowercase();
    let needle = format!("<{}", name);
    let mut p = from;
    while let Some(i) = lower[p..].find(&needle) {
        let at = p + i;
        let next = lower
            .as_bytes()
            .get(at + needle.len())
            .copied()
            .unwrap_or(b'>');
        if next == b'>' || next.is_ascii_whitespace() || next == b'/' {
            return Some(at);
        }
        p = at + needle.len();
    }
    None
}

/// Attributes of a start tag's inside (`a href=/x class="y z"`).
pub fn attrs(tag_inner: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let b = tag_inner.as_bytes();
    let mut i = 0;
    // skip the tag name
    while i < b.len() && !b[i].is_ascii_whitespace() {
        i += 1;
    }
    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let ks = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' {
            i += 1;
        }
        let key = tag_inner[ks..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut val = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                i += 1;
                let vs = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                val = tag_inner[vs..i.min(b.len())].to_string();
                i += 1;
            } else {
                let vs = i;
                while i < b.len() && !b[i].is_ascii_whitespace() {
                    i += 1;
                }
                val = tag_inner[vs..i].to_string();
            }
        }
        if !key.is_empty() {
            out.insert(key, decode_entities(&val));
        }
    }
    out
}

/// Every start tag named `name`, as its attributes.
pub fn tags<'a>(html: &'a str, name: &'a str) -> Vec<BTreeMap<String, String>> {
    let mut out = Vec::new();
    let mut p = 0;
    while let Some(at) = find_tag(html, name, p) {
        let Some(e) = html[at..].find('>') else { break };
        out.push(attrs(&html[at + 1..at + e]));
        p = at + e;
    }
    out
}

/// hrefs of `<link rel=alternate type=text/markdown>`.
pub fn markdown_alternates(html: &str) -> Vec<String> {
    tags(html, "link")
        .into_iter()
        .filter(|a| {
            a.get("rel")
                .map(|r| r.split_whitespace().any(|x| x == "alternate"))
                .unwrap_or(false)
                && a.get("type").map(String::as_str) == Some("text/markdown")
        })
        .filter_map(|a| a.get("href").cloned())
        .collect()
}

/// Bodies of `<script type=application/ld+json>`.
pub fn json_ld(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut p = 0;
    while let Some(at) = find_tag(html, "script", p) {
        let Some(e) = html[at..].find('>') else { break };
        let a = attrs(&html[at + 1..at + e]);
        let body_start = at + e + 1;
        let Some(close) = html[body_start..].find("</script>") else {
            break;
        };
        if a.get("type").map(String::as_str) == Some("application/ld+json") {
            out.push(html[body_start..body_start + close].to_string());
        }
        p = body_start + close;
    }
    out
}

/// `<script type=application/json data-agent-file=NAME>` blocks: data a page
/// template renders for agents, which `index` writes next to the page as
/// NAME (templates/learn.html renders /learn/learn.json this way, since Zola
/// writes every page as an index.html). Returns (NAME, body).
pub fn agent_files(html: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut p = 0;
    while let Some(at) = find_tag(html, "script", p) {
        let Some(e) = html[at..].find('>') else { break };
        let a = attrs(&html[at + 1..at + e]);
        let body_start = at + e + 1;
        let Some(close) = html[body_start..].find("</script>") else {
            break;
        };
        if let Some(name) = a.get("data-agent-file") {
            if a.get("type").map(String::as_str) == Some("application/json") {
                out.push((
                    name.clone(),
                    html[body_start..body_start + close].to_string(),
                ));
            }
        }
        p = body_start + close;
    }
    out
}

/// A name `data-agent-file` may use: one path segment ending in `.json`, so
/// a page can only write next to itself.
pub fn agent_file_name_ok(name: &str) -> bool {
    name.len() > 5
        && name.ends_with(".json")
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
}

/// A redirect stub (Zola's alias pages): a meta refresh.
pub fn is_redirect(html: &str) -> bool {
    tags(html, "meta").iter().any(|a| {
        a.get("http-equiv")
            .map(|v| v.eq_ignore_ascii_case("refresh"))
            .unwrap_or(false)
    })
}

pub fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // Bytes, not a str slice: byte 12 can fall inside a multi-byte char (an
        // emoji in pinned CLI output). `;` is ASCII, so its index is a boundary.
        let Some(semi) = rest.as_bytes()[..rest.len().min(12)].iter().position(|&b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..semi];
        let ch: Option<String> = if let Some(num) = ent.strip_prefix('#') {
            let n = if let Some(h) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                u32::from_str_radix(h, 16).ok()
            } else {
                num.parse().ok()
            };
            n.and_then(char::from_u32).map(String::from)
        } else {
            match ent {
                "amp" => Some("&"),
                "lt" => Some("<"),
                "gt" => Some(">"),
                "quot" => Some("\""),
                "apos" => Some("'"),
                "nbsp" => Some(" "),
                "middot" => Some("·"),
                "mdash" => Some("—"),
                "ndash" => Some("–"),
                "hellip" => Some("…"),
                "rarr" => Some("→"),
                "larr" => Some("←"),
                "times" => Some("×"),
                "copy" => Some("©"),
                "rsquo" => Some("’"),
                "lsquo" => Some("‘"),
                "rdquo" => Some("”"),
                "ldquo" => Some("“"),
                "bull" => Some("•"),
                "le" => Some("≤"),
                "ge" => Some("≥"),
                _ => None,
            }
            .map(String::from)
        };
        match ch {
            Some(c) => {
                out.push_str(&c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];
/// Elements whose content is not reading text.
const SKIP: &[&str] = &[
    "script", "style", "svg", "canvas", "template", "button", "noscript", "select",
];
const BLOCK: &[&str] = &[
    "p",
    "div",
    "section",
    "article",
    "header",
    "footer",
    "aside",
    "nav",
    "figure",
    "figcaption",
    "ul",
    "ol",
    "dl",
    "dt",
    "dd",
    "table",
    "thead",
    "tbody",
    "details",
    "summary",
    "form",
    "main",
    "blockquote",
    "hr",
];

/// Table state. The minified HTML leaves out `</td>`, `</th>` and `</tr>`,
/// so a cell or row also ends where the next one starts.
#[derive(Default)]
struct Table {
    in_cell: bool,
    in_row: bool,
    cells: usize,
    rows: usize,
    header: bool,
}

impl Table {
    fn end_cell(&mut self, out: &mut String) {
        if self.in_cell {
            trim_trailing_ws(out);
            out.push_str(" |");
            self.cells += 1;
            self.in_cell = false;
        }
    }
    fn end_row(&mut self, out: &mut String) {
        self.end_cell(out);
        if self.in_row {
            self.rows += 1;
            if self.rows == 1 && self.header {
                out.push_str("\n|");
                out.push_str(&" --- |".repeat(self.cells.max(1)));
            }
            self.in_row = false;
            self.cells = 0;
        }
    }
}

struct Link {
    at: usize,
    href: String,
}

/// `<main>`'s HTML as readable markdown: headings, paragraphs, lists, links,
/// emphasis, code and tables. Scripts, SVG, buttons, anything `hidden` or
/// `aria-hidden`, and heading anchor marks are left out.
pub fn to_markdown(html: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    let b = html.as_bytes();
    let mut skip: Option<(String, usize)> = None; // (tag, depth)
    let mut pre = 0usize;
    let mut links: Vec<Link> = Vec::new();
    let mut lists: Vec<(bool, usize)> = Vec::new(); // (ordered, counter)
    let mut t = Table::default();
    let mut dt_open = false;
    // Set after an element boundary: minified layout markup puts flex items
    // side by side with no whitespace, so text after one gets a space.
    let mut boundary = false;
    while i < b.len() {
        if b[i] == b'<' {
            if html[i..].starts_with("<!--") {
                i = html[i..].find("-->").map(|e| i + e + 3).unwrap_or(b.len());
                continue;
            }
            let Some(e) = html[i..].find('>') else { break };
            let inner = &html[i + 1..i + e];
            i += e + 1;
            let closing = inner.starts_with('/');
            let name: String = inner
                .trim_start_matches('/')
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.is_empty() || name.starts_with('!') {
                continue;
            }
            if skip.is_none() && !matches!(name.as_str(), "strong" | "b" | "em" | "i" | "br") {
                boundary = true;
            }
            if let Some((ref tag, ref mut depth)) = skip {
                if name == *tag && !VOID.contains(&name.as_str()) {
                    if closing {
                        if *depth == 0 {
                            skip = None;
                        } else {
                            *depth -= 1;
                        }
                    } else if !inner.trim_end().ends_with('/') {
                        *depth += 1;
                    }
                }
                continue;
            }
            if !closing {
                let a = attrs(inner);
                let hidden = a.contains_key("hidden")
                    || a.get("aria-hidden").map(String::as_str) == Some("true")
                    || a.get("class")
                        .map(|c| {
                            c.split_whitespace()
                                .any(|x| x == "heading-anchor" || x == "zola-anchor")
                        })
                        .unwrap_or(false);
                if (SKIP.contains(&name.as_str()) || hidden) && !VOID.contains(&name.as_str()) {
                    if !inner.trim_end().ends_with('/') {
                        skip = Some((name, 0));
                    }
                    continue;
                }
                match name.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        let level = (name.as_bytes()[1] - b'0') as usize;
                        block(&mut out);
                        out.push_str(&"#".repeat(level));
                        out.push(' ');
                    }
                    "br" => out.push('\n'),
                    "hr" => {
                        block(&mut out);
                        out.push_str("---\n\n");
                    }
                    "li" => {
                        line(&mut out);
                        let depth = lists.len().saturating_sub(1);
                        out.push_str(&"  ".repeat(depth));
                        match lists.last_mut() {
                            Some((true, n)) => {
                                *n += 1;
                                out.push_str(&format!("{}. ", n));
                            }
                            _ => out.push_str("- "),
                        }
                    }
                    "ul" | "ol" => {
                        if lists.is_empty() {
                            block(&mut out);
                        }
                        lists.push((name == "ol", 0));
                    }
                    "pre" => {
                        block(&mut out);
                        out.push_str("```\n");
                        pre += 1;
                    }
                    "code" if pre == 0 => {
                        if out.ends_with(|c: char| c.is_alphanumeric()) {
                            out.push(' ');
                        }
                        out.push('`');
                    }
                    "strong" | "b" => out.push_str("**"),
                    "em" | "i" => out.push('*'),
                    "a" => links.push(Link {
                        at: out.len(),
                        href: a.get("href").cloned().unwrap_or_default(),
                    }),
                    "img" => {
                        if let (Some(alt), Some(src)) = (a.get("alt"), a.get("src")) {
                            if !alt.trim().is_empty() {
                                out.push_str(&format!("![{}]({})", alt.trim(), src));
                            }
                        }
                    }
                    "tr" => {
                        t.end_row(&mut out);
                        line(&mut out);
                        out.push('|');
                        t.in_row = true;
                    }
                    "th" | "td" => {
                        t.end_cell(&mut out);
                        if !t.in_row {
                            line(&mut out);
                            out.push('|');
                            t.in_row = true;
                        }
                        if name == "th" {
                            t.header = true;
                        }
                        out.push(' ');
                        t.in_cell = true;
                    }
                    "table" => {
                        block(&mut out);
                        t = Table::default();
                    }
                    "dt" => {
                        if dt_open {
                            out.push_str("**");
                        }
                        line(&mut out);
                        out.push_str("**");
                        dt_open = true;
                    }
                    "summary" => {
                        line(&mut out);
                        out.push_str("**");
                    }
                    "dd" => {
                        if dt_open {
                            trim_trailing_ws(&mut out);
                            out.push_str("**");
                            dt_open = false;
                        }
                        line(&mut out);
                        out.push_str(": ");
                    }
                    // A row group inside a table ends the open row but is no
                    // paragraph break: a blank line there splits the markdown
                    // table between its header row and the separator.
                    "thead" | "tbody" | "tfoot" => t.end_row(&mut out),
                    n if BLOCK.contains(&n) => block(&mut out),
                    _ => {}
                }
            } else {
                match name.as_str() {
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                        trim_trailing_ws(&mut out);
                        out.push_str("\n\n");
                    }
                    "ul" | "ol" => {
                        lists.pop();
                        if lists.is_empty() {
                            block(&mut out);
                        }
                    }
                    "pre" => {
                        pre = pre.saturating_sub(1);
                        if !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push_str("```\n\n");
                    }
                    "code" if pre == 0 => out.push('`'),
                    "strong" | "b" => out.push_str("**"),
                    "em" | "i" => out.push('*'),
                    "a" => {
                        if let Some(l) = links.pop() {
                            let seg = out[l.at..].trim().to_string();
                            let plain = l.href.is_empty() || l.href.starts_with("javascript:");
                            if seg.contains('\n') {
                                // A card: a link wrapped around block content.
                                // Keep the content as it is and put the link
                                // on its own line, named by the card's first
                                // sentence-length line (a date or a kicker
                                // above the title is too short to name it).
                                if !plain {
                                    let lines: Vec<&str> = seg
                                        .lines()
                                        .map(|x| {
                                            x.trim()
                                                .trim_start_matches('#')
                                                .trim()
                                                .trim_matches('*')
                                                .trim()
                                        })
                                        .filter(|x| !x.is_empty())
                                        .collect();
                                    let first = lines
                                        .iter()
                                        .find(|x| x.chars().count() > 24)
                                        .or(lines.first())
                                        .copied()
                                        .unwrap_or("link");
                                    let label: String = first.chars().take(80).collect();
                                    block(&mut out);
                                    out.push_str(&format!("[{} →]({})", label, l.href));
                                    block(&mut out);
                                }
                            } else {
                                let text = collapse(&seg).trim().to_string();
                                out.truncate(l.at);
                                if !text.is_empty()
                                    && !out.is_empty()
                                    && !out.ends_with(|c: char| {
                                        c.is_whitespace() || c == '(' || c == '`' || c == '*'
                                    })
                                {
                                    out.push(' ');
                                }
                                if text.is_empty() {
                                    // an icon link: nothing to read
                                } else if plain {
                                    out.push_str(&text);
                                } else {
                                    out.push_str(&format!("[{}]({})", text, l.href));
                                }
                            }
                        }
                    }
                    "th" | "td" => t.end_cell(&mut out),
                    "tr" | "thead" | "tbody" | "tfoot" => t.end_row(&mut out),
                    "table" => {
                        t.end_row(&mut out);
                        block(&mut out);
                    }
                    "dt" => {
                        if dt_open {
                            trim_trailing_ws(&mut out);
                            out.push_str("**");
                            dt_open = false;
                        }
                    }
                    "summary" => {
                        trim_trailing_ws(&mut out);
                        out.push_str("**");
                    }
                    "dl" => {
                        if dt_open {
                            trim_trailing_ws(&mut out);
                            out.push_str("**");
                            dt_open = false;
                        }
                        block(&mut out);
                    }
                    n if BLOCK.contains(&n) => block(&mut out),
                    _ => {}
                }
            }
            continue;
        }
        // text
        let next = html[i..].find('<').map(|n| i + n).unwrap_or(b.len());
        if skip.is_none() {
            let text = decode_entities(&html[i..next]);
            if pre > 0 {
                out.push_str(&text);
            } else {
                let t = collapse(&text);
                if !t.trim().is_empty() || (!t.is_empty() && !out.ends_with(char::is_whitespace)) {
                    if out.ends_with('\n') {
                        out.push_str(t.trim_start());
                    } else {
                        let starts_word =
                            t.starts_with(|c: char| !c.is_whitespace() && !".,;:!?)]".contains(c));
                        if boundary
                            && starts_word
                            && !out.is_empty()
                            && !out.ends_with(|c: char| c.is_whitespace() || "([`*".contains(c))
                        {
                            out.push(' ');
                        }
                        out.push_str(&t);
                    }
                }
                if !t.trim().is_empty() {
                    boundary = false;
                }
            }
        }
        i = next;
    }
    tidy(&out)
}

fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !ws {
                out.push(' ');
            }
            ws = true;
        } else {
            out.push(c);
            ws = false;
        }
    }
    out
}

fn trim_trailing_ws(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
}

fn line(out: &mut String) {
    trim_trailing_ws(out);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

fn block(out: &mut String) {
    trim_trailing_ws(out);
    if out.is_empty() {
        return;
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    if !out.ends_with("\n\n") {
        out.push('\n');
    }
}

/// Trailing spaces off every line, runs of blank lines down to one, and the
/// empty emphasis or list marks left by elements whose text was skipped.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    let mut in_fence = false;
    for l in s.lines() {
        let l = l.trim_end();
        if l.starts_with("```") {
            in_fence = !in_fence;
        }
        let empty_mark =
            !in_fence && matches!(l.trim(), "-" | "**" | "****" | "*" | "**:**" | ":" | "|");
        if l.is_empty() || empty_mark {
            blank += 1;
            if blank > 1 {
                continue;
            }
            out.push('\n');
            continue;
        }
        blank = 0;
        out.push_str(l);
        out.push('\n');
    }
    out.trim().to_string() + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ampersand_before_multibyte_char_does_not_panic() {
        // Byte 12 after the `&` lands inside the emoji (bytes 10..14).
        assert_eq!(decode_entities("&#9989; x \u{1F4E6} y"), "\u{2705} x \u{1F4E6} y");
        assert_eq!(decode_entities("a & b       \u{1F4E6}"), "a & b       \u{1F4E6}");
        assert_eq!(decode_entities("&amp;"), "&");
    }

    #[test]
    fn minified_attributes() {
        let a = attrs("link title=\"A b\" href=/blog/x/index.md rel=alternate type=text/markdown");
        assert_eq!(a["href"], "/blog/x/index.md");
        assert_eq!(a["title"], "A b");
        let html = "<head><link title=\"x\" href=/a/index.md rel=alternate type=text/markdown><link rel=stylesheet href=/m.css></head>";
        assert_eq!(markdown_alternates(html), vec!["/a/index.md".to_string()]);
    }

    #[test]
    fn json_ld_blocks() {
        let html = "<script>var a=1</script><script type=application/ld+json>{\"a\":1}</script>";
        assert_eq!(json_ld(html), vec!["{\"a\":1}".to_string()]);
    }

    #[test]
    fn main_text_as_markdown() {
        let html = "<main id=main-content><h1>Title<a class=heading-anchor href=#t>#</a></h1><p>One &amp; <a href=/x/>two</a>.</p>\
            <svg><text>drawn</text></svg><ul><li>a<li>b</ul><div hidden>secret state</div><table><tr><th>k<th>v<tr><td>1<td>2</table></main>";
        let md = to_markdown(main_of(html).unwrap());
        assert!(md.starts_with("# Title\n\nOne & [two](/x/)."), "{}", md);
        assert!(md.contains("- a\n- b"), "{}", md);
        assert!(!md.contains("drawn"));
        assert!(!md.contains("secret state"));
        assert!(!md.contains('#') || md.matches('#').count() == 1, "{}", md);
        assert!(md.contains("| k | v |\n| --- | --- |\n| 1 | 2 |"), "{}", md);
    }

    #[test]
    fn table_with_row_groups_stays_one_table() {
        // Zola's minified output: no closing th/tr/thead, and a tbody.
        let html =
            "<main><table><thead><tr><th>k<th>v<tbody><tr><td>a<td>b<tr><td>c<td>d</table></main>";
        let md = to_markdown(main_of(html).unwrap());
        assert!(
            md.contains("| k | v |\n| --- | --- |\n| a | b |\n| c | d |"),
            "{}",
            md
        );
    }

    #[test]
    fn agent_file_blocks() {
        let html = "<script type=application/ld+json>{}</script>\
            <script data-agent-file=learn.json type=application/json>\n{\"a\":1}\n</script>\
            <script type=application/json>{\"no\":\"name\"}</script>";
        assert_eq!(
            agent_files(html),
            vec![("learn.json".to_string(), "\n{\"a\":1}\n".to_string())]
        );
        assert!(agent_file_name_ok("learn.json"));
        for bad in ["../x.json", "a/b.json", ".json", ".x.json", "x.txt", "x json"] {
            assert!(!agent_file_name_ok(bad), "{}", bad);
        }
    }

    #[test]
    fn redirect_stub() {
        assert!(is_redirect(
            "<meta http-equiv=refresh content=\"0; url=/x/\">"
        ));
        assert!(!is_redirect("<meta charset=utf-8>"));
    }

    #[test]
    fn entities() {
        assert_eq!(
            decode_entities("a &lt;b&gt; &#8594; &#x2014; &bogus; &"),
            "a <b> → — &bogus; &"
        );
    }
}
