//! Pin other repos' released docs inventories by hash, fetch them, and check
//! every `extref://` link and every exercise against what was pinned.
//!
//! The spec is the docs-contribution skill (claude-tooling/plugins/
//! pulseengine-claude/skills/docs-contribution/SKILL.md): a release attaches
//! `docs-inventory.json` (schema `docs-inventory.v1`) next to its other assets,
//! listed in `SHA256SUMS.txt`. The site links against that and nothing else.
//!
//!   docs-pins fetch   for each pin in data/docs-pins.toml: download the
//!                     inventory and SHA256SUMS.txt, require the inventory's
//!                     sha256 to equal the pin AND its SHA256SUMS line, download
//!                     every page and require its sha256 to equal the
//!                     inventory's, then write data/docs/<repo>.json.
//!   docs-pins check   offline: resolve every extref:// use and every exercise
//!                     (content/learn) against data/docs/*.json, and that each
//!                     exercise's `expect` line occurs in the pinned snippet's
//!                     output block.
//!
//! Exit: 0 ok · 1 a mismatch or a problem (one line each) · 2 usage error.
//!
//! Options: --root <dir> (default: the current directory, the site root) and
//! --base-url <url> (fetch only; serves <base>/<repo>/<tag>/<file> for the
//! inventory, SHA256SUMS.txt and the pages; file:// and http:// work, so the
//! tests need no network).

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SCHEMA: &str = "docs-inventory.v1";
const MAX_BYTES: u64 = 32 * 1024 * 1024;

fn main() {
    let code = match run(std::env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(Usage(msg)) => {
            eprintln!("docs-pins: {msg}");
            eprintln!("usage: docs-pins [--root <dir>] [--base-url <url>] fetch|check");
            2
        }
    };
    std::process::exit(code);
}

struct Usage(String);

fn run(args: Vec<String>) -> Result<i32, Usage> {
    let mut root = PathBuf::from(".");
    let mut base: Option<String> = None;
    let mut cmd: Option<String> = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--root" => root = PathBuf::from(it.next().ok_or_else(|| Usage("--root needs a value".into()))?),
            "--base-url" => {
                base = Some(it.next().ok_or_else(|| Usage("--base-url needs a value".into()))?);
            }
            "fetch" | "check" if cmd.is_none() => cmd = Some(a),
            other => return Err(Usage(format!("unexpected argument {other:?}"))),
        }
    }
    match cmd.as_deref() {
        Some("fetch") => Ok(fetch(&root, base.as_deref())),
        Some("check") => {
            if base.is_some() {
                return Err(Usage("--base-url applies to fetch only; check is offline".into()));
            }
            Ok(check(&root))
        }
        _ => Err(Usage("a command is required".into())),
    }
}

// ─── pins ────────────────────────────────────────────────────────────────

