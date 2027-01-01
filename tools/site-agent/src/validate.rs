//! `validate`: the agent-readable surface is complete and clean, or the
//! build fails.
//!
//! - every published page and section was built where the URL rules say, and
//!   has its twin;
//! - every HTML page that advertises a markdown twin has it, and every site
//!   page (one with the site header) advertises one, except tag listings,
//!   redirect stubs and the 404 page;
//! - no twin contains `{%` (a shortcode left unconverted) or an unresolved
//!   `@/` link;
//! - every same-site link in llms.txt and in the twins resolves to a file;
//! - llms.txt has no heading below H2 and no link target twice;
//! - llms-full.txt carries every page; llms-ctx.txt carries every twin
//!   llms.txt links outside `## Optional` once and none inside it, and
//!   llms-ctx-full.txt carries all of them; every api/ JSON file, every linked
//!   data file and every JSON-LD block parses;
//! - no twin, llms file or api file matches a deny-list pattern. Hits are
//!   reported by file, line and pattern number only, never with the pattern
//!   or the matched text, so a private list stays private in a public log.

use crate::html;
use crate::llms;
use crate::model::Content;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};

pub struct DenyList {
    pub name: String,
    pub patterns: Vec<Regex>,
}

/// One regular expression per line; blank lines and `#` comments ignored.
pub fn read_deny_list(path: &Path) -> Result<DenyList, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("deny list {}: {}", path.display(), e))?;
    let mut patterns = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        // The error names the line, not the pattern: the list may be private.
        let re = Regex::new(l).map_err(|_| {
            format!(
                "deny list {}: line {} is not a valid regular expression",
                path.display(),
                n + 1
            )
        })?;
        patterns.push(re);
    }
    let name = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(DenyList { name, patterns })
}

#[derive(Default)]
pub struct Report {
    pub failures: Vec<String>,
    pub pages: usize,
    pub twins: usize,
    pub html_files: usize,
    pub links_checked: usize,
    pub json_ld_blocks: usize,
    pub deny_patterns: usize,
    pub files_scanned: usize,
}

pub(crate) fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

