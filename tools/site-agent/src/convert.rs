//! Zola shortcodes (Tera components) to plain markdown.
//!
//! The site's content uses the component syntax `{% <name attr="v"> %}` …
//! `{% </name> %}`, plus `{% raw %}` … `{% endraw %}`. Each known component
//! becomes the markdown an agent can read without Tera:
//!
//! | component           | twin                                            |
//! |---------------------|-------------------------------------------------|
//! | `mermaid`           | a ```` ```mermaid ```` fenced block, body as is |
//! | `note kind=…`       | a `> [!TIP]` / `[!WARNING]` / `[!CAUTION]` / `[!NOTE]` alert |
//! | `insight`           | a `> [!NOTE]` alert headed **Insight**          |
//! | `lang code=en/de`   | the body between `<!-- lang: xx -->` markers    |
//! | `lang code=note`    | a `> [!NOTE]` alert headed **EN → DE**          |
//! | `tree root=…`       | a bulleted list of `name` — description         |
//! | `poster src=…`      | an image link                                   |
//! | `figure src=…`      | an image link with its caption                  |
//! | `extref target=…`   | a link to the target repo, labelled with the page id |
//! | `factory_views`     | a line saying the diagram is on the HTML page   |
//!
//! The inline form `{{< name … />}}` is converted the same way. Anything else
//! is left in place and reported, and `validate` then fails on the leftover
//! `{%` or `{{<`: an unknown component is never silently dropped.

use std::collections::BTreeMap;

pub struct Converted {
    pub text: String,
    /// Constructs left in place because they are not understood.
    pub unknown: Vec<String>,
}

pub fn convert(src: &str) -> Converted {
    let mut unknown = Vec::new();
    let text = conv(src, &mut unknown);
    let text = inline(&text, &mut unknown);
    Converted { text, unknown }
}

/// The inline form `{{< name attr="v" />}}` (no body).
fn inline(src: &str, unknown: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut pos = 0;
    while let Some(i) = src[pos..].find("{{<") {
        let start = pos + i;
        let Some(e) = src[start..].find(">}}") else {
            break;
        };
        let end = start + e + 3;
        out.push_str(&src[pos..start]);
        let inner = src[start + 3..start + e]
            .trim()
            .trim_end_matches('/')
            .trim();
        let (name, attrs) = parse_open(inner);
        match render(&name, &attrs, "", unknown) {
            Some(md) => out.push_str(&md),
            None => {
                unknown.push(format!("{{{{< {} />}}}}", name));
                out.push_str(&src[start..end]);
            }
        }
        pos = end;
    }
    out.push_str(&src[pos..]);
    out
}

struct Tag {
    start: usize,
    end: usize,
    inner: String,
}

/// The next `{% … %}` at or after `from`.
fn next_tag(s: &str, from: usize) -> Option<Tag> {
    let start = from + s[from..].find("{%")?;
    let close = start + 2 + s[start + 2..].find("%}")?;
    let inner = s[start + 2..close].trim_matches('-').trim().to_string();
    Some(Tag {
        start,
        end: close + 2,
        inner,
    })
}

fn conv(src: &str, unknown: &mut Vec<String>) -> String {
    let mut out = String::new();
    let mut pos = 0;
    while let Some(tag) = next_tag(src, pos) {
        out.push_str(&src[pos..tag.start]);
        if tag.inner == "raw" {
            // Verbatim up to {% endraw %}.
            let mut p = tag.end;
            let mut done = false;
            while let Some(t) = next_tag(src, p) {
                if t.inner == "endraw" {
                    out.push_str(&src[tag.end..t.start]);
                    pos = t.end;
                    done = true;
                    break;
                }
                p = t.end;
            }
            if !done {
                unknown.push("{% raw %} without {% endraw %}".into());
                out.push_str(&src[tag.start..tag.end]);
                pos = tag.end;
            }
            continue;
        }
        if let Some(open) = tag.inner.strip_prefix('<') {
            if !open.starts_with('/') {
                let self_closing = open.trim_end().ends_with("/>");
                let open = open
                    .trim_end()
                    .trim_end_matches('>')
                    .trim_end_matches('/')
                    .trim();
                let (name, attrs) = parse_open(open);
                let (body, after) = if self_closing {
                    (String::new(), tag.end)
                } else {
                    match find_close(src, tag.end, &name) {
                        Some((body_end, after)) => (src[tag.end..body_end].to_string(), after),
                        None => {
                            unknown.push(format!("{{% <{}> %}} without its closing tag", name));
                            out.push_str(&src[tag.start..tag.end]);
                            pos = tag.end;
                            continue;
                        }
                    }
                };
                match render(&name, &attrs, &body, unknown) {
                    Some(md) => out.push_str(&md),
                    None => {
                        unknown.push(format!("{{% <{}> %}}", name));
                        out.push_str(&src[tag.start..after]);
                    }
                }
                pos = after;
                continue;
            }
        }
        unknown.push(format!("{{% {} %}}", tag.inner));
        out.push_str(&src[tag.start..tag.end]);
        pos = tag.end;
    }
    out.push_str(&src[pos..]);
    out
}