struct Pin {
    repo: String,
    tag: String,
    sha: String,
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn read_pins(root: &Path) -> Result<Vec<Pin>, String> {
    let path = root.join("data/docs-pins.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc: toml::Table = text.parse().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut pins: Vec<Pin> = Vec::new();
    let Some(list) = doc.get("pin") else { return Ok(pins) };
    let list = list.as_array().ok_or_else(|| format!("{}: `pin` must be an array of tables ([[pin]])", path.display()))?;
    for (i, p) in list.iter().enumerate() {
        let get = |k: &str| p.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let here = format!("{} [[pin]] #{}", path.display(), i + 1);
        let (Some(repo), Some(tag), Some(sha)) = (get("repo"), get("tag"), get("inventory_sha256")) else {
            return Err(format!("{here}: needs repo, tag and inventory_sha256 as strings"));
        };
        if !is_name(&repo) {
            return Err(format!("{here}: bad repo name {repo:?}"));
        }
        if !is_name(&tag) {
            return Err(format!("{here}: bad tag {tag:?}"));
        }
        if !is_hex64(&sha) {
            return Err(format!("{here}: inventory_sha256 must be 64 lowercase hex digits"));
        }
        if pins.iter().any(|q| q.repo == repo) {
            return Err(format!("{here}: repo {repo} is pinned twice"));
        }
        pins.push(Pin { repo, tag, sha });
    }
    Ok(pins)
}

// ─── fetch ───────────────────────────────────────────────────────────────

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

struct Source {
    base: Option<String>,
    agent: ureq::Agent,
}

impl Source {
    fn new(base: Option<&str>) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(true)
            .build()
            .into();
        Source { base: base.map(|b| b.trim_end_matches('/').to_string()), agent }
    }

    /// Release assets: the inventory and SHA256SUMS.txt.
    fn asset_url(&self, repo: &str, tag: &str, file: &str) -> String {
        match &self.base {
            Some(b) => format!("{b}/{repo}/{tag}/{file}"),
            None => format!("https://github.com/pulseengine/{repo}/releases/download/{tag}/{file}"),
        }
    }

    /// A page at the tagged commit.
    fn page_url(&self, repo: &str, tag: &str, path: &str) -> String {
        match &self.base {
            Some(b) => format!("{b}/{repo}/{tag}/{path}"),
            None => format!("https://raw.githubusercontent.com/pulseengine/{repo}/{tag}/{path}"),
        }
    }

    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        if let Some(p) = url.strip_prefix("file://") {
            return std::fs::read(p).map_err(|e| format!("{url}: {e}"));
        }
        let mut resp = self.agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
        resp.body_mut().with_config().limit(MAX_BYTES).read_to_vec().map_err(|e| format!("{url}: {e}"))
    }
}

fn safe_page_path(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains('\\') && p.split('/').all(|s| !s.is_empty() && s != "..")
}

/// The fenced block that follows `<!-- snippet:<id> <kind> -->` on its own
/// line: loom's marker, read the way scripts/check-snippets.sh's awk reads it
/// (lines between the marker and the opening fence are ignored).
fn fenced_after(text: &str, id: &str, kind: &str) -> Option<String> {
    let marker = format!("<!-- snippet:{id} {kind} -->");
    let mut found = false;
    let mut inside = false;
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if !found {
            found = line == marker;
        } else if line.starts_with("```") {
            if inside {
                return Some(out.join("\n"));
            }
            inside = true;
        } else if inside {
            out.push(line);
        }
    }
    None
}

/// What the pages quote for the snippets they list: {id: {command, output}},
/// with a key only for a block the page really carries.
fn extract_snippets(text: &str, ids: &[String]) -> Value {
    let mut m = Map::new();
    for id in ids {
        let mut s = Map::new();
        for kind in ["command", "output"] {
            if let Some(b) = fenced_after(text, id, kind) {
                s.insert(kind.into(), Value::String(b));
            }
        }
        m.insert(id.clone(), Value::Object(s));
    }
    Value::Object(m)
}

