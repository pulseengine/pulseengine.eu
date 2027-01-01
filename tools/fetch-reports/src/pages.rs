//! The reports overview and one page per tool and version, from data.
//!
//! Inputs: `static/layers.json` (which tool version is in which layer, and
//! which known problems are listed for it), the extracted archives under
//! `static/reports/`, the release lists from GitHub, `reports.toml`, and the
//! entries of `content/errata.md` for products that are in no layer.
//!
//! Outputs, all generated in the deploy and never committed:
//!   static/reports/overview.json            the overview's rows
//!   static/reports/<tool>/<version>/report.json
//!   content/reports/<tool>-<version>.md     front matter only; the template
//!                                           `report.html` reads report.json
//!
//! Every sentence a cell can show is written here, once. The template and
//! static/reports.js only place it, so the two cannot word it differently.

use crate::facts::{self, Branches, Facts, clean};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const REALM: &str = "pulseengine";

// ── inputs ──────────────────────────────────────────────────────────────

/// What `reports.toml` adds for the pages. The `[projects]` table is read by
/// `fetch`.
#[derive(Debug, Default, Deserialize)]
pub struct PageConfig {
    /// Repository name → one sentence on what the tool is.
    #[serde(default)]
    pub about: BTreeMap<String, String>,
    /// Products that are in no layer.
    #[serde(default, rename = "product")]
    pub products: Vec<Product>,
    /// Files on a release that hold evidence this site does not read yet.
    #[serde(default)]
    pub on_release: Vec<OnRelease>,
}

#[derive(Debug, Deserialize)]
pub struct Product {
    pub name: String,
    pub repo: String,
    #[serde(default = "v")]
    pub tag_prefix: String,
}

fn v() -> String {
    "v".into()
}

#[derive(Debug, Deserialize)]
pub struct OnRelease {
    pub repo: String,
    /// File name on the release, `{tag}` and `{version}` filled in.
    pub file: String,
    pub what: String,
    /// The overview column it would fill, when that is known.
    #[serde(default)]
    pub column: Option<String>,
}

/// One release as GitHub lists it.
#[derive(Debug, Clone, Default)]
pub struct ReleaseInfo {
    pub tag: String,
    pub prerelease: bool,
    pub published: Option<String>,
    pub files: Vec<String>,
}

/// Repository → its releases. A repository whose list could not be read in
/// full is absent, so nothing is concluded from a part of it.
pub type Releases = BTreeMap<String, Vec<ReleaseInfo>>;

/// A project whose reports were fetched.
#[derive(Debug, Clone)]
pub struct Fetched {
    /// Directory under static/reports/.
    pub name: String,
    pub repo: String,
    pub mcdc: bool,
    /// The file a reader lands on, inside the version's directory.
    pub entry: String,
    /// Newest first.
    pub versions: Vec<Version>,
    /// Versions whose archive could not be fetched or was not accepted.
    pub unreadable: Vec<Version>,
}

// ── outputs ─────────────────────────────────────────────────────────────

/// One cell of the overview. `state`: `has` (from a report of this version),
/// `none`, `release` (on the release, not read here), `older`.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cell {
    pub state: &'static str,
    pub main: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sub: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
}

impl Cell {
    fn has(main: String, sub: Vec<String>) -> Cell {
        Cell {
            state: "has",
            main,
            sub,
            href: None,
        }
    }
    fn none() -> Cell {
        Cell {
            state: "none",
            main: "not in a report".into(),
            sub: vec![],
            href: None,
        }
    }
}

pub const COLUMNS: [(&str, &str); 5] = [
    ("requirements", "Requirements"),
    ("architecture", "Architecture"),
    ("tests", "Tests"),
    ("proofs", "Proofs"),
    ("branches", "Branch coverage"),
];

#[derive(Debug, Clone, Serialize)]
struct Row {
    name: String,
    version: String,
    page: String,
    cells: Vec<Cell>,
}