/// End of the body and end of the closing tag for component `name` opened
/// before `from`, counting nested components of the same name.
fn find_close(s: &str, from: usize, name: &str) -> Option<(usize, usize)> {
    let mut depth = 0;
    let mut p = from;
    while let Some(t) = next_tag(s, p) {
        if let Some(rest) = t.inner.strip_prefix("</") {
            if rest.trim_end_matches('>').trim() == name {
                if depth == 0 {
                    return Some((t.start, t.end));
                }
                depth -= 1;
            }
        } else if let Some(rest) = t.inner.strip_prefix('<') {
            let self_closing = rest.trim_end().ends_with("/>");
            let (n, _) = parse_open(
                rest.trim_end()
                    .trim_end_matches('>')
                    .trim_end_matches('/')
                    .trim(),
            );
            if n == name && !self_closing {
                depth += 1;
            }
        }
        p = t.end;
    }
    None
}

/// `name key="v" key2='w' key3=3` → name, attributes.
fn parse_open(s: &str) -> (String, BTreeMap<String, String>) {
    let s = s.trim();
    let name_end = s.find(|c: char| c.is_whitespace()).unwrap_or(s.len());
    let name = s[..name_end].to_string();
    let mut attrs = BTreeMap::new();
    let mut rest = s[name_end..].trim_start();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq].trim().trim_start_matches(',').trim().to_string();
        let after = rest[eq + 1..].trim_start();
        let (val, next) = if let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'')
        {
            match after[1..].find(q) {
                Some(e) => (after[1..1 + e].to_string(), &after[2 + e..]),
                None => (after[1..].to_string(), ""),
            }
        } else {
            let e = after.find(char::is_whitespace).unwrap_or(after.len());
            (after[..e].to_string(), &after[e..])
        };
        attrs.insert(key, val);
        rest = next.trim_start();
    }
    (name, attrs)
}

/// Trim blank lines at both ends; keep inner indentation.
fn trim_block(s: &str) -> &str {
    s.trim_matches(|c| c == '\n' || c == '\r').trim_end()
}