fn snippet_ids(page: &Value) -> Vec<String> {
    page["snippets"]
        .as_array()
        .map(|a| a.iter().filter_map(|s| s["id"].as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn fetch_one(src: &Source, pin: &Pin, root: &Path) -> Result<String, String> {
    let at = format!("{}@{}", pin.repo, pin.tag);
    let inv_bytes = src.get(&src.asset_url(&pin.repo, &pin.tag, "docs-inventory.json"))?;
    let sums = String::from_utf8(src.get(&src.asset_url(&pin.repo, &pin.tag, "SHA256SUMS.txt"))?)
        .map_err(|_| format!("{at}: SHA256SUMS.txt is not utf-8"))?;

    let got = sha256_hex(&inv_bytes);
    if got != pin.sha {
        return Err(format!("{at}: docs-inventory.json sha256 is {got}, the pin says {}", pin.sha));
    }
    let listed = sums
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (h, n) = (w.next()?, w.next()?);
            // `*` marks binary mode; `./` is what `sha256sum ./*` writes, and
            // `sha256sum -c` reads `./x` as `x`. One of each, nothing deeper.
            let n = n.strip_prefix('*').unwrap_or(n);
            let n = n.strip_prefix("./").unwrap_or(n);
            (n == "docs-inventory.json").then(|| h.to_string())
        })
        .collect::<Vec<_>>();
    match listed.as_slice() {
        [] => return Err(format!("{at}: SHA256SUMS.txt has no line for docs-inventory.json")),
        [h] if *h == got => {}
        [h] => return Err(format!("{at}: SHA256SUMS.txt lists docs-inventory.json as {h}, its bytes hash to {got}")),
        _ => return Err(format!("{at}: SHA256SUMS.txt lists docs-inventory.json more than once")),
    }

    let inv: Value = serde_json::from_slice(&inv_bytes).map_err(|e| format!("{at}: docs-inventory.json: {e}"))?;
    if inv["schema"] != SCHEMA {
        return Err(format!("{at}: schema is {}, expected {SCHEMA:?}", inv["schema"]));
    }
    if inv["repo"] != pin.repo {
        return Err(format!("{at}: the inventory belongs to repo {}", inv["repo"]));
    }
    let pages = inv["pages"].as_array().ok_or_else(|| format!("{at}: `pages` is not a list"))?;
    let mut texts = Map::new();
    let mut n_snip = 0;
    for p in pages {
        let (Some(id), Some(path), Some(want)) = (p["id"].as_str(), p["path"].as_str(), p["sha256"].as_str()) else {
            return Err(format!("{at}: a page entry lacks id, path or sha256"));
        };
        if texts.contains_key(id) {
            return Err(format!("{at}: page id {id} appears twice"));
        }
        if !safe_page_path(path) {
            return Err(format!("{at}: page {id}: unsafe path {path:?}"));
        }
        let bytes = src.get(&src.page_url(&pin.repo, &pin.tag, path))?;
        let have = sha256_hex(&bytes);
        if have != want {
            return Err(format!("{at}: page {id} ({path}) hashes to {have}, the inventory says {want}"));
        }
        let text = String::from_utf8(bytes).map_err(|_| format!("{at}: page {id} is not utf-8"))?;
        let ids = snippet_ids(p);
        let found = extract_snippets(&text, &ids);
        for sid in &ids {
            n_snip += 1;
            if found[sid].get("command").is_none() {
                eprintln!("docs-pins: warning: {at}: page {id} lists snippet {sid} but carries no `<!-- snippet:{sid} command -->` block; an exercise on it cannot be built");
            }
        }
        // title, path and anchors repeat the inventory so a template can look a page up by id.
        texts.insert(id.to_string(), json!({ "title": p["title"], "path": path, "anchors": p["anchors"], "text": text, "snippets": found }));
    }
    let out = json!({
        "schema": "docs-pins.v1",
        "repo": pin.repo,
        "tag": pin.tag,
        "inventory_sha256": got,
        "inventory": inv,
        "pages": texts,
    });
    let dir = root.join("data/docs");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = dir.join(format!(".{}.json.tmp", pin.repo));
    let dest = dir.join(format!("{}.json", pin.repo));
    let mut body = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?;
    body.push('\n');
    std::fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok(format!("docs-pins: {at}: {} page(s), {n_snip} snippet(s) verified -> {}", pages.len(), dest.display()))
}

fn fetch(root: &Path, base: Option<&str>) -> i32 {
    let pins = match read_pins(root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("docs-pins: {e}");
            return 1;
        }
    };
    let src = Source::new(base);
    let mut failed = 0;
    for pin in &pins {
        match fetch_one(&src, pin, root) {
            Ok(line) => println!("{line}"),
            Err(e) => {
                eprintln!("docs-pins: FAIL {e}");
                failed += 1;
            }
        }
    }
    println!("docs-pins: fetched {} of {} pin(s)", pins.len() - failed, pins.len());
    i32::from(failed > 0)
}

// ─── the pinned data, loaded for check ───────────────────────────────────

struct PageData {
    anchors: Vec<String>,
    snippets: Vec<String>,
    quoted: Value,
}

struct RepoData {
    pages: HashMap<String, PageData>,
    moved: HashMap<String, String>,
}

