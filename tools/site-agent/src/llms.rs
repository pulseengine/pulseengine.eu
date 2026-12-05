//! `llms`: /llms.txt in the llmstxt.org format (H1 site name, blockquote
//! summary, a short paragraph, then H2 sections of `- [name](url): notes`
//! links, `## Optional` last), /llms-full.txt (every twin in one file), and
//! the two "expanded context" files of the llms_txt2ctx tooling:
//! /llms-ctx.txt (the llms.txt header plus every linked twin outside
//! `## Optional`) and /llms-ctx-full.txt (the same, Optional included), each
//! twin wrapped in `<doc title url>` inside one `<project title summary>`.

use crate::model::{Content, Doc, Kind, Site};
use crate::twin::one_line;
use std::fs;
use std::path::Path;

/// Areas the site navigation does not link, with the reason, taken from the
/// comment in templates/base.html. Their twins are listed under `## Optional`.
pub const OPTIONAL_AREAS: &[(&str, &str)] = &[(
    "docs",
    "not linked from the site navigation while it is revised",
)];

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

fn item(d: &Doc, site: &Site, home: bool) -> String {
    let name = if home { "Home" } else { d.title.as_str() };
    let mut notes = String::new();
    if let Some(date) = &d.date {
        notes.push_str(date);
        notes.push_str(". ");
    }
    notes.push_str(&one_line(&d.description));
    let notes = notes.trim().trim_end_matches(". ").to_string();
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
            "layers.json",
            "varve layer metadata, fetched from the registry at deploy (rendered at /layers/)",
        ),
        (
            "reports/index.json",
            "index of versioned verification reports, fetched at deploy (listed at /reports/)",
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
    out.push_str(
        "Everything here is work in progress: the tools are pre-1.0 and none of them is \
production-ready. Every page on this site has a markdown twin at its URL followed by \
`index.md` (for example ",
    );
    out.push_str(&format!(
        "{0}/blog/ has {0}/blog/index.md). The links below go to the twins; \
[llms-full.txt]({0}/llms-full.txt) holds all of them in one file, and \
[api/index.json]({0}/api/index.json) lists the JSON indexes of pages and posts.\n",
        site.base_url
    ));
    let mut optional = String::new();
    for g in groups(content) {
        let mut body = String::new();
        for d in &g.docs {
            body.push_str(&item(d, site, d.path == "/"));
        }
        match g.note {
            Some(note) => {
                optional.push_str(&format!("\n### {} ({})\n\n", g.title, note));
                optional.push_str(&body);
            }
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
