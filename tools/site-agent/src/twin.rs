//! `twin`: a markdown twin at `<page path>index.md` for every published page
//! and section, next to its `index.html`.

use crate::convert;
use crate::html;
use crate::model::{body_from, BodyFrom, Content, Doc, Kind, Site};
use std::fs;
use std::path::Path;

/// Shipped data files a rendered page is drawn from, linked from that page's
/// twin when the file is in the build. Linked, never copied.
pub const DATA_FILES: &[(&str, &str, &str)] = &[
    (
        "/layers/",
        "layers.json",
        "the varve layer metadata this page renders, fetched from the registry at deploy",
    ),
    (
        "/reports/",
        "reports/index.json",
        "the index of versioned verification reports this page lists, fetched at deploy",
    ),
    (
        "/reports/",
        "reports/overview.json",
        "every layer's rows, of which this page shows the newest layer's",
    ),
];

/// YAML string: JSON's escaping is valid YAML double-quoted style.
fn y(s: &str) -> String {
    serde_json::Value::String(s.to_string()).to_string()
}

/// `@/blog/x.md#a` → the page's canonical URL. Unresolved links stay as
/// they are and `validate` reports them.
pub fn resolve_internal_links(text: &str, content: &Content) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("@/") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let end = after
            .find(|c: char| {
                c.is_whitespace() || c == ')' || c == '#' || c == '"' || c == '>' || c == ']'
            })
            .unwrap_or(after.len());
        let target = &after[..end];
        match content.by_source.get(target) {
            Some(path) => {
                out.push_str(&content.site.base_url);
                out.push_str(path);
            }
            None => out.push_str(&rest[i..i + 2 + end]),
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

pub struct Twin {
    pub rel: String,
    pub text: String,
    pub unknown: Vec<String>,
}

fn listing(content: &Content, doc: &Doc, site: &Site) -> String {
    let (subs, pages) = content.children(doc);
    if subs.is_empty() && pages.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n\n## In this section\n\n");
    for d in subs.iter().chain(pages.iter()) {
        out.push_str(&format!("- [{}]({})", d.title, d.twin_url(site)));
        if let Some(date) = &d.date {
            out.push_str(&format!(" ({})", date));
        }
        if !d.description.is_empty() {
            out.push_str(&format!(": {}", one_line(&d.description)));
        }
        out.push('\n');
    }
    out
}

/// Runs of blank lines down to one, outside fenced code (a removed
/// shortcode tag leaves its own blank lines behind).
pub fn squeeze_blank_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut fence = false;
    let mut blank = 0;
    for line in s.lines() {
        if line.trim_start().starts_with("```") {
            fence = !fence;
        }
        if !fence && line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line.trim_end_matches('\r'));
        out.push('\n');
    }
    out
}

pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn build(content: &Content, doc: &Doc, site_dir: &Path) -> Result<Twin, String> {
    let site = &content.site;
    let from = body_from(&doc.template).ok_or_else(|| {
        format!(
            "{}: template {} is not classified in tools/site-agent/src/model.rs body_from()",
            doc.source, doc.template
        )
    })?;
    let mut unknown = Vec::new();
    let mut fm = format!("---\ntitle: {}\n", y(&doc.title));
    if !doc.description.is_empty() {
        fm.push_str(&format!(
            "description: {}\n",
            y(&one_line(&doc.description))
        ));
    }
    if let Some(d) = &doc.date {
        fm.push_str(&format!("date: {}\n", d));
    }
    fm.push_str(&format!("canonical_url: {}\n---\n\n", y(&doc.url(site))));

    let body = match from {
        BodyFrom::Source | BodyFrom::Listing => {
            let c = convert::convert(&doc.body);
            unknown.extend(c.unknown);
            let text = resolve_internal_links(&c.text, content).replace(
                "<!-- factory-views-component -->",
                "*(An interactive diagram with three views of the tools is on the HTML page.)*",
            );
            // templates/product.html puts `extra.figures[N-1]` at each
            // `<!-- product:figure:N -->` marker.
            let text = (1..=9).fold(text, |t, n| {
                t.replace(
                    &format!("<!-- product:figure:{} -->", n),
                    "*(A figure illustrating this is on the HTML page.)*",
                )
            });
            // templates/products.html puts the product cards here; the twin
            // lists the pages at its end instead.
            let text = text.replace(
                "<!-- products:cards -->",
                "*(The product cards are listed under \"In this section\" below.)*",
            );
            let mut b = format!("# {}\n\n", doc.title);
            if !doc.description.is_empty() {
                b.push_str(&format!("> {}\n\n", one_line(&doc.description)));
            }
            b.push_str(squeeze_blank_lines(&text).trim());
            b
        }
        BodyFrom::Rendered => {
            let html_path = site_dir.join(doc.html_rel());
            let page = fs::read_to_string(&html_path)
                .map_err(|e| format!("{}: {} (run `zola build` first)", html_path.display(), e))?;
            let main = html::main_of(&page)
                .ok_or_else(|| format!("{}: no <main> element", html_path.display()))?;
            let md = if FOREIGN_TEXT.contains(&doc.template.as_str()) {
                html::to_markdown(&keep_text(main))
            } else {
                html::to_markdown(main)
            };
            let mut b = String::from(
                "<!-- This page is drawn from data by its template, so this twin is the text of\n     the rendered page, converted to markdown at build time. -->\n\n",
            );
            if !md.starts_with("# ") {
                b.push_str(&format!("# {}\n\n", doc.title));
            }
            b.push_str(md.trim());
            b
        }
    };
    let mut text = fm + &body;
    let data: Vec<_> = DATA_FILES
        .iter()
        .filter(|(p, f, _)| *p == doc.path && site_dir.join(f).is_file())
        .collect();
    if !data.is_empty() {
        text.push_str("\n\n## Data\n\n");
        for (_, f, what) in data {
            text.push_str(&format!("- [/{}]({}/{}): {}\n", f, site.base_url, f, what));
        }
    }
    if doc.kind == Kind::Section {
        text.push_str(&listing(content, doc, site));
    }
    let text = text.trim_end().to_string() + "\n";
    Ok(Twin {
        rel: doc.twin_rel(),
        text,
        unknown,
    })
}

/// Templates that show text read from published reports.
const FOREIGN_TEXT: [&str; 2] = ["reports.html", "report.html"];

/// Keeps text that looks like a tag or a markdown link as text in the twin.
/// The page's own tags and links are elements, so they are not touched.
fn keep_text(html: &str) -> String {
    html.replace("&lt;", "&amp;lt;")
        .replace("&#60;", "&amp;lt;")
        .replace("&#x3c;", "&amp;lt;")
        .replace("](", "]\\(")
}

/// Writes every twin; returns (count, warnings).
pub fn write_all(content: &Content, site_dir: &Path) -> Result<(usize, Vec<String>), String> {
    let mut warnings = Vec::new();
    let mut n = 0;
    for doc in &content.docs {
        let t = build(content, doc, site_dir)?;
        for u in &t.unknown {
            warnings.push(format!(
                "{}: left in place, not understood: {}",
                doc.source, u
            ));
        }
        let path = site_dir.join(&t.rel);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
        }
        fs::write(&path, &t.text).map_err(|e| format!("{}: {}", path.display(), e))?;
        n += 1;
    }
    Ok((n, warnings))
}

/// The twins in llms order: home, top-level pages and sections, then each
/// area's pages. Used by `llms` (both files) so the order is one decision.
pub fn ordered(content: &Content) -> Vec<&Doc> {
    let mut out: Vec<&Doc> = Vec::new();
    if let Some(home) = content.get("/") {
        out.push(home);
    }
    for g in crate::llms::groups(content) {
        for d in g.docs {
            if !out.iter().any(|o| o.path == d.path) {
                out.push(d);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_reports_stays_text() {
        let page = r#"<p><a href="/x/">ok</a> &lt;img src=x&gt; &#60;b&#x3c; [a](b:c)</p>"#;
        assert_eq!(
            html::to_markdown(&keep_text(page)).trim(),
            r"[ok](/x/) &lt;img src=x> &lt;b&lt; [a]\(b:c)"
        );
    }
}