/// One tool in one version, whatever it is listed under.
#[derive(Debug, Clone)]
struct Tool {
    repo: String,
    /// Short name of the repository, also the directory in the URL.
    key: String,
    /// As shown: `sigil (wsc)`.
    name: String,
    /// The version shown.
    version: String,
    /// The release's version, used in the URL and to find the report.
    release: String,
    tag: String,
    parts: BTreeSet<String>,
}

impl Tool {
    fn id(&self) -> String {
        format!("{}/{}", self.key, self.release)
    }
    fn page(&self) -> String {
        format!("/reports/{}/{}/", self.key, self.release)
    }
}

// ── entry types in plain words ──────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Should,
    Built,
    Tested,
    Wrong,
}

/// (type in the report, part of the page, in words, counted in the overview)
const TYPES: &[(&str, Part, &str, bool)] = &[
    ("stakeholder-req", Part::Should, "goals", true),
    ("requirement", Part::Should, "requirements", true),
    ("system-req", Part::Should, "system requirements", true),
    ("sw-req", Part::Should, "software requirements", true),
    (
        "cybersecurity-req",
        Part::Should,
        "security requirements",
        true,
    ),
    ("safety-goal", Part::Should, "safety goals", false),
    ("cybersecurity-goal", Part::Should, "security goals", false),
    ("feature", Part::Should, "features", false),
    (
        "aadl-component",
        Part::Built,
        "parts in the AADL model",
        true,
    ),
    ("system-arch-component", Part::Built, "system parts", true),
    ("sw-arch-component", Part::Built, "software parts", true),
    ("sw-detail-design", Part::Built, "detailed designs", false),
    (
        "cybersecurity-design",
        Part::Built,
        "security designs",
        false,
    ),
    ("design-decision", Part::Built, "design decisions", false),
    ("unit-verification", Part::Tested, "unit checks", true),
    (
        "sw-integration-verification",
        Part::Tested,
        "software integration checks",
        true,
    ),
    ("sw-verification", Part::Tested, "software checks", true),
    (
        "sys-integration-verification",
        Part::Tested,
        "system integration checks",
        true,
    ),
    ("sys-verification", Part::Tested, "system checks", true),
    (
        "cybersecurity-verification",
        Part::Tested,
        "security checks",
        true,
    ),
    ("loss", Part::Wrong, "losses to avoid", false),
    ("hazard", Part::Wrong, "hazards", false),
    ("sub-hazard", Part::Wrong, "sub-hazards", false),
    ("uca", Part::Wrong, "unsafe control actions", false),
    ("loss-scenario", Part::Wrong, "ways it can happen", false),
    (
        "controller-constraint",
        Part::Wrong,
        "rules against unsafe actions",
        false,
    ),
    (
        "system-constraint",
        Part::Wrong,
        "rules for the whole system",
        false,
    ),
    ("sec-loss", Part::Wrong, "security losses to avoid", false),
    ("sec-hazard", Part::Wrong, "security hazards", false),
    (
        "sec-uca",
        Part::Wrong,
        "unsafe control actions, security",
        false,
    ),
    ("sec-scenario", Part::Wrong, "attack scenarios", false),
    ("sec-constraint", Part::Wrong, "security rules", false),
    ("threat-scenario", Part::Wrong, "threat scenarios", false),
    ("attack-scenario", Part::Wrong, "attack scenarios", false),
    ("risk-assessment", Part::Wrong, "risk assessments", false),
    ("risk-mitigation", Part::Wrong, "risk reductions", false),
    ("finding", Part::Wrong, "findings", false),
];

fn entries(f: &Facts, part: Part) -> Vec<(u64, &'static str, bool)> {
    let Some(types) = &f.types else {
        return Vec::new();
    };
    TYPES
        .iter()
        .filter(|t| t.1 == part)
        .filter_map(|t| types.get(t.0).filter(|n| **n > 0).map(|n| (*n, t.2, t.3)))
        .collect()
}

