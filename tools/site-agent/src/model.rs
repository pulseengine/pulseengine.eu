//! The site as Zola sees it: config.toml, and every page and section under
//! content/ with the URL path Zola gives it.
//!
//! The URL rules are Zola's (date prefix stripped from the file name, every
//! path component slugified, `slug` and `path` front matter honoured).
//! `validate` checks the result against the built site: a page whose HTML is
//! not where these rules put it fails the build, so a divergence from Zola
//! cannot go unnoticed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Site {
    /// No trailing slash, e.g. `https://pulseengine.eu`.
    pub base_url: String,
    pub title: String,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Page,
    Section,
}

/// Where a twin's body comes from, decided by the page's template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyFrom {
    /// The template renders the markdown body and chrome only: the twin is
    /// the markdown source.
    Source,
    /// A listing section: the markdown source plus the generated list of
    /// its pages (every section twin gets that list).
    Listing,
    /// The template renders data the markdown does not hold (evidence
    /// figures, timeline, layers): the twin is the rendered page's `<main>`
    /// as markdown, and says so.
    Rendered,
}

/// Every template in templates/ that renders a page or section, and which
/// body its twin carries. A template missing here makes `twin` fail, so a new
/// page type is classified on purpose rather than by default.
pub fn body_from(template: &str) -> Option<BodyFrom> {
    match template {
        "blog-page.html" | "page.html" | "docs.html" | "docs-section.html" | "section.html"
        | "paper.html" | "talk.html" | "tools.html" | "product.html" => Some(BodyFrom::Source),
        "blog.html" | "publications.html" | "products.html" => Some(BodyFrom::Listing),
        "index.html" | "how-it-works.html" | "evidence.html" | "writing.html" | "layers.html"
        | "reports.html" | "report.html" | "timeline.html" | "adopt.html" | "learn.html"
        | "exercise.html" | "tested-checks.html" => Some(BodyFrom::Rendered),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct Doc {
    pub kind: Kind,
    /// Relative to the content directory, `/`-separated.
    pub source: String,
    /// URL path with leading and trailing slash, `/` for the home page.
    pub path: String,
    pub title: String,
    pub description: String,
    pub date: Option<String>,
    pub tags: Vec<String>,
    pub template: String,
    pub body: String,
    /// URL path of the section this belongs to; `None` for the home page.
    pub parent: Option<String>,
    pub weight: Option<i64>,
    /// Sections only: `sort_by` from the front matter.
    pub sort_by: Option<String>,
}

impl Doc {
    /// The twin, relative to the output directory: `blog/x/index.md`.
    pub fn twin_rel(&self) -> String {
        format!("{}index.md", self.path.trim_start_matches('/'))
    }
    pub fn html_rel(&self) -> String {
        format!("{}index.html", self.path.trim_start_matches('/'))
    }
    pub fn url(&self, site: &Site) -> String {
        format!("{}{}", site.base_url, self.path)
    }
    pub fn twin_url(&self, site: &Site) -> String {
        format!("{}{}index.md", site.base_url, self.path)
    }
    /// The top-level part of the URL (`blog`, `docs`), or "" for pages at
    /// the root.
    pub fn area(&self) -> &str {
        self.path.trim_matches('/').split('/').next().unwrap_or("")
    }
}

pub struct Content {
    pub site: Site,
    /// Published docs only (no drafts, redirects or `render = false`),
    /// sorted by URL path.
    pub docs: Vec<Doc>,
    /// Source path (relative to content/) to URL path, for `@/` links.
    pub by_source: BTreeMap<String, String>,
}

impl Content {
    pub fn get(&self, path: &str) -> Option<&Doc> {
        self.docs.iter().find(|d| d.path == path)
    }

    /// Direct children of a section, in the section's sort order. Sections
    /// first (by weight, then title), then pages.
    pub fn children(&self, section: &Doc) -> (Vec<&Doc>, Vec<&Doc>) {
        let mut subs: Vec<&Doc> = Vec::new();
        let mut pages: Vec<&Doc> = Vec::new();
        for d in &self.docs {
            if d.parent.as_deref() == Some(section.path.as_str()) {
                match d.kind {
                    Kind::Section => subs.push(d),
                    Kind::Page => pages.push(d),
                }
            }
        }
        subs.sort_by(|a, b| {
            (a.weight.unwrap_or(i64::MAX), &a.title).cmp(&(b.weight.unwrap_or(i64::MAX), &b.title))
        });
        sort_pages(&mut pages, section.sort_by.as_deref());
        (subs, pages)
    }
}

pub fn sort_pages(pages: &mut [&Doc], sort_by: Option<&str>) {
    match sort_by {
        Some("date") => pages.sort_by(|a, b| b.date.cmp(&a.date).then(a.title.cmp(&b.title))),
        Some("weight") => pages.sort_by(|a, b| {
            (a.weight.unwrap_or(i64::MAX), &a.title).cmp(&(b.weight.unwrap_or(i64::MAX), &b.title))
        }),
        _ => pages.sort_by(|a, b| a.title.cmp(&b.title)),
    }
}

/// Zola's default `slugify_paths = "on"`: lowercase ASCII letters and digits,
/// everything else a separator, separators collapsed and trimmed.
pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c.to_ascii_lowercase());
        } else {
            dash = true;
        }
    }
    out
}