/// Every pin's data/docs/<repo>.json, re-verified offline: tag and inventory
/// hash equal the pin, every page text hashes to the inventory's sha256, and
/// the stored snippet extraction equals a fresh one.
fn load_repos(root: &Path, pins: &[Pin], problems: &mut Vec<String>) -> HashMap<String, RepoData> {
    let mut repos = HashMap::new();
    for pin in pins {
        let rel = format!("data/docs/{}.json", pin.repo);
        let path = root.join(&rel);
        let data: Value = match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
            Ok(v) => v,
            Err(e) => {
                problems.push(format!("{rel}: pinned repo {} has no usable data ({e}); run `docs-pins fetch`", pin.repo));
                continue;
            }
        };
        if data["tag"] != pin.tag || data["inventory_sha256"] != pin.sha {
            problems.push(format!("{rel}: holds {}@{} but the pin is {}@{}; run `docs-pins fetch`", data["repo"], data["tag"], pin.repo, pin.tag));
            continue;
        }
        let mut pages = HashMap::new();
        let mut bad = false;
        for p in data["inventory"]["pages"].as_array().into_iter().flatten() {
            let id = p["id"].as_str().unwrap_or("").to_string();
            let entry = &data["pages"][&id];
            let text = entry["text"].as_str().unwrap_or("");
            if sha256_hex(text.as_bytes()) != p["sha256"].as_str().unwrap_or("") {
                problems.push(format!("{rel}: page {id} no longer hashes to the inventory's sha256; run `docs-pins fetch`"));
                bad = true;
                continue;
            }
            let ids = snippet_ids(p);
            let fresh = extract_snippets(text, &ids);
            if fresh != entry["snippets"] {
                problems.push(format!("{rel}: page {id}: stored snippets differ from the page text; run `docs-pins fetch`"));
                bad = true;
            }
            if entry["title"] != p["title"] || entry["path"] != p["path"] || entry["anchors"] != p["anchors"] {
                problems.push(format!("{rel}: page {id}: stored title, path or anchors differ from the inventory; run `docs-pins fetch`"));
                bad = true;
            }
            let anchors = p["anchors"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            pages.insert(id, PageData { anchors, snippets: ids, quoted: fresh });
        }
        if bad {
            continue;
        }
        let moved = data["inventory"]["moved"]
            .as_object()
            .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
            .unwrap_or_default();
        repos.insert(pin.repo.clone(), RepoData { pages, moved });
    }
    repos
}

// ─── check ───────────────────────────────────────────────────────────────

fn md_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            md_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "md") {
            out.push(p);
        }
    }
}

/// The TOML front matter between the leading `+++` lines, if any.
fn front_matter(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("+++")?.strip_prefix('\n').or_else(|| text.strip_prefix("+++\r\n"))?;
    let end = rest.find("\n+++")?;
    Some(&rest[..end])
}

fn key_line(text: &str, key: &str) -> usize {
    text.lines()
        .position(|l| {
            let t = l.trim_start();
            t.strip_prefix(key).is_some_and(|r| r.trim_start().starts_with('='))
        })
        .or_else(|| text.lines().position(|l| l.trim() == "[extra.exercise]"))
        .map_or(1, |i| i + 1)
}

struct Link {
    line: usize,
    repo: String,
    page: String,
    anchor: Option<String>,
}

/// Every `extref://` in the text. A bare markdown or HTML link is a problem on
/// its own (it would render as a dead link); anything else is a shortcode
/// target and gets resolved.
fn scan_links(rel: &str, text: &str, problems: &mut Vec<String>) -> Vec<Link> {
    let mut links = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(off) = line[from..].find("extref://") {
            let at = from + off;
            let tail = &line[at + 9..];
            let end = tail.find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '"' | '\'' | '<' | '>' | '`')).unwrap_or(tail.len());
            let target = &tail[..end];
            from = at + 9 + end;
            let before = &line[..at];
            if !(before.ends_with("target=\"") || before.ends_with("target='")) {
                problems.push(format!("{rel}:{}: bare extref:// link; use the extref shortcode ({{{{< extref target=\"extref://{target}\" />}}}})", i + 1));
                continue;
            }
            let (loc, anchor) = match target.split_once('#') {
                Some((l, a)) => (l, Some(a.to_string())),
                None => (target, None),
            };
            match loc.split_once('/') {
                Some((repo, page)) if !repo.is_empty() && !page.is_empty() => {
                    links.push(Link { line: i + 1, repo: repo.into(), page: page.into(), anchor });
                }
                _ => problems.push(format!("{rel}:{}: malformed extref://{target}; the form is extref://<repo>/<page-id>[#<anchor>]", i + 1)),
            }
        }
    }
    links
}

