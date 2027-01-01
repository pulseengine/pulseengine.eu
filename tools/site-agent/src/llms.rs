//! `llms`: /llms.txt in the llmstxt.org format (H1 site name, blockquote
//! summary, a short paragraph, then H2 sections of `- [name](url): notes`
//! links, `## Optional` last), /llms-full.txt (every twin in one file), and
//! the two "expanded context" files of the llms_txt2ctx tooling:
//! /llms-ctx.txt (the llms.txt header plus every linked twin outside
//! `## Optional`) and /llms-ctx-full.txt (the same, Optional included), each
//! twin wrapped in `<doc title url>` inside one `<project title summary>`.

use crate::model::{Content, Doc, Kind, Site};
use crate::twin::one_line;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Areas the site navigation does not link, with a note taken from the
/// comment in templates/base.html. Their twins are listed directly under
/// `## Optional`, the note appended to each entry: the llms.txt format allows
/// an H1, a blockquote and H2 sections only, so there is no H3 per area.
pub const OPTIONAL_AREAS: &[(&str, &str)] = &[("docs", "revised, not in navigation")];

/// Pages a tool writes from data, one per tool and version. There are hundreds
/// and their section's page lists them, so they go under `## Optional` too,
/// while that page itself stays where the other pages are.
pub const GENERATED: (&str, &str) = ("report.html", "one tool in one version");

/// Areas listed before the others, in this order.
const FIRST_AREAS: &[&str] = &["blog", "publications"];

pub struct Group<'a> {
    pub title: String,
    pub note: Option<&'static str>,
    pub docs: Vec<&'a Doc>,
}

/// The pages by area: "Pages" (home, root pages, and top-level sections
/// without pages of their own), then one group per top-level section that
/// has pages, then the optional areas.
pub fn groups(content: &Content) -> Vec<Group<'_>> {
    let mut pages = Group {
        title: "Pages".into(),
        note: None,
        docs: Vec::new(),
    };
    if let Some(h) = content.get("/") {
        pages.docs.push(h);
    }
    let mut areas: Vec<Group> = Vec::new();
    let mut tops: Vec<&Doc> = content
        .docs
        .iter()
        .filter(|d| d.parent.as_deref() == Some("/"))
        .collect();
    tops.sort_by(|a, b| a.title.cmp(&b.title));
    for top in tops {
        if top.kind == Kind::Page {
            pages.docs.push(top);
            continue;
        }
        let mut docs = Vec::new();
        collect(content, top, &mut docs);
        let generated: Vec<&Doc> = docs
            .iter()
            .copied()
            .filter(|d| d.template == GENERATED.0)
            .collect();
        docs.retain(|d| d.template != GENERATED.0);
        if !generated.is_empty() {
            areas.push(Group {
                title: format!("{}, by version", top.title),
                note: Some(GENERATED.1),
                docs: generated,
            });
        }
        if docs.len() == 1 {
            pages.docs.push(top);
            continue;
        }
        let note = OPTIONAL_AREAS
            .iter()
            .find(|(a, _)| *a == top.area())
            .map(|(_, n)| *n);
        areas.push(Group {
            title: top.title.clone(),
            note,
            docs,
        });
    }
    // Pages whose section redirects elsewhere (`redirect_to`, so the section
    // itself is not a doc) still render at their own URL. They get a group
    // named after their area, so llms.txt and llms-full.txt still carry them.
    let mut orphans: BTreeMap<String, Vec<&Doc>> = BTreeMap::new();
    for d in &content.docs {
        if let Some(p) = d.parent.as_deref() {
            if p != "/" && content.get(p).is_none() {
                orphans.entry(d.area().to_string()).or_default().push(d);
            }
        }
    }
    for (area, mut docs) in orphans {
        docs.sort_by(|a, b| b.date.cmp(&a.date).then(a.path.cmp(&b.path)));
        let mut title: Vec<char> = area.chars().collect();
        if let Some(c) = title.first_mut() {
            *c = c.to_ascii_uppercase();
        }
        areas.push(Group {
            title: title.into_iter().collect(),
            note: None,
            docs,
        });
    }
    areas.sort_by_key(|g| {
        let area = g.docs[0].area().to_string();
        let rank = FIRST_AREAS
            .iter()
            .position(|a| *a == area)
            .unwrap_or(FIRST_AREAS.len());
        (g.note.is_some(), rank, area)
    });
    let mut out = vec![pages];
    out.extend(areas);
    out
}

/// A section, then its pages, then each subsection the same way.
fn collect<'a>(content: &'a Content, section: &'a Doc, out: &mut Vec<&'a Doc>) {
    out.push(section);
    let (subs, pages) = content.children(section);
    out.extend(pages);
    for s in subs {
        collect(content, s, out);
    }
}