/// Zola takes a leading `YYYY-MM-DD_` or `YYYY-MM-DD-` off a page's file name.
pub fn strip_date_prefix(stem: &str) -> &str {
    let b = stem.as_bytes();
    let is_date = b.len() > 11
        && b[..10].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
        && (b[10] == b'-' || b[10] == b'_');
    if is_date {
        &stem[11..]
    } else {
        stem
    }
}

fn dir_path(components: &[String]) -> String {
    let mut p = String::from("/");
    for c in components {
        let s = slugify(c);
        if !s.is_empty() {
            p.push_str(&s);
            p.push('/');
        }
    }
    p
}

/// Splits `+++`-fenced TOML front matter from the body.
pub fn split_front_matter(text: &str) -> Result<(toml::Table, String), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = text
        .strip_prefix("+++\n")
        .or_else(|| text.strip_prefix("+++\r\n"))
        .ok_or("does not start with +++ front matter")?;
    let mut fm_end = None;
    let mut off = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "+++" {
            fm_end = Some((off, off + line.len()));
            break;
        }
        off += line.len();
    }
    let (a, b) = fm_end.ok_or("front matter is not closed with +++")?;
    let table: toml::Table = rest[..a]
        .parse()
        .map_err(|e: toml::de::Error| format!("front matter: {}", e.message()))?;
    Ok((table, rest[b..].to_string()))
}

fn s(t: &toml::Table, k: &str) -> Option<String> {
    t.get(k).and_then(|v| v.as_str()).map(|v| v.to_string())
}

fn b(t: &toml::Table, k: &str) -> Option<bool> {
    t.get(k).and_then(|v| v.as_bool())
}

fn date(t: &toml::Table) -> Option<String> {
    match t.get("date") {
        Some(toml::Value::Datetime(d)) => Some(d.to_string()),
        Some(toml::Value::String(s)) => Some(s.clone()),
        _ => None,
    }
}

pub fn read_site(config: &Path) -> Result<Site, String> {
    let text = fs::read_to_string(config).map_err(|e| format!("{}: {}", config.display(), e))?;
    let t: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| format!("{}: {}", config.display(), e.message()))?;
    let base_url = s(&t, "base_url").ok_or_else(|| format!("{}: no base_url", config.display()))?;
    Ok(Site {
        base_url: base_url.trim_end_matches('/').to_string(),
        title: s(&t, "title").unwrap_or_default(),
        description: s(&t, "description").unwrap_or_default(),
    })
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, out)?;
        } else if p.extension().and_then(|e| e.to_str()) == Some("md") {
            out.push(p);
        }
    }
    Ok(())
}

struct Raw {
    rel: Vec<String>,
    fm: toml::Table,
    body: String,
}