struct Exercise {
    id: String,
    rel: String,
    text: String,
    draft: bool,
    table: Option<toml::Table>,
}

fn check(root: &Path) -> i32 {
    let mut problems: Vec<String> = Vec::new();
    let pins = match read_pins(root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("docs-pins: {e}");
            return 1;
        }
    };
    let repos = load_repos(root, &pins, &mut problems);
    let pinned: BTreeSet<&str> = pins.iter().map(|p| p.repo.as_str()).collect();
    if let Ok(rd) = std::fs::read_dir(root.join("data/docs")) {
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(repo) = name.strip_suffix(".json") {
                if !name.starts_with('.') && !pinned.contains(repo) {
                    problems.push(format!("data/docs/{name}: no pin for repo {repo} in data/docs-pins.toml"));
                }
            }
        }
    }

    let mut files = Vec::new();
    md_files(&root.join("content"), &mut files);
    let learn = root.join("content/learn");
    let mut skipped: Vec<String> = Vec::new();
    let mut exercises: Vec<Exercise> = Vec::new();
    let mut n_links = 0;
    let mut pages: Vec<(String, String)> = Vec::new();

    for f in &files {
        let rel = f.strip_prefix(root).unwrap_or(f).to_string_lossy().replace('\\', "/");
        let Ok(text) = std::fs::read_to_string(f) else {
            problems.push(format!("{rel}:1: not readable as utf-8"));
            continue;
        };
        let table = match front_matter(&text) {
            Some(fm) => match fm.parse::<toml::Table>() {
                Ok(t) => Some(t),
                Err(e) => {
                    problems.push(format!("{rel}:1: front matter does not parse: {}", e.message()));
                    continue;
                }
            },
            None => None,
        };
        let draft = table.as_ref().and_then(|t| t.get("draft")).and_then(|d| d.as_bool()).unwrap_or(false);
        let in_learn = f.parent() == Some(learn.as_path()) && f.file_name().is_some_and(|n| n != "_index.md");
        if in_learn {
            let id = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
            exercises.push(Exercise { id, rel: rel.clone(), text: text.clone(), draft, table: table.clone() });
        }
        if draft {
            skipped.push(rel);
            continue;
        }
        pages.push((rel, text));
    }

    for (rel, text) in &pages {
        for l in scan_links(rel, text, &mut problems) {
            n_links += 1;
            resolve(&repos, &pinned, rel, l.line, &l.repo, &l.page, l.anchor.as_deref(), None, &mut problems);
        }
    }

    // Exercises (content/learn/<id>.md, [extra.exercise]).
    let known: BTreeMap<&str, bool> = exercises.iter().map(|e| (e.id.as_str(), e.draft)).collect();
    let mut deps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut n_ex = 0;
    for e in exercises.iter().filter(|e| !e.draft) {
        n_ex += 1;
        let ex = e.table.as_ref().and_then(|t| t.get("extra")).and_then(|x| x.get("exercise")).and_then(|x| x.as_table());
        let Some(ex) = ex else {
            problems.push(format!("{}:1: a page in content/learn needs an [extra.exercise] table", e.rel));
            continue;
        };
        let s = |k: &str| ex.get(k).and_then(|v| v.as_str()).map(str::to_string);
        let (repo, page, snippet) = (s("repo"), s("page"), s("snippet"));
        for (k, v) in [("repo", &repo), ("page", &page), ("snippet", &snippet)] {
            if v.is_none() {
                problems.push(format!("{}:{}: [extra.exercise] needs `{k}` as a string", e.rel, key_line(&e.text, "[extra.exercise]")));
            }
        }
        let after: Vec<String> = match ex.get("after") {
            None => Vec::new(),
            Some(toml::Value::Array(a)) if a.iter().all(|x| x.is_str()) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
            Some(_) => {
                problems.push(format!("{}:{}: `after` must be a list of exercise ids", e.rel, key_line(&e.text, "after")));
                Vec::new()
            }
        };
        for a in &after {
            match known.get(a.as_str()) {
                None => problems.push(format!("{}:{}: after names unknown exercise {a:?}", e.rel, key_line(&e.text, "after"))),
                Some(true) => problems.push(format!("{}:{}: after names {a:?}, which is a draft and is not published", e.rel, key_line(&e.text, "after"))),
                Some(false) => {}
            }
        }
        deps.insert(e.id.clone(), after);
        let expect = read_expect(e, ex, &mut problems);
        if let (Some(repo), Some(page), Some(snippet)) = (repo, page, snippet) {
            resolve(&repos, &pinned, &e.rel, key_line(&e.text, "page"), &repo, &page, None, Some((&snippet, key_line(&e.text, "snippet"))), &mut problems);
            if let Some(expect) = expect {
                check_expect(&repos, e, &repo, &page, &snippet, &expect, &mut problems);
            }
        }
    }
    // Cycles among the published exercises.
    let mut state: HashMap<&str, u8> = HashMap::new();
    for id in deps.keys() {
        let mut stack = Vec::new();
        if let Some(cycle) = find_cycle(id, &deps, &mut state, &mut stack) {
            let rel = exercises.iter().find(|e| e.id == cycle[0]).map_or("content/learn", |e| e.rel.as_str());
            problems.push(format!("{rel}:1: exercises depend on each other in a cycle: {}", cycle.join(" -> ")));
        }
    }

    for p in &problems {
        eprintln!("{p}");
    }
    println!("docs-pins: {n_links} links, {n_ex} exercises checked; {} pin(s)", pins.len());
    println!("docs-pins: skipped (draft): {}", skipped.len());
    for s in &skipped {
        println!("  {s}");
    }
    if problems.is_empty() {
        0
    } else {
        eprintln!("docs-pins: {} problem(s)", problems.len());
        1
    }
}