fn item(d: &Doc, site: &Site, home: bool, area_note: Option<&str>) -> String {
    let name = if home { "Home" } else { d.title.as_str() };
    let mut notes = String::new();
    if let Some(date) = &d.date {
        notes.push_str(date);
        notes.push_str(". ");
    }
    notes.push_str(&one_line(&d.description));
    let mut notes = notes.trim().trim_end_matches(". ").to_string();
    if let Some(n) = area_note {
        if !notes.is_empty() {
            notes.push(' ');
        }
        notes.push_str(&format!("({})", n));
    }
    if notes.is_empty() {
        format!("- [{}]({})\n", name, d.twin_url(site))
    } else {
        format!("- [{}]({}): {}\n", name, d.twin_url(site), notes)
    }
}

/// Data files linked from llms.txt and api/index.json, when present in the
/// build: (path, description).
pub fn data_links(site_dir: &Path) -> Vec<(&'static str, &'static str)> {
    let all: &[(&str, &str)] = &[
        (
            "api/index.json",
            "the JSON indexes and data files of the site, with their shapes",
        ),
        (
            "api/pages.json",
            "every page and section written in markdown: URL, markdown twin, title, description, date, section, tags",
        ),
        (
            "api/posts.json",
            "the blog posts, newest first, same fields",
        ),
        (
            "learn/learn.json",
            "the learning path for agents: exercises in `after` order, each with its pinned command, expected line and verification rule",
        ),
        (
            "layers.json",
            "varve layer metadata, fetched from the registry at deploy (rendered at /layers/)",
        ),
        (
            "reports/index.json",
            "index of versioned verification reports, fetched at deploy (listed at /reports/)",
        ),
        (
            "reports/overview.json",
            "what the published reports say per tool version, by varve layer (rendered at /reports/)",
        ),
        ("atom.xml", "Atom feed of the blog"),
        ("sitemap.xml", "every HTML page"),
    ];
    // The api/ files are this tool's own output (`index` writes them, and
    // `validate` fails if one is missing); the rest are listed when present.
    all.iter()
        .copied()
        .filter(|(p, _)| p.starts_with("api/") || site_dir.join(p).is_file())
        .collect()
}

pub fn llms_txt(content: &Content, site_dir: &Path) -> String {
    let site = &content.site;
    let mut out = format!("# {}\n\n> {}\n\n", site.title, one_line(&site.description));
    // Each URL appears once in this file (validate checks it): the intro
    // names llms-full.txt and the JSON index in words, and their links are in
    // the Optional and Data lists below.
    out.push_str(
        "Everything here is work in progress: most tools are pre-1.0 and none of them is \
production-ready. Every page on this site has a markdown twin at its URL followed by \
`index.md` (for example `/blog/` has `/blog/index.md`). The links below go to the twins. \
The Data section links the JSON index of pages and posts, and the Optional section links \
the files that hold every twin in one place.\n",
    );
    let mut optional = String::new();
    for g in groups(content) {
        let mut body = String::new();
        for d in &g.docs {
            body.push_str(&item(d, site, d.path == "/", g.note));
        }
        match g.note {
            Some(_) => optional.push_str(&body),
            None => out.push_str(&format!("\n## {}\n\n{}", g.title, body)),
        }
    }
    let data = data_links(site_dir);
    if !data.is_empty() {
        out.push_str("\n## Data\n\n");
        for (p, what) in data {
            out.push_str(&format!("- [/{}]({}/{}): {}\n", p, site.base_url, p, what));
        }
    }
    out.push_str(&format!(
        "\n## Optional\n\n- [llms-full.txt]({0}/llms-full.txt): every twin above in one file\n\
- [llms-ctx.txt]({0}/llms-ctx.txt): this file expanded, each linked twin in a `<doc>` element, without the Optional section\n\
- [llms-ctx-full.txt]({0}/llms-ctx-full.txt): the same, the Optional section included\n",
        site.base_url
    ));
    out.push_str(&optional);
    out
}

pub const SEPARATOR: &str =
    "================================================================================";