fn quote(head: &str, body: &str) -> String {
    let mut out = String::from("\n");
    out.push_str(head);
    out.push('\n');
    for line in body.lines() {
        if line.trim().is_empty() {
            out.push_str(">\n");
        } else {
            out.push_str("> ");
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn render(
    name: &str,
    attrs: &BTreeMap<String, String>,
    body: &str,
    unknown: &mut Vec<String>,
) -> Option<String> {
    let a = |k: &str| attrs.get(k).map(String::as_str).unwrap_or("");
    Some(match name {
        "mermaid" => format!("\n```mermaid\n{}\n```\n", trim_block(body)),
        "note" => {
            let inner = conv(trim_block(body), unknown);
            let alert = match a("kind") {
                "tip" => "TIP",
                "warning" => "WARNING",
                "danger" => "CAUTION",
                _ => "NOTE",
            };
            quote(&format!("> [!{}]", alert), &inner)
        }
        "insight" => {
            let inner = conv(trim_block(body), unknown);
            quote("> [!NOTE]\n> **Insight**\n>", &inner)
        }
        "lang" => {
            let inner = conv(trim_block(body), unknown);
            match a("code") {
                "note" => quote("> [!NOTE]\n> **EN → DE** (translation note)\n>", &inner),
                code if !code.is_empty() => {
                    format!("\n<!-- lang: {} -->\n\n{}\n\n<!-- /lang -->\n", code, inner)
                }
                _ => return None,
            }
        }
        "tree" => {
            let mut out = String::from("\n");
            if !a("root").is_empty() {
                out.push_str(&format!("`{}`\n\n", a("root")));
            }
            for line in body.lines() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let mut parts = line.splitn(2, " | ");
                let name = parts.next().unwrap_or("").trim();
                match parts.next() {
                    Some(desc) => out.push_str(&format!("- `{}` — {}\n", name, desc.trim())),
                    None => out.push_str(&format!("- `{}`\n", name)),
                }
            }
            out
        }
        "poster" => {
            let src = format!("/{}", a("src").trim_start_matches('/'));
            let cap = if a("caption").is_empty() {
                "Poster"
            } else {
                a("caption")
            };
            format!("![{}]({})", cap, src)
        }
        "extref" => {
            // The pinned tag lives in data/docs, which the twin does not read:
            // link the repo and name the page id, so no figure is invented.
            let t = a("target").trim_start_matches("extref://");
            let loc = t.split('#').next().unwrap_or("");
            let repo = loc.split('/').next().unwrap_or("");
            if repo.is_empty() || !loc.contains('/') {
                return None;
            }
            let label = if a("text").is_empty() { loc } else { a("text") };
            format!("[{label}](https://github.com/pulseengine/{repo})")
        }
        "factory_views" => {
            "*(An interactive diagram with three views of the tools is on the HTML page.)*"
                .to_string()
        }
        "figure" => {
            let alt = if a("alt").is_empty() {
                a("caption")
            } else {
                a("alt")
            };
            let mut out = format!("![{}]({})", alt, a("src"));
            if !a("caption").is_empty() {
                out.push_str(&format!("\n\n*{}*", a("caption")));
            }
            out
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mermaid_becomes_fenced() {
        let c = convert("a\n\n{% <mermaid> %}\ngraph LR\n  A --> B\n{% </mermaid> %}\n\nb\n");
        assert!(c.unknown.is_empty());
        assert!(
            c.text.contains("```mermaid\ngraph LR\n  A --> B\n```"),
            "{}",
            c.text
        );
        assert!(!c.text.contains("{%"));
    }

    #[test]
    fn note_kinds_become_alerts() {
        let c = convert("{% <note kind=\"warning\"> %}\nCareful.\n\nTwo.\n{% </note> %}");
        assert_eq!(c.text, "\n> [!WARNING]\n> Careful.\n>\n> Two.\n");
        let c = convert("{% <note kind=\"danger\"> %}x{% </note> %}");
        assert!(c.text.contains("[!CAUTION]"));
        let c = convert("{% <note> %}x{% </note> %}");
        assert!(c.text.contains("[!NOTE]"));
    }

    #[test]
    fn nested_components_convert() {
        let c = convert("{% <lang code=\"de\"> %}\nHallo\n{% <note kind=\"tip\"> %}\nTipp\n{% </note> %}\n{% </lang> %}");
        assert!(c.unknown.is_empty(), "{:?}", c.unknown);
        assert!(c.text.contains("<!-- lang: de -->"));
        assert!(c.text.contains("> [!TIP]\n> Tipp"));
        assert!(!c.text.contains("{%"));
    }

    #[test]
    fn raw_is_verbatim() {
        let c = convert("x {% raw %}{{file}}{% endraw %}::{% raw %}{{symbol}}{% endraw %} y");
        assert_eq!(c.text, "x {{file}}::{{symbol}} y");
    }

    #[test]
    fn tree_and_poster() {
        let c = convert("{% <tree root=\"scripts/\"> %}\nA.md | first\nB.md\n{% </tree> %}");
        assert!(
            c.text
                .contains("`scripts/`\n\n- `A.md` — first\n- `B.md`\n"),
            "{}",
            c.text
        );
        let c = convert("{% <poster src=\"p.svg\" caption=\"How it flows.\"> %}{% </poster> %}");
        assert_eq!(c.text, "![How it flows.](/p.svg)");
    }

    #[test]
    fn inline_form() {
        let c = convert("a {{< figure src=\"img.png\", alt=\"Alt\", caption=\"Cap\" />}} b");
        assert!(c.unknown.is_empty(), "{:?}", c.unknown);
        assert_eq!(c.text, "a ![Alt](img.png)\n\n*Cap* b");
        let c = convert("{{< nope />}}");
        assert_eq!(c.unknown.len(), 1);
        assert!(c.text.contains("{{<"));
    }

    #[test]
    fn extref_becomes_a_repo_link() {
        let c = convert("see {{< extref target=\"extref://loom/how-to/optimize#run\" />}}.");
        assert!(c.unknown.is_empty(), "{:?}", c.unknown);
        assert_eq!(c.text, "see [loom/how-to/optimize](https://github.com/pulseengine/loom).");
        let c = convert("{{< extref target=\"extref://loom\" />}}");
        assert_eq!(c.unknown.len(), 1);
    }

    #[test]
    fn unknown_is_kept_and_reported() {
        let c = convert("{% <frobnicate x=\"1\"> %}body{% </frobnicate> %}");
        assert_eq!(c.unknown.len(), 1);
        assert!(c.text.contains("{% <frobnicate"));
        let c = convert("{% <note> %}never closed");
        assert_eq!(c.unknown.len(), 1);
        assert!(c.text.contains("{%"));
    }
}