// ─── expect: the line an exercise's gold check compares against ──────────
//
// `expect` in [extra.exercise] is one line of the pinned snippet's output
// block. `expect_match` says how it is compared: "exact" (the default) means
// a line of the output, whitespace-trimmed, equals `expect` trimmed; "regex"
// means the pattern matches a whole trimmed line, as if written ^(?:…)$, for
// output that varies (a timestamp, a duration). The site's paste check
// (static/learn.js) and the agent rule in /learn/learn.json apply the same
// rule to the reader's output, so a line this check accepts is one the page
// can accept.

enum Expect {
    Exact(String),
    Regex(String, regex::Regex),
}

impl Expect {
    fn matches_line(&self, line: &str) -> bool {
        let line = line.trim();
        match self {
            Expect::Exact(want) => line == want.trim(),
            Expect::Regex(_, re) => re.is_match(line),
        }
    }

    fn shown(&self) -> String {
        match self {
            Expect::Exact(s) => format!("expect {s:?}"),
            Expect::Regex(s, _) => format!("expect regex {s:?}"),
        }
    }
}

/// The exercise's `expect` and `expect_match`, or None after reporting why
/// there is none. A published exercise must declare one: the gold check has
/// nothing honest to compare against otherwise.
fn read_expect(e: &Exercise, ex: &toml::Table, problems: &mut Vec<String>) -> Option<Expect> {
    let line = key_line(&e.text, "expect");
    let want = match ex.get("expect") {
        None => {
            problems.push(format!(
                "{}:{}: [extra.exercise] needs `expect`: one line copied from the pinned snippet's output block",
                e.rel,
                key_line(&e.text, "[extra.exercise]")
            ));
            return None;
        }
        Some(toml::Value::String(s)) => s.clone(),
        Some(_) => {
            problems.push(format!("{}:{line}: `expect` must be a string", e.rel));
            return None;
        }
    };
    if want.trim().is_empty() || want.contains('\n') {
        problems.push(format!("{}:{line}: `expect` must be one non-empty line", e.rel));
        return None;
    }
    let how = match ex.get("expect_match") {
        None => "exact".to_string(),
        Some(toml::Value::String(s)) => s.clone(),
        Some(_) => String::new(),
    };
    match how.as_str() {
        "exact" => Some(Expect::Exact(want)),
        "regex" => match regex::Regex::new(&format!("^(?:{want})$")) {
            Ok(re) => Some(Expect::Regex(want, re)),
            Err(err) => {
                let first = err.to_string().lines().last().unwrap_or("").trim().to_string();
                problems.push(format!("{}:{line}: `expect` is not a valid regex: {first}", e.rel));
                None
            }
        },
        _ => {
            problems.push(format!("{}:{}: `expect_match` must be \"exact\" or \"regex\"", e.rel, key_line(&e.text, "expect_match")));
            None
        }
    }
}

