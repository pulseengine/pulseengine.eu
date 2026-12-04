//! `llms`: /llms.txt in the llmstxt.org format (H1 site name, blockquote
//! summary, a short paragraph, then H2 sections of `- [name](url): notes`
//! links, `## Optional` last) and /llms-full.txt (every twin in one file).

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
        "\n## Optional\n\n- [llms-full.txt]({}/llms-full.txt): every twin above in one file\n",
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

pub fn write(content: &Content, site_dir: &Path) -> Result<(usize, usize), String> {
    let a = llms_txt(content, site_dir);
    let b = llms_full_txt(content, site_dir)?;
    let pa = site_dir.join("llms.txt");
    let pb = site_dir.join("llms-full.txt");
    fs::write(&pa, &a).map_err(|e| format!("{}: {}", pa.display(), e))?;
    fs::write(&pb, &b).map_err(|e| format!("{}: {}", pb.display(), e))?;
    Ok((a.len(), b.len()))
}