pub(crate) fn rel(site_dir: &Path, p: &Path) -> String {
    p.strip_prefix(site_dir)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// A `data-agent-file` block must parse, and `index` must have written it
/// next to its page: the file there parses to the same value.
fn agent_file_check(
    r: &mut Report,
    site_dir: &Path,
    page: &Path,
    fr: &str,
    name: &str,
    block: &str,
) {
    if !html::agent_file_name_ok(name) {
        r.failures.push(format!(
            "{}: data-agent-file {:?} is not a plain .json file name",
            fr, name
        ));
        return;
    }
    let want: serde_json::Value = match serde_json::from_str(block) {
        Ok(v) => v,
        Err(e) => {
            r.failures.push(format!(
                "{}: agent data block {} does not parse: {}",
                fr, name, e
            ));
            return;
        }
    };
    let file = page.with_file_name(name);
    let have = fs::read_to_string(&file)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    if have.as_ref() != Some(&want) {
        r.failures.push(format!(
            "{} does not match the data-agent-file block in {}; run `site-agent index`",
            rel(site_dir, &file),
            fr
        ));
    }
}

/// Does a same-site URL path resolve to a file in the build?
fn resolves(site_dir: &Path, url_path: &str) -> bool {
    let clean = url_path.split(['#', '?']).next().unwrap_or("");
    let target = site_dir.join(clean.trim_start_matches('/'));
    if clean.ends_with('/') || clean.is_empty() {
        return target.join("index.html").is_file();
    }
    target.is_file() || target.join("index.html").is_file()
}

/// Markdown link targets `](target)` outside fenced code blocks and inline
/// code, with their line numbers.
pub fn md_links(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut fence = false;
    for (n, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        // drop inline code spans
        let mut l = String::new();
        let mut code = false;
        for c in line.chars() {
            if c == '`' {
                code = !code;
                continue;
            }
            if !code {
                l.push(c);
            }
        }
        let mut rest = l.as_str();
        while let Some(i) = rest.find("](") {
            let after = &rest[i + 2..];
            let end = after.find([')', ' ']).unwrap_or(after.len());
            let target = after[..end]
                .trim_matches(|c| c == '<' || c == '>')
                .to_string();
            if !target.is_empty() {
                out.push((n + 1, target));
            }
            rest = &after[end..];
        }
    }
    out
}

/// Resolve a link found in `file_rel` (relative to the site root); `None`
/// for links that leave the site.
fn same_site_path(base_url: &str, file_rel: &str, target: &str) -> Option<String> {
    if let Some(p) = target.strip_prefix(base_url) {
        return Some(if p.is_empty() {
            "/".into()
        } else {
            p.to_string()
        });
    }
    if target.starts_with('/') && !target.starts_with("//") {
        return Some(target.to_string());
    }
    if target.starts_with('#') || target.contains(':') || target.starts_with("//") {
        return None;
    }
    let dir = match file_rel.rfind('/') {
        Some(i) => &file_rel[..=i],
        None => "",
    };
    let mut parts: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in target.split('/') {
        match seg {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let mut p = format!("/{}", parts.join("/"));
    if target.ends_with('/') {
        p.push('/');
    }
    Some(p)
}

fn check_links(r: &mut Report, site_dir: &Path, base_url: &str, file_rel: &str, text: &str) {
    for (line, target) in md_links(text) {
        if let Some(p) = same_site_path(base_url, file_rel, &target) {
            r.links_checked += 1;
            if !resolves(site_dir, &p) {
                r.failures.push(format!(
                    "{}:{}: links to {}, which is not in the build",
                    file_rel, line, p
                ));
            }
        }
    }
}

fn deny_scan(r: &mut Report, lists: &[DenyList], file_rel: &str, text: &str) {
    r.files_scanned += 1;
    for list in lists {
        for (i, re) in list.patterns.iter().enumerate() {
            for (n, line) in text.lines().enumerate() {
                if re.is_match(line) {
                    r.failures.push(format!(
                        "{}:{}: matches pattern {} of deny list {}",
                        file_rel,
                        n + 1,
                        i + 1,
                        list.name
                    ));
                }
            }
        }
    }
}

/// The llms.txt format allows an H1, a blockquote and H2 sections, so a
/// heading of level three or deeper fails; and each link target appears
/// once. Only llms.txt: llms-full.txt and the llms-ctx files concatenate page
/// content, where both are expected.
fn llms_txt_shape(r: &mut Report, text: &str) {
    let mut fence = false;
    for (n, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if !fence && t.starts_with("###") {
            r.failures.push(format!(
                "llms.txt:{}: heading deeper than H2 (llms.txt allows H1, a blockquote and H2 sections)",
                n + 1
            ));
        }
    }
    let mut seen: Vec<(String, usize)> = Vec::new();
    for (line, target) in md_links(text) {
        if let Some((_, first)) = seen.iter().find(|(t, _)| *t == target) {
            r.failures.push(format!(
                "llms.txt:{}: links to {} again (first on line {}); each URL appears once",
                line, target, first
            ));
        } else {
            seen.push((target, line));
        }
    }
}

pub fn run(content: &Content, site_dir: &Path, lists: &[DenyList]) -> Report {
    let mut r = Report {
        deny_patterns: lists.iter().map(|l| l.patterns.len()).sum(),
        ..Default::default()
    };
    let base = content.site.base_url.as_str();
    r.pages = content.docs.len();
    if content.docs.is_empty() {
        r.failures
            .push("no published pages found under content/: nothing was checked".into());
    }

    // 1. every published page was built where expected, and has its twin
    for d in &content.docs {
        if !site_dir.join(d.html_rel()).is_file() {
            r.failures.push(format!(
                "{}: no {} in the build; Zola put this page elsewhere, so site-agent's URL rules no longer match Zola's",
                d.source,
                d.html_rel()
            ));
        }
        let twin = site_dir.join(d.twin_rel());
        let Ok(text) = fs::read_to_string(&twin) else {
            r.failures.push(format!(
                "{}: page {} has no markdown twin {}",
                d.source,
                d.path,
                d.twin_rel()
            ));
            continue;
        };
        r.twins += 1;
        let tr = d.twin_rel();
        for (n, line) in text.lines().enumerate() {
            if line.contains("{%") || line.contains("{{<") {
                r.failures.push(format!(
                    "{}:{}: shortcode syntax (`{{%` or `{{{{<`) left in the twin",
                    tr,
                    n + 1
                ));
            }
            if line.contains("](@/") || line.contains(": @/") {
                r.failures
                    .push(format!("{}:{}: unresolved `@/` internal link", tr, n + 1));
            }
        }
        check_links(&mut r, site_dir, base, &tr, &text);
        deny_scan(&mut r, lists, &tr, &text);
    }

    // 2. every HTML page: advertised twins exist; site pages advertise one;
    //    JSON-LD parses
    let mut files = Vec::new();
    walk(site_dir, &mut files);
    for f in &files {
        if f.extension().and_then(|e| e.to_str()) != Some("html") {
            continue;
        }
        let Ok(page) = fs::read_to_string(f) else {
            continue;
        };
        r.html_files += 1;
        let fr = rel(site_dir, f);
        let alts = html::markdown_alternates(&page);
        for a in &alts {
            let p = a.strip_prefix(base).unwrap_or(a);
            if !resolves(site_dir, p) {
                r.failures.push(format!(
                    "{}: advertises markdown twin {}, which does not exist",
                    fr, a
                ));
            }
        }
        let site_page = page.contains("class=site-logo") || page.contains("class=\"site-logo\"");
        let exempt = fr.starts_with("tags/") || fr == "404.html" || html::is_redirect(&page);
        if alts.is_empty() && site_page && !exempt {
            r.failures.push(format!("{}: site page without a markdown twin (no <link rel=alternate type=text/markdown>)", fr));
        }
        for (name, block) in html::agent_files(&page) {
            agent_file_check(&mut r, site_dir, f, &fr, &name, &block);
        }
        for block in html::json_ld(&page) {
            r.json_ld_blocks += 1;
            if let Err(e) = serde_json::from_str::<serde_json::Value>(&block) {
                r.failures
                    .push(format!("{}: JSON-LD block does not parse: {}", fr, e));
            }
        }
    }

    // 3. llms.txt and llms-full.txt
    for name in ["llms.txt", "llms-full.txt"] {
        match fs::read_to_string(site_dir.join(name)) {
            Err(_) => r.failures.push(format!("{} is missing", name)),
            Ok(text) => {
                if name == "llms.txt" {
                    if !text.starts_with("# ") {
                        r.failures.push("llms.txt does not start with an H1".into());
                    }
                    check_links(&mut r, site_dir, base, name, &text);
                    llms_txt_shape(&mut r, &text);
                } else {
                    for d in &content.docs {
                        if !text.contains(&format!("\nURL: {}\n", d.url(&content.site))) {
                            r.failures
                                .push(format!("llms-full.txt is missing {}", d.path));
                        }
                    }
                }
                if text.contains("{%") {
                    r.failures
                        .push(format!("{}: shortcode syntax `{{%` present", name));
                }
                deny_scan(&mut r, lists, name, &text);
            }
        }
    }

    // 3b. llms-ctx.txt and llms-ctx-full.txt: the llms_txt2ctx shape, every
    //     linked twin once, and nothing from `## Optional` in llms-ctx.txt
    let expected = llms::ctx_docs(content);
    for (name, with_optional) in [(llms::CTX, false), (llms::CTX_FULL, true)] {
        let Ok(text) = fs::read_to_string(site_dir.join(name)) else {
            r.failures.push(format!("{} is missing", name));
            continue;
        };
        if !text.starts_with("<project title=\"") {
            r.failures
                .push(format!("{} does not start with a <project> element", name));
        }
        if !text.trim_end().ends_with("</project>") {
            r.failures
                .push(format!("{} does not end with </project>", name));
        }
        let mut want = 0;
        for (d, optional) in &expected {
            let tag = format!("url=\"{}\">", llms::attr(&d.twin_url(&content.site)));
            let n = text.matches(&tag).count();
            if *optional && !with_optional {
                if n > 0 {
                    r.failures.push(format!(
                        "{} carries {}, which llms.txt lists under ## Optional",
                        name, d.path
                    ));
                }
                continue;
            }
            want += 1;
            if n != 1 {
                r.failures
                    .push(format!("{} carries {} {} times, not once", name, d.path, n));
            }
        }
        let docs = text.matches("\n<doc title=\"").count();
        if docs != want {
            r.failures.push(format!(
                "{} has {} <doc> elements, llms.txt links {}",
                name, docs, want
            ));
        }
        if text.contains("{%") {
            r.failures
                .push(format!("{}: shortcode syntax `{{%` present", name));
        }
        deny_scan(&mut r, lists, name, &text);
    }

    // 4. JSON: api/ (our output) and the shipped data files it links
    for name in ["api/index.json", "api/pages.json", "api/posts.json"] {
        match fs::read_to_string(site_dir.join(name)) {
            Err(_) => r.failures.push(format!("{} is missing", name)),
            Ok(text) => {
                match serde_json::from_str::<serde_json::Value>(&text) {
                    Err(e) => r.failures.push(format!("{} does not parse: {}", name, e)),
                    Ok(v) => {
                        if name == "api/pages.json"
                            && v["count"].as_u64() != Some(content.docs.len() as u64)
                        {
                            r.failures.push(format!(
                                "api/pages.json count is not {}",
                                content.docs.len()
                            ));
                        }
                        if name == "api/index.json" {
                            let urls = v["files"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .chain(v["data"].as_array().into_iter().flatten());
                            for u in urls.filter_map(|f| f["url"].as_str()) {
                                let p = u.strip_prefix(base).unwrap_or(u);
                                if !resolves(site_dir, p) {
                                    r.failures.push(format!(
                                        "api/index.json lists {}, which is not in the build",
                                        u
                                    ));
                                }
                            }
                        }
                    }
                }
                deny_scan(&mut r, lists, name, &text);
            }
        }
    }
    for name in ["layers.json", "reports/index.json", "reports/overview.json"] {
        if let Ok(text) = fs::read_to_string(site_dir.join(name)) {
            if let Err(e) = serde_json::from_str::<serde_json::Value>(&text) {
                r.failures.push(format!("{} does not parse: {}", name, e));
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_outside_code_only() {
        let t = "a [x](/a/) `[y](/b/)`\n```\n[z](/c/)\n```\n[w](rel.png)";
        let l: Vec<String> = md_links(t).into_iter().map(|(_, s)| s).collect();
        assert_eq!(l, vec!["/a/".to_string(), "rel.png".to_string()]);
    }

    #[test]
    fn same_site_resolution() {
        let b = "https://example.org";
        assert_eq!(
            same_site_path(b, "blog/x/index.md", "https://example.org/a/").as_deref(),
            Some("/a/")
        );
        assert_eq!(
            same_site_path(b, "blog/x/index.md", "pic.png").as_deref(),
            Some("/blog/x/pic.png")
        );
        assert_eq!(
            same_site_path(b, "blog/x/index.md", "../y/").as_deref(),
            Some("/blog/y/")
        );
        assert_eq!(
            same_site_path(b, "blog/x/index.md", "https://other.org/"),
            None
        );
        assert_eq!(same_site_path(b, "blog/x/index.md", "#frag"), None);
        assert_eq!(same_site_path(b, "blog/x/index.md", "mailto:a@b"), None);
    }
}