fn counted(f: &Facts, part: Part) -> u64 {
    entries(f, part).iter().filter(|e| e.2).map(|e| e.0).sum()
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

// ── one tool's cells ────────────────────────────────────────────────────

fn cells(
    t: &Tool,
    f: &Facts,
    older: Option<(&str, &Version, String)>,
    on_release: &[(&OnRelease, String)],
) -> Vec<Cell> {
    COLUMNS
        .iter()
        .map(|(column, _)| {
            let own = match *column {
                "requirements" => {
                    let n = counted(f, Part::Should);
                    let mut sub = Vec::new();
                    if let Some(tr) = &f.trace {
                        sub.push(format!("trace {}%", tr.percent));
                    }
                    if let Some(e) = f.validation.as_ref().map(|v| v.errors).filter(|e| *e > 0) {
                        sub.push(format!("report lists {}", plural(e, "error", "errors")));
                    }
                    (n > 0).then(|| Cell::has(n.to_string(), sub))
                }
                "architecture" => {
                    let n = counted(f, Part::Built);
                    let aadl = f
                        .types
                        .as_ref()
                        .is_some_and(|t| t.contains_key("aadl-component"));
                    (n > 0).then(|| {
                        Cell::has(
                            plural(n, "part", "parts"),
                            vec![
                                if aadl {
                                    "in an AADL model"
                                } else {
                                    "listed, no drawing"
                                }
                                .into(),
                            ],
                        )
                    })
                }
                "tests" => f.tests.as_ref().map(|r| {
                    let mut sub = vec![plural(r.runs, "run", "runs")];
                    if r.failed > 0 {
                        sub.insert(0, format!("{} failed", r.failed));
                    }
                    Cell::has(format!("{} passed", r.passed), sub)
                }),
                "branches" => f.branches.as_ref().map(|b| match b {
                    Branches::Decisions {
                        full,
                        total,
                        programs,
                    } => Cell::has(
                        format!("{full} of {total}"),
                        vec![
                            "decisions full".into(),
                            format!("in {}", plural(*programs, "test program", "test programs")),
                            "read the note below".into(),
                        ],
                    ),
                    Branches::Taken { covered, total } => Cell::has(
                        format!("{covered} of {total}"),
                        vec!["branches taken".into(), "read the note below".into()],
                    ),
                }),
                _ => None,
            };
            if let Some(c) = own {
                return c;
            }
            if let Some((_, _)) = on_release
                .iter()
                .find(|(o, _)| o.column.as_deref() == Some(column))
            {
                return Cell {
                    state: "release",
                    main: "on the release".into(),
                    sub: vec!["not shown yet".into()],
                    href: Some(release_url(t)),
                };
            }
            if let Some((_, v, href)) = older.as_ref().filter(|(c, _, _)| c == column) {
                return Cell {
                    state: "older",
                    main: "older report".into(),
                    sub: vec![v.to_string()],
                    href: Some(href.clone()),
                };
            }
            let mut none = Cell::none();
            if *column == "tests" {
                let n = counted(f, Part::Tested);
                if n > 0 {
                    none.sub.push(format!("{n} in the plan"));
                }
            }
            none
        })
        .collect()
}

fn release_url(t: &Tool) -> String {
    format!("https://github.com/{}/releases/tag/{}", t.repo, t.tag)
}

/// What /layers/ lists for these payloads in this layer. Only the count and
/// the severity are repeated; the wording stays there.
fn problems(layer: &Value, tag: &str, newest: bool, parts: &BTreeSet<String>) -> Cell {
    let s = &layer["status"];
    let cell = |state, main: &str, sub: Vec<String>| Cell {
        state,
        main: main.into(),
        sub,
        href: None,
    };
    let hits: Vec<&Value> = parts.iter().filter_map(|p| s["tools"].get(p)).collect();
    if let Some(worst) = hits
        .iter()
        .min_by_key(|h| h["rank"].as_u64().unwrap_or(u64::MAX))
    {
        // Two payloads of one repository can carry the same problem, so the
        // counts are not added up.
        let n = hits
            .iter()
            .filter_map(|h| h["count"].as_u64())
            .max()
            .unwrap_or(1);
        let first = worst["first"].as_u64();
        return Cell {
            state: "has",
            main: format!("{n} listed"),
            sub: vec![match worst["worst"].as_str() {
                Some(w) if n > 1 => format!("worst: {}", clean(w)),
                Some(w) => clean(w),
                None => "severity not given".into(),
            }],
            href: Some(match first {
                Some(f) if newest => format!("/layers/#problem/{REALM}/{f}"),
                _ => format!("/layers/#{REALM}/{tag}"),
            }),
        };
    }
    let unmatched = s["unmatched"].as_u64().unwrap_or(0);
    match s["state"].as_str() {
        _ if unmatched > 0 => cell(
            "none",
            "not certain",
            vec![format!("{unmatched} listed without a clear tool")],
        ),
        Some("problems" | "none_listed") if s["covered"] == true => {
            cell("has", "none listed", vec!["by the layer".into()])
        }
        Some("problems" | "not_covered") => cell("none", "not covered yet", vec![]),
        _ => cell("none", "no list", vec![]),
    }
}

// ── products outside the layers ─────────────────────────────────────────

/// The errata entries (front matter of content/errata.md) that name this
/// product and version and have no fix yet.
fn errata(front: &toml::Table, product: &str, version: &Version) -> Vec<String> {
    let within = |e: &toml::Value| -> Option<bool> {
        let a = e.get("affected")?.as_array()?;
        let lo = Version::parse(a.first()?.as_str()?).ok()?;
        let hi = Version::parse(a.last()?.as_str()?).ok()?;
        Some(lo <= *version && *version <= hi)
    };
    front
        .get("extra")
        .and_then(|x| x.get("errata"))
        .and_then(|e| e.as_array())
        .into_iter()
        .flatten()
        .filter(|e| e.get("product").and_then(|p| p.as_str()) == Some(product))
        // A range that cannot be read is shown rather than dropped.
        .filter(|e| within(e).unwrap_or(true))
        .filter_map(|e| e.get("id")?.as_str().map(String::from))
        .collect()
}

fn read_errata(root: &Path) -> toml::Table {
    fs::read_to_string(root.join("content/errata.md"))
        .ok()
        .and_then(|t| {
            let rest = t.strip_prefix("+++\n")?;
            rest[..rest.find("\n+++")?].parse().ok()
        })
        .unwrap_or_default()
}

// ── the join ────────────────────────────────────────────────────────────

/// Names and versions become directories and URLs, so only plain ones pass.
fn plain(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// The tools of one layer, one per repository and release.
fn tools_of(layer: &Value) -> Vec<Tool> {
    let mut by: BTreeMap<(String, String), Tool> = BTreeMap::new();
    let mut names: BTreeMap<(String, String), Vec<(String, String)>> = BTreeMap::new();
    for t in layer["tools"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
    {
        let (Some(name), Some(version)) = (t["name"].as_str(), t["version"].as_str()) else {
            continue;
        };
        let repo = t["repo"].as_str().unwrap_or("");
        let tag = t["release"].as_str().unwrap_or("");
        let Some((owner, key)) = repo.split_once('/') else {
            continue;
        };
        let release = tag.strip_prefix('v').unwrap_or(tag);
        if ![name, version, owner, key, release].into_iter().all(plain) {
            eprintln!("  Warning: skipped a tool whose name or version is not plain text");
            continue;
        }
        let id = (repo.to_string(), tag.to_string());
        names
            .entry(id.clone())
            .or_default()
            .push((name.into(), version.into()));
        by.entry(id)
            .or_insert_with(|| Tool {
                repo: repo.into(),
                key: key.into(),
                name: key.into(),
                version: release.into(),
                release: release.into(),
                tag: tag.into(),
                parts: BTreeSet::new(),
            })
            .parts
            .insert(name.into());
    }
    for (id, t) in by.iter_mut() {
        // One payload under another name: say which, and its own version.
        if let [(name, version)] = names[id].as_slice() {
            if *name != t.key {
                t.name = format!("{} ({name})", t.key);
            }
            t.version = version.clone();
        }
    }
    by.into_values().collect()
}

struct Reports<'a> {
    root: &'a Path,
    fetched: &'a [Fetched],
    releases: &'a Releases,
    config: &'a PageConfig,
}

struct Report {
    facts: Facts,
    /// Address of the report as published, when there is one for this version.
    original: Option<String>,
    cells: Vec<Cell>,
    files: Vec<(String, String)>,
    release: Option<ReleaseInfo>,
}

impl Reports<'_> {
    fn url(&self, p: &Fetched, v: &Version) -> String {
        format!("/reports/{}/{v}/{}", p.name, p.entry)
    }

    /// Versions whose landing file is really on disk, newest first.
    fn versions<'b>(&self, p: &'b Fetched) -> Vec<&'b Version> {
        let dir = self.root.join("static/reports").join(&p.name);
        p.versions
            .iter()
            .filter(|v| facts::is_regular(&dir, &format!("{v}/{}", p.entry)))
            .collect()
    }

    /// Everything known about one tool version. Matched by repository.
    fn of(&self, t: &Tool) -> Report {
        let project = self.fetched.iter().find(|p| p.repo == t.repo);
        let wanted = Version::parse(&t.release).ok();
        let (mut facts, mut original, mut older) = (Facts::default(), None, None);
        let mut unreadable = None;
        if let (Some(p), Some(v)) = (project, &wanted) {
            let column = if p.mcdc { "branches" } else { "requirements" };
            let have = self.versions(p);
            if p.unreadable.contains(v) {
                facts = facts::unreadable();
                unreadable = Some(column);
            } else if have.contains(&v) {
                let dir = self
                    .root
                    .join("static/reports")
                    .join(&p.name)
                    .join(v.to_string());
                facts = if p.mcdc {
                    facts::witness(&dir.join("mcdc"), &v.to_string())
                } else {
                    facts::rivet(&dir.join("compliance"), &v.to_string())
                };
                original = Some(self.url(p, v));
            } else {
                older = have
                    .into_iter()
                    .find(|h| *h < v)
                    .map(|h| (column, h, self.url(p, h)));
            }
        }
        let release = self
            .releases
            .get(&t.repo)
            .and_then(|l| l.iter().find(|r| r.tag == t.tag))
            .cloned();
        let has = |name: &str| {
            release
                .as_ref()
                .is_some_and(|r| r.files.iter().any(|f| f == name))
        };
        let on_release: Vec<(&OnRelease, String)> = self
            .config
            .on_release
            .iter()
            .filter(|o| o.repo == t.repo)
            .map(|o| {
                (
                    o,
                    o.file
                        .replace("{tag}", &t.tag)
                        .replace("{version}", &t.release),
                )
            })
            .filter(|(_, file)| has(file))
            .collect();
        let mut cells = cells(t, &facts, older, &on_release);
        for (cell, (column, _)) in cells.iter_mut().zip(COLUMNS) {
            if Some(column) == unreadable {
                cell.main = "report can't be read".into();
            }
        }
        let mut files: Vec<(String, String)> = on_release
            .iter()
            .map(|(o, f)| (o.what.clone(), f.clone()))
            .collect();
        if let Some(r) = &release {
            for f in &r.files {
                let what = if f == "SHA256SUMS.txt" {
                    "checksums"
                } else if f.starts_with("SHA256SUMS.txt.")
                    && (f.ends_with(".sig") || f.ends_with(".bundle") || f.ends_with(".dsse.json"))
                {
                    "signature of the checksums"
                } else if f.ends_with(".cdx.json") && !f.contains(".vex.") || f == "sbom.json" {
                    "parts list (SBOM)"
                } else if f.ends_with(".vex.json") || f.ends_with(".vex.cdx.json") {
                    "statement on known vulnerabilities (VEX)"
                } else {
                    continue;
                };
                files.push((what.into(), f.clone()));
            }
        }
        Report {
            facts,
            original,
            cells,
            files,
            release,
        }
    }
}