pub fn llms_full_txt(content: &Content, site_dir: &Path) -> Result<String, String> {
    let site = &content.site;
    let docs = crate::twin::ordered(content);
    let mut out = format!(
        "# {} — every page\n\n> {}\n\nEvery page of {}/ as markdown, in the order of /llms.txt: {} pages. \
Each page starts with a line of `=`, its canonical URL and its markdown twin's URL.\n",
        site.title,
        one_line(&site.description),
        site.base_url,
        docs.len()
    );
    for d in docs {
        let p = site_dir.join(d.twin_rel());
        let text = fs::read_to_string(&p)
            .map_err(|e| format!("{}: {} (run `site-agent twin` first)", p.display(), e))?;
        out.push_str(&format!(
            "\n{}\nURL: {}\nMarkdown: {}\n{}\n\n",
            SEPARATOR,
            d.url(site),
            d.twin_url(site),
            SEPARATOR
        ));
        out.push_str(text.trim_end());
        out.push('\n');
    }
    Ok(out)
}

/// The twins the llms.txt sections link, in llms.txt order, each with
/// whether it sits under `## Optional`. The home page is named "Home", as in
/// llms.txt.
pub fn ctx_docs(content: &Content) -> Vec<(&Doc, bool)> {
    let mut out: Vec<(&Doc, bool)> = Vec::new();
    for g in groups(content) {
        for d in g.docs {
            if !out.iter().any(|(o, _)| o.path == d.path) {
                out.push((d, g.note.is_some()));
            }
        }
    }
    out
}

/// Escapes text for a double-quoted XML attribute value.
pub fn attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub const CTX: &str = "llms-ctx.txt";
pub const CTX_FULL: &str = "llms-ctx-full.txt";

/// llms-ctx.txt (`optional == false`) or llms-ctx-full.txt (`true`): the
/// llms_txt2ctx shape. The header is llms.txt up to its first `## `
/// section; the docs are the twins, unescaped, as llms_txt2ctx writes them.
pub fn llms_ctx_txt(
    content: &Content,
    site_dir: &Path,
    llms: &str,
    optional: bool,
) -> Result<String, String> {
    let site = &content.site;
    let header = match llms.find("\n## ") {
        Some(i) => &llms[..i],
        None => llms,
    };
    let mut out = format!(
        "<project title=\"{}\" summary=\"{}\">\n{}\n",
        attr(&site.title),
        attr(&one_line(&site.description)),
        header.trim_end()
    );
    for (d, is_optional) in ctx_docs(content) {
        if is_optional && !optional {
            continue;
        }
        let p = site_dir.join(d.twin_rel());
        let text = fs::read_to_string(&p)
            .map_err(|e| format!("{}: {} (run `site-agent twin` first)", p.display(), e))?;
        let title = if d.path == "/" {
            "Home"
        } else {
            d.title.as_str()
        };
        out.push_str(&format!(
            "<doc title=\"{}\" url=\"{}\">\n{}\n</doc>\n",
            attr(title),
            attr(&d.twin_url(site)),
            text.trim_end()
        ));
    }
    out.push_str("</project>\n");
    Ok(out)
}

/// Writes llms.txt, llms-full.txt, llms-ctx.txt and llms-ctx-full.txt;
/// returns their sizes in that order.
pub fn write(content: &Content, site_dir: &Path) -> Result<[usize; 4], String> {
    let a = llms_txt(content, site_dir);
    let b = llms_full_txt(content, site_dir)?;
    let c = llms_ctx_txt(content, site_dir, &a, false)?;
    let d = llms_ctx_txt(content, site_dir, &a, true)?;
    for (name, text) in [
        ("llms.txt", &a),
        ("llms-full.txt", &b),
        (CTX, &c),
        (CTX_FULL, &d),
    ] {
        let p = site_dir.join(name);
        fs::write(&p, text).map_err(|e| format!("{}: {}", p.display(), e))?;
    }
    Ok([a.len(), b.len(), c.len(), d.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_pages_are_optional_and_their_section_is_not() {
        let doc = |path: &str, kind, template: &str, parent: &str| Doc {
            kind,
            source: format!("{path}.md"),
            path: path.into(),
            title: path.into(),
            description: String::new(),
            date: None,
            tags: Vec::new(),
            template: template.into(),
            body: String::new(),
            parent: Some(parent.into()),
            weight: None,
            sort_by: None,
        };
        let content = Content {
            site: Site {
                base_url: "https://x".into(),
                title: "x".into(),
                description: "x".into(),
            },
            docs: vec![
                doc("/reports/", Kind::Section, "reports.html", "/"),
                doc("/reports/a/1/", Kind::Page, GENERATED.0, "/reports/"),
            ],
            by_source: BTreeMap::new(),
        };
        let seen: Vec<(String, bool)> = groups(&content)
            .iter()
            .flat_map(|g| g.docs.iter().map(|d| (d.path.clone(), g.note.is_some())))
            .collect();
        assert_eq!(
            seen,
            [
                ("/reports/".to_string(), false),
                ("/reports/a/1/".to_string(), true)
            ]
        );
    }
}