/// `expect` must occur in the pinned snippet's output block, by the rule
/// above. Problems that resolve() already reported (unknown repo, page or
/// snippet) are not repeated here.
fn check_expect(repos: &HashMap<String, RepoData>, e: &Exercise, repo: &str, page: &str, snippet: &str, want: &Expect, problems: &mut Vec<String>) {
    let Some(p) = repos.get(repo).and_then(|d| d.pages.get(page)) else { return };
    if !p.snippets.iter().any(|x| x == snippet) {
        return;
    }
    let line = key_line(&e.text, "expect");
    let Some(out) = p.quoted[snippet].get("output").and_then(|v| v.as_str()) else {
        problems.push(format!(
            "{}:{line}: {repo}/{page} has no `<!-- snippet:{snippet} output -->` block, so `expect` cannot be checked against the pinned output",
            e.rel
        ));
        return;
    };
    if !out.lines().any(|l| want.matches_line(l)) {
        problems.push(format!(
            "{}:{line}: {} does not occur in the pinned output of {repo}/{page} snippet {snippet:?} (a whole line, whitespace-trimmed)",
            e.rel,
            want.shown()
        ));
    }
}

fn find_cycle<'a>(id: &'a str, deps: &'a BTreeMap<String, Vec<String>>, state: &mut HashMap<&'a str, u8>, stack: &mut Vec<&'a str>) -> Option<Vec<String>> {
    match state.get(id) {
        Some(2) => return None,
        Some(1) => {
            let from = stack.iter().position(|s| *s == id).unwrap_or(0);
            let mut c: Vec<String> = stack[from..].iter().map(|s| s.to_string()).collect();
            c.push(id.to_string());
            return Some(c);
        }
        _ => {}
    }
    state.insert(id, 1);
    stack.push(id);
    for next in deps.get(id).into_iter().flatten() {
        if deps.contains_key(next.as_str()) {
            if let Some(c) = find_cycle(next, deps, state, stack) {
                return Some(c);
            }
        }
    }
    stack.pop();
    state.insert(id, 2);
    None
}

#[allow(clippy::too_many_arguments)]
fn resolve(
    repos: &HashMap<String, RepoData>,
    pinned: &BTreeSet<&str>,
    rel: &str,
    line: usize,
    repo: &str,
    page: &str,
    anchor: Option<&str>,
    snippet: Option<(&str, usize)>,
    problems: &mut Vec<String>,
) {
    let Some(data) = repos.get(repo) else {
        if pinned.contains(repo) {
            problems.push(format!("{rel}:{line}: repo {repo} is pinned but its data failed to load (see above)"));
        } else {
            problems.push(format!("{rel}:{line}: unknown repo {repo:?}: it has no pin in data/docs-pins.toml"));
        }
        return;
    };
    let Some(p) = data.pages.get(page) else {
        let hint = data.moved.get(page).map(|n| format!(" (moved to {n})")).unwrap_or_default();
        problems.push(format!("{rel}:{line}: unknown page id {page:?} in the pinned {repo} inventory{hint}"));
        return;
    };
    if let Some(a) = anchor {
        if !p.anchors.iter().any(|x| x == a) {
            problems.push(format!("{rel}:{line}: unknown anchor #{a} on {repo}/{page}"));
        }
    }
    if let Some((s, sline)) = snippet {
        if !p.snippets.iter().any(|x| x == s) {
            problems.push(format!("{rel}:{sline}: snippet {s:?} is not listed by {repo}/{page}"));
        } else if p.quoted[s].get("command").is_none() {
            problems.push(format!("{rel}:{sline}: {repo}/{page} lists snippet {s:?} but its text has no `<!-- snippet:{s} command -->` block"));
        }
    }
}