pub fn load(content_dir: &Path, config: &Path) -> Result<Content, String> {
    let site = read_site(config)?;
    let mut files = Vec::new();
    walk(content_dir, &mut files)?;
    let mut raws = Vec::new();
    for f in &files {
        let rel: Vec<String> = f
            .strip_prefix(content_dir)
            .map_err(|_| format!("{} is outside {}", f.display(), content_dir.display()))?
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        // The config has no extra languages, so `x.de.md` is not a
        // translation to Zola either: the dots are part of the name.
        let text = fs::read_to_string(f).map_err(|e| format!("{}: {}", f.display(), e))?;
        let (fm, body) =
            split_front_matter(&text).map_err(|e| format!("{}: {}", f.display(), e))?;
        raws.push(Raw { rel, fm, body });
    }

    // Sections first: pages inherit page_template from them.
    let mut section_tpl: BTreeMap<Vec<String>, Option<String>> = BTreeMap::new();
    let mut section_dirs: Vec<Vec<String>> = Vec::new();
    for r in &raws {
        if r.rel.last().map(String::as_str) == Some("_index.md") {
            let dir = r.rel[..r.rel.len() - 1].to_vec();
            section_tpl.insert(dir.clone(), s(&r.fm, "page_template"));
            section_dirs.push(dir);
        }
    }
    let inherited_tpl = |dir: &[String]| -> Option<String> {
        let mut d = dir.to_vec();
        loop {
            if let Some(Some(t)) = section_tpl.get(&d) {
                return Some(t.clone());
            }
            if d.is_empty() {
                return None;
            }
            d.pop();
        }
    };

    let mut docs = Vec::new();
    let mut by_source = BTreeMap::new();
    for r in raws {
        let name = r.rel.last().cloned().unwrap_or_default();
        let source = r.rel.join("/");
        let skip = b(&r.fm, "draft") == Some(true)
            || b(&r.fm, "render") == Some(false)
            || r.fm.contains_key("redirect_to");
        let (kind, path, parent, template) = if name == "_index.md" {
            let dir = &r.rel[..r.rel.len() - 1];
            let path = dir_path(dir);
            let parent = if dir.is_empty() {
                None
            } else {
                Some(dir_path(&dir[..dir.len() - 1]))
            };
            let tpl = s(&r.fm, "template").unwrap_or_else(|| "section.html".into());
            (Kind::Section, path, parent, tpl)
        } else {
            // A directory holding index.md (and no _index.md) is a page bundle.
            let (dir, stem) = if name == "index.md" {
                let dir = r.rel[..r.rel.len() - 1].to_vec();
                if section_dirs.contains(&dir) {
                    return Err(format!("{}: index.md next to _index.md", source));
                }
                let stem = dir.last().cloned().unwrap_or_default();
                (dir[..dir.len().saturating_sub(1)].to_vec(), stem)
            } else {
                (
                    r.rel[..r.rel.len() - 1].to_vec(),
                    name.trim_end_matches(".md").to_string(),
                )
            };
            let parent = dir_path(&dir);
            let path = if let Some(p) = s(&r.fm, "path") {
                let p = p.trim_matches('/');
                if p.is_empty() {
                    "/".to_string()
                } else {
                    format!("/{}/", p)
                }
            } else {
                let slug = match s(&r.fm, "slug") {
                    Some(sl) => slugify(&sl),
                    None => slugify(strip_date_prefix(&stem)),
                };
                format!("{}{}/", parent, slug)
            };
            let tpl = s(&r.fm, "template")
                .or_else(|| inherited_tpl(&dir))
                .unwrap_or_else(|| "page.html".into());
            (Kind::Page, path, Some(parent), tpl)
        };
        if skip {
            continue;
        }
        by_source.insert(source.clone(), path.clone());
        let tags =
            r.fm.get("taxonomies")
                .and_then(|t| t.as_table())
                .and_then(|t| t.get("tags"))
                .and_then(|t| t.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
        docs.push(Doc {
            kind,
            source,
            path,
            title: s(&r.fm, "title").unwrap_or_default(),
            description: s(&r.fm, "description").unwrap_or_default(),
            date: date(&r.fm),
            tags,
            template,
            body: r.body,
            parent,
            weight: r.fm.get("weight").and_then(|v| v.as_integer()),
            sort_by: s(&r.fm, "sort_by"),
        });
    }
    docs.sort_by(|a, b| a.path.cmp(&b.path));
    for w in docs.windows(2) {
        if w[0].path == w[1].path {
            return Err(format!(
                "{} and {} both map to {}",
                w[0].source, w[1].source, w[0].path
            ));
        }
    }
    Ok(Content {
        site,
        docs,
        by_source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zola_slugs() {
        assert_eq!(slugify("meld-v0.1.0"), "meld-v0-1-0");
        assert_eq!(slugify("Hello, World"), "hello-world");
        assert_eq!(slugify("--a__b--"), "a-b");
        assert_eq!(strip_date_prefix("2026-03-02-hello-world"), "hello-world");
        assert_eq!(strip_date_prefix("2026-03-02_hello"), "hello");
        assert_eq!(strip_date_prefix("about"), "about");
        assert_eq!(strip_date_prefix("2026-03-02"), "2026-03-02");
    }

    #[test]
    fn front_matter() {
        let (t, body) =
            split_front_matter("+++\ntitle = \"x\"\ndate = 2026-01-02\n+++\nbody\n").unwrap();
        assert_eq!(s(&t, "title").as_deref(), Some("x"));
        assert_eq!(date(&t).as_deref(), Some("2026-01-02"));
        assert_eq!(body, "body\n");
        assert!(split_front_matter("no front matter").is_err());
        assert!(split_front_matter("+++\ntitle = \"x\"\n").is_err());
    }
}