fn say(entries: Vec<(u64, &'static str, bool)>) -> Value {
    entries
        .into_iter()
        .map(|(n, what, _)| json!({"n": n, "what": what}))
        .collect()
}

/// The data of one page. The headings and fixed sentences are in the template.
fn page(t: &Tool, r: &Report, about: Option<&String>, layers: &[String], known: &Cell) -> Value {
    let f = &r.facts;
    let other: Vec<Value> = f
        .types
        .iter()
        .flatten()
        .filter(|(k, n)| **n > 0 && !TYPES.iter().any(|t| t.0 == k.as_str()))
        .map(|(k, n)| json!({"n": n, "what": k}))
        .collect();
    let missing: Vec<&str> = COLUMNS
        .iter()
        .zip(&r.cells)
        .filter(|(_, c)| c.state != "has")
        .map(|(c, _)| c.1)
        .collect();
    json!({
        "name": t.name, "tool": t.key, "version": t.version, "release": t.release,
        "repo": t.repo, "release_url": release_url(t),
        "published": r.release.as_ref().and_then(|x| x.published.clone()),
        "about": about, "parts": t.parts, "layers": layers,
        "cells": COLUMNS.iter().zip(&r.cells).map(|(c, cell)| (c.0.to_string(), json!(cell))).collect::<serde_json::Map<_, _>>(),
        "should": say(entries(f, Part::Should)),
        "built": say(entries(f, Part::Built)),
        "tested": say(entries(f, Part::Tested)),
        "wrong": say(entries(f, Part::Wrong)),
        "other": other,
        "trace": f.trace, "validation": f.validation, "tests": f.tests, "branches": f.branches,
        "unread": f.unread, "missing": missing, "known": known,
        "original": r.original,
        "files": r.files.iter().map(|(what, name)| json!({
            "what": what, "name": name,
            "url": format!("https://github.com/{}/releases/download/{}/{}", t.repo, t.tag, name),
        })).collect::<Vec<_>>(),
    })
}

fn write_page(root: &Path, t: &Tool, data: &Value) -> Result<(), String> {
    let dir = root.join("static/reports").join(&t.key).join(&t.release);
    let put =
        |p: &Path, text: String| fs::write(p, text).map_err(|e| format!("{}: {e}", p.display()));
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    put(&dir.join("report.json"), format!("{data:#}\n"))?;
    // Only names that passed `plain` are in here, never text from an archive.
    let front = format!(
        "+++\ntitle = \"{name} {version}\"\ndescription = \"What the published reports say about {name} {version}, and what is missing.\"\n\
         path = \"reports/{key}/{release}\"\ntemplate = \"report.html\"\n\n[extra]\ndata = \"static/reports/{key}/{release}/report.json\"\n+++\n",
        name = t.name,
        version = t.version,
        key = t.key,
        release = t.release,
    );
    let content = root.join("content/reports");
    fs::create_dir_all(&content).map_err(|e| format!("{}: {e}", content.display()))?;
    put(&content.join(format!("{}-{}.md", t.key, t.release)), front)
}

/// Pages of an earlier run. Only files this tool writes are touched: they
/// name the `report.html` template.
fn remove_old_pages(root: &Path) {
    for e in fs::read_dir(root.join("content/reports"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let p = e.path();
        let ours = p.extension().is_some_and(|x| x == "md")
            && fs::read_to_string(&p).is_ok_and(|t| t.contains("\ntemplate = \"report.html\"\n"));
        if ours {
            let _ = fs::remove_file(&p);
        }
    }
    let _ = fs::remove_file(root.join("static/reports/overview.json"));
}

/// Writes the overview and the pages; returns the number of pages.
pub fn build(
    root: &Path,
    config: &PageConfig,
    fetched: &[Fetched],
    releases: &Releases,
) -> Result<usize, String> {
    remove_old_pages(root);
    let reports = Reports {
        root,
        fetched,
        releases,
        config,
    };
    let layers: Value = fs::read_to_string(root.join("static/layers.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let realm = &layers["realms"][REALM];
    let order: Vec<&str> = realm["order"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str())
        .filter(|t| plain(t) && realm["layers"][*t].is_object())
        .collect();

    // Every tool version, the layers it is in (newest first), and what the
    // newest of them lists as known problems.
    let mut tools: BTreeMap<String, (Tool, Vec<String>, Cell)> = BTreeMap::new();
    let mut by_layer: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for (i, tag) in order.iter().enumerate() {
        let layer = &realm["layers"][*tag];
        let mut rows = Vec::new();
        for t in tools_of(layer) {
            let known = problems(layer, tag, i == 0, &t.parts);
            rows.push(json!({"id": t.id(), "known": known}));
            tools
                .entry(t.id())
                .or_insert_with(|| (t, Vec::new(), known))
                .1
                .push((*tag).into());
        }
        by_layer.insert((*tag).into(), rows);
    }

    // Products: the newest release, whether or not it has a report.
    let front = read_errata(root);
    let mut products = Vec::new();
    let mut unread_products = Vec::new();
    for p in &config.products {
        let newest = releases.get(&p.repo).and_then(|list| {
            list.iter()
                .filter(|r| !r.prerelease)
                .filter_map(|r| Some((Version::parse(r.tag.strip_prefix(&p.tag_prefix)?).ok()?, r)))
                .filter(|(v, _)| v.pre.is_empty())
                .max_by(|a, b| a.0.cmp(&b.0))
        });
        let (Some((version, r)), true) = (newest, plain(&p.name)) else {
            unread_products.push(p.name.clone());
            continue;
        };
        let t = Tool {
            repo: p.repo.clone(),
            key: p.name.clone(),
            name: p.name.clone(),
            version: version.to_string(),
            release: version.to_string(),
            tag: r.tag.clone(),
            parts: BTreeSet::new(),
        };
        if !plain(&t.release) || tools.contains_key(&t.id()) {
            continue; // already in a layer, in this very version
        }
        let listed = errata(&front, &p.name, &version);
        let known = match listed.first() {
            Some(id) => Cell {
                state: "has",
                main: format!("{} listed", listed.len()),
                sub: vec!["in the errata".into()],
                href: Some(format!("/errata/#{}", id.to_lowercase())),
            },
            None => Cell {
                state: "none",
                main: "no list".into(),
                sub: vec!["not in a layer".into()],
                href: None,
            },
        };
        products.push(json!({"id": t.id(), "known": known}));
        tools.insert(t.id(), (t, Vec::new(), known));
    }

    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    for (id, (t, in_layers, known)) in &tools {
        let r = reports.of(t);
        for u in &r.facts.unread {
            eprintln!("  [{id}] {u}");
        }
        write_page(
            root,
            t,
            &page(t, &r, config.about.get(&t.key), in_layers, known),
        )?;
        rows.insert(
            id.clone(),
            Row {
                name: t.name.clone(),
                version: t.version.clone(),
                page: t.page(),
                cells: r.cells,
            },
        );
    }

    // Tools with more in their reports first, then by name.
    for list in by_layer.values_mut() {
        list.sort_by_key(|r| {
            let row = &rows[r["id"].as_str().unwrap_or("")];
            let empty = row.cells.iter().filter(|c| c.state == "none").count();
            (empty, row.name.clone())
        });
    }

    let archive: Vec<Value> = fetched
        .iter()
        .map(|p| {
            let versions = reports.versions(p);
            json!({
                "name": p.name,
                "what": if p.mcdc { "branch coverage" } else { "requirements and trace" },
                "versions": versions.iter().map(|v| json!({"v": v.to_string(), "url": reports.url(p, v)})).collect::<Vec<_>>(),
                "unreadable": p.unreadable.iter().map(Version::to_string).collect::<Vec<_>>(),
            })
        })
        .filter(|p| p["versions"] != json!([]) || p["unreadable"] != json!([]))
        .collect();

    let columns: Vec<Value> = COLUMNS.iter().map(|c| json!(c.1)).collect();
    let overview = json!({
        "layers_read": layers["generated_utc"], "realm": REALM, "columns": columns,
        "order": order, "layers": by_layer, "products": products,
        "unread_products": unread_products, "rows": rows, "archive": archive,
    });
    let path = root.join("static/reports/overview.json");
    fs::create_dir_all(root.join("static/reports")).map_err(|e| e.to_string())?;
    fs::write(&path, format!("{overview}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(tools.len())
}
