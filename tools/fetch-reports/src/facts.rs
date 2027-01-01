//! What one published report archive says, read from the extracted files.
//!
//! A structured file is used when the archive has one: `artifacts.yaml` for the
//! entries of a rivet report, `report.json`, `coverage-report.json` and
//! `traceability-matrix.json` for a witness bundle. Trace percentage,
//! validation results and test runs exist only as HTML, in two layouts (one
//! long page, or one page per view).
//!
//! The rule for all of it: what is not there, or cannot be read, is `None` and
//! is shown as "not in a report". Nothing here turns a missing value into 0.
//! All text comes from other repositories and is data: it is decoded to plain
//! text and handed on as strings.

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Messages kept per severity. The page says how many there are in all and
/// links the original.
pub const MAX_ERRORS: usize = 100;
pub const MAX_WARNINGS: usize = 20;
const MAX_TEXT: usize = 400;

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct Facts {
    /// Number of entries by type, the project's own entries only.
    pub types: Option<BTreeMap<String, u64>>,
    pub trace: Option<Trace>,
    pub validation: Option<Validation>,
    pub tests: Option<TestRun>,
    /// Test runs the report lists without naming the version that was tested.
    pub recorded: Option<Recorded>,
    pub branches: Option<Branches>,
    /// The version the archive names, when that is not the release's version.
    /// Nothing else is filled then.
    pub other_version: Option<String>,
    /// What could not be read, in plain words.
    pub unread: Vec<String>,
    /// What a reader should know about where the numbers come from.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trace {
    /// As the report prints it, or one decimal from `covered` and `total`.
    pub percent: String,
    pub covered: Option<u64>,
    pub total: Option<u64>,
}

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct Validation {
    pub errors: u64,
    pub warnings: u64,
    pub error_list: Vec<Message>,
    pub warning_list: Vec<Message>,
    /// Warnings by rule, most frequent first. Empty when the report's list is
    /// shorter than its own count.
    pub warning_rules: Vec<(String, u64)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Message {
    pub entry: String,
    pub rule: String,
    pub text: String,
}

impl Facts {
    /// Takes over what a file beside the report adds. A number the report
    /// gives itself stays.
    pub fn add(&mut self, more: Facts) {
        self.types = self.types.take().or(more.types);
        self.trace = self.trace.take().or(more.trace);
        self.validation = self.validation.take().or(more.validation);
        self.tests = self.tests.take().or(more.tests);
        self.recorded = self.recorded.take().or(more.recorded);
        self.note = self.note.take().or(more.note);
        self.unread.extend(more.unread);
    }
}

/// The test results of one version.
#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct TestRun {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
    pub not_run: u64,
    pub date: Option<String>,
}

impl TestRun {
    pub fn total(&self) -> u64 {
        self.passed + self.failed + self.skipped + self.not_run
    }
    /// A file in which no test ran says nothing about the tool.
    pub fn ran(&self) -> bool {
        self.passed + self.failed > 0
    }
}

/// Test runs listed in a rivet report. rivet copies them from release to
/// release, and they name no version: rivet's own reports still listed a run
/// of March 2026 in December.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Recorded {
    pub runs: u64,
    pub passed: u64,
    pub failed: u64,
    pub newest: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Branches {
    /// Decisions over a set of small programs.
    Decisions {
        full: u64,
        total: u64,
        programs: u64,
    },
    /// Branches taken in one module.
    Taken { covered: u64, total: u64 },
}

// ── text out of HTML ────────────────────────────────────────────────────

pub fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let known = rest.find(';').filter(|e| *e <= 10).and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                "mdash" => '\u{2014}',
                "ndash" => '\u{2013}',
                "rarr" => '\u{2192}',
                "larr" => '\u{2190}',
                _ => {
                    let n = name.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end))
        });
        match known {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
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

/// Text from an archive as one plain line, safe to hand on: no control
/// characters, limited length, and none of the marks that Zola or the
/// markdown twin would read as syntax.
pub fn clean(s: &str) -> String {
    let visible: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        // Direction overrides and zero-width marks can make text read as
        // something else than it is.
        .filter(
            |c| !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF),
        )
        .collect();
    let line = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out: String = line.chars().take(MAX_TEXT).collect();
    if out.len() < line.len() {
        out.push('\u{2026}');
    }
    for (bad, good) in [("{%", "{ %"), ("{{", "{ {"), ("](", "] ("), ("@/", "@ /")] {
        while out.contains(bad) {
            out = out.replace(bad, good);
        }
    }
    out
}

fn text_of(html: &str) -> String {
    clean(&all_text_of(html))
}

/// The text between the tags, at full length. Not for showing.
pub fn all_text_of(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        match rest[i..].find('>') {
            Some(e) => rest = &rest[i + e + 1..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    decode_entities(&out)
}

fn after<'a>(s: &'a str, mark: &str) -> Option<&'a str> {
    s.find(mark).map(|i| &s[i + mark.len()..])
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let rest = after(s, open)?;
    rest.find(close).map(|e| &rest[..e])
}

/// The cells of every row of the first table in `html`, header included.
/// `None` when there is no complete table.
fn first_table(html: &str) -> Option<Vec<Vec<String>>> {
    let table = between(html, "<table", "</table>")?;
    let mut rows = Vec::new();
    for row in table.split("<tr").skip(1) {
        let row = row.split("</tr>").next().unwrap_or("");
        let mut cells = Vec::new();
        for cell in row.split("<t").skip(1) {
            if !cell.starts_with('d') && !cell.starts_with('h') {
                continue;
            }
            let Some(body) = cell.find('>').map(|i| &cell[i + 1..]) else {
                continue;
            };
            let body = body.split("</t").next().unwrap_or("");
            cells.push(text_of(body));
        }
        rows.push(cells);
    }
    Some(rows)
}

/// The number before `word` in a text such as "0 errors, 831 warnings".
fn number_before(text: &str, word: &str) -> Option<u64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.iter().enumerate().find_map(|(i, w)| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        (i > 0 && w.strip_suffix('s').unwrap_or(w) == word)
            .then(|| words[i - 1].parse().ok())
            .flatten()
    })
}

// ── rivet reports ───────────────────────────────────────────────────────

/// Entries by type from rivet's `artifacts.yaml` export.
///
/// The file holds the entries of linked projects too, with the project as a
/// prefix (`kiln:REQ_1`). Those belong to somebody else's report and are not
/// counted. The export writes every entry as `- id:` in the first column and
/// its type as `  type:` in the third, and indents block text further, so the
/// two lines can be read without a YAML parser. Whatever does not follow that
/// shape gives `None`.
pub fn types_from_yaml(yaml: &str) -> Option<BTreeMap<String, u64>> {
    let mut lines = yaml.lines();
    if lines.next()?.trim_end() != "artifacts:" {
        return None;
    }
    let mut out = BTreeMap::new();
    let mut open: Option<String> = None;
    for line in lines {
        if let Some(id) = line.strip_prefix("- id: ") {
            if open.is_some() {
                return None; // an entry without a type
            }
            open = Some(id.trim().trim_matches(['\'', '"']).to_string());
        } else if let Some(t) = line.strip_prefix("  type: ") {
            let id = open.take()?;
            if !id.contains(':') {
                *out.entry(clean(t.trim_matches(['\'', '"']))).or_insert(0) += 1;
            }
        }
    }
    (open.is_none() && !out.is_empty()).then_some(out)
}

/// Entries by type from the "Artifacts by Type" table of either layout.
fn types_from_html(html: &str) -> Option<BTreeMap<String, u64>> {
    let rows = first_table(after(html, "Artifacts by Type</h")?)?;
    let mut out = BTreeMap::new();
    for row in rows.iter().skip(1) {
        let [name, count] = row.as_slice() else {
            return None;
        };
        let count: u64 = count.parse().ok()?;
        if name == "Total" {
            if out.values().sum::<u64>() != count {
                return None;
            }
            continue;
        }
        out.insert(name.clone(), count);
    }
    (!out.is_empty()).then_some(out)
}

/// A share in percent with one decimal. `None` when nothing was counted.
pub fn share(covered: u64, total: u64) -> Option<Trace> {
    (total > 0 && covered <= total).then(|| Trace {
        percent: format!("{:.1}", covered as f64 * 100.0 / total as f64),
        covered: Some(covered),
        total: Some(total),
    })
}

/// The day of a timestamp such as `2026-12-09T19:58:56Z`.
pub fn day(timestamp: &str) -> Option<String> {
    let day = timestamp.get(..10)?;
    let fits = day.char_indices().all(|(i, c)| match i {
        4 | 7 => c == '-',
        _ => c.is_ascii_digit(),
    });
    fits.then(|| day.to_string())
}

fn trace_from_html(html: &str) -> Option<Trace> {
    // One page per view: "1108 / 1547 coverage checks across 35 rules".
    if let Some(end) = html.find(" coverage checks across") {
        let line = html[..end].rsplit('>').next()?;
        let (covered, total) = line.split_once(" / ")?;
        return share(covered.trim().parse().ok()?, total.trim().parse().ok()?);
    }
    // One long page: "Overall coverage: 88.7%". An export without rules
    // prints a percentage all the same, so a counted rule must be there.
    let section = between(html, "<section id=\"coverage\"", "</section>")?;
    let overall = text_of(between(section, "Overall coverage:", "</p>")?);
    let percent = overall.trim().strip_suffix('%')?.trim();
    let value: f64 = percent.parse().ok()?;
    let counted = first_table(section)?
        .iter()
        .skip(1)
        .any(|r| r.get(3).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) > 0);
    (counted && (0.0..=100.0).contains(&value)).then(|| Trace {
        percent: percent.to_string(),
        covered: None,
        total: None,
    })
}

fn rules_of(messages: &[Message], count: u64) -> Vec<(String, u64)> {
    if messages.len() as u64 != count {
        return Vec::new();
    }
    let mut by: BTreeMap<&str, u64> = BTreeMap::new();
    for m in messages {
        *by.entry(m.rule.as_str()).or_insert(0) += 1;
    }
    let mut out: Vec<(String, u64)> = by.into_iter().map(|(r, n)| (r.to_string(), n)).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

pub fn validation(
    errors: u64,
    warnings: u64,
    mut e: Vec<Message>,
    mut w: Vec<Message>,
) -> Validation {
    let warning_rules = rules_of(&w, warnings);
    e.truncate(MAX_ERRORS);
    w.truncate(MAX_WARNINGS);
    Validation {
        errors,
        warnings,
        error_list: e,
        warning_list: w,
        warning_rules,
    }
}

/// The long page: cards with the counts, then a list per severity.
fn validation_from_section(html: &str) -> Option<Validation> {
    let section = between(html, "<section id=\"validation\"", "</section>")?;
    let card = |label: &str| -> Option<u64> {
        let rest = after(section, &format!("<div class=\"label\">{label}</div>"))?;
        text_of(between(rest, "<div", "</div>").map(|d| &d[d.find('>').map_or(0, |i| i + 1)..])?)
            .parse()
            .ok()
    };
    let (errors, warnings) = (card("Errors")?, card("Warnings")?);
    let list = |class: &str| -> Vec<Message> {
        let Some(list) = between(section, &format!("<h2 class=\"{class}\">"), "</ul>") else {
            return Vec::new();
        };
        list.split("<li>")
            .skip(1)
            .map(|li| Message {
                entry: between(li, "<strong>", "</strong>")
                    .map(text_of)
                    .unwrap_or_default(),
                rule: between(li, "<span class=\"diag-rule\">", "</span>")
                    .map(|r| text_of(r).trim_matches(['[', ']']).to_string())
                    .unwrap_or_default(),
                text: text_of(
                    after(li, "<span class=\"diag-rule\">")
                        .and_then(|r| after(r, "</span>"))
                        .unwrap_or(li)
                        .split("</li>")
                        .next()
                        .unwrap_or(""),
                ),
            })
            .collect()
    };
    Some(validation(
        errors,
        warnings,
        list("severity-error"),
        list("severity-warning"),
    ))
}

/// One page per view: `validate/index.html`, a summary line and one table.
fn validation_from_view(html: &str) -> Option<Validation> {
    let bar = after(html, "<div class=\"validation-bar")?;
    let bar = text_of(&between(bar, ">", "</div>")?.replace("&mdash;", " "));
    let (errors, warnings) = (
        number_before(&bar, "error")?,
        number_before(&bar, "warning")?,
    );
    let (mut e, mut w) = (Vec::new(), Vec::new());
    for row in first_table(html).unwrap_or_default().into_iter().skip(1) {
        let Ok([severity, entry, rule, text]) = <[String; 4]>::try_from(row) else {
            continue;
        };
        let m = Message { entry, rule, text };
        match severity.as_str() {
            "ERROR" => e.push(m),
            "WARN" => w.push(m),
            _ => {}
        }
    }
    Some(validation(errors, warnings, e, w))
}

fn recorded_from_html(html: &str, results: Option<String>) -> Option<Recorded> {
    let card = between(html, "<h3>Test Results</h3>", "View all test runs")?;
    let text = text_of(&card.replace("</", " </"));
    let r = Recorded {
        runs: number_before(&text, "run")?,
        passed: number_before(&text, "passed")?,
        failed: number_before(&text, "failed")?,
        newest: results.and_then(|page| {
            let rows = first_table(&page)?;
            let column = rows.first()?.iter().position(|h| h == "Timestamp")?;
            rows.iter().filter_map(|r| day(r.get(column)?)).max()
        }),
    };
    (r.runs > 0).then_some(r)
}

fn semver_of(s: &str) -> Option<&str> {
    let s = s.trim().trim_start_matches('v');
    semver::Version::parse(s).is_ok().then_some(s)
}

/// The version an archive gives in the first line of its README.
fn stated_version(readme: &str) -> Option<String> {
    let first = readme.lines().next()?;
    if !first.to_lowercase().contains("bundle") {
        return None;
    }
    semver_of(first.split_whitespace().last()?).map(String::from)
}

/// Whether `rel` under `base` is a regular file reached through real folders
/// only. Nothing in an extracted archive is read through a link.
pub fn is_regular(base: &Path, rel: &str) -> bool {
    let mut path = base.to_path_buf();
    let mut last = None;
    for part in rel.split('/') {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(m) if !m.file_type().is_symlink() => last = Some(m),
            _ => return false,
        }
    }
    last.is_some_and(|m| m.is_file())
}

fn read(base: &Path, rel: &str) -> Option<String> {
    is_regular(base, rel)
        .then(|| fs::read_to_string(base.join(rel)).ok())
        .flatten()
}

/// What is known when the archive on the release could not be read at all.
pub fn unreadable() -> Facts {
    Facts {
        unread: vec![
            "The report on this release can't be read, so this page shows nothing from it.".into(),
        ],
        ..Default::default()
    }
}

fn another_version(dir: &Path, readme: &str, version: &str) -> Option<Facts> {
    let other = stated_version(&read(dir, readme)?)?;
    (other != version).then(|| Facts {
        unread: vec![format!(
            "The archive on this release says that it is the report of version {other}, so none of its numbers are used."
        )],
        other_version: Some(other),
        ..Default::default()
    })
}

/// A rivet report: `dir` is the extracted `compliance/` directory.
pub fn rivet(dir: &Path, version: &str) -> Facts {
    if let Some(f) = another_version(dir, "README.md", version) {
        return f;
    }
    let list = fs::symlink_metadata(dir.join("artifacts.yaml")).is_ok();
    rivet_pages(&|name| read(dir, name), list)
}

/// A rivet report from its files. `list` says that `artifacts.yaml` is there,
/// readable or not.
pub fn rivet_pages(get: &dyn Fn(&str) -> Option<String>, list: bool) -> Facts {
    let mut f = Facts::default();
    let Some(html) = get("index.html") else {
        f.unread
            .push("The report's first page could not be read.".into());
        return f;
    };
    let shown = types_from_html(&html);
    f.types = if list {
        let counted = get("artifacts.yaml").and_then(|y| types_from_yaml(&y));
        if counted.is_none() {
            f.unread
                .push("The report's list of entries (artifacts.yaml) could not be read.".into());
            None
        } else if shown.is_some() && shown != counted {
            f.unread.push(
                "Two files of the report give different numbers of entries, so this page shows neither.".into(),
            );
            None
        } else {
            counted
        }
    } else {
        shown
    };
    f.trace = trace_from_html(&html);
    f.validation = validation_from_section(&html)
        .or_else(|| validation_from_view(&get("validate/index.html")?));
    f.recorded = recorded_from_html(&html, get("results/index.html"));
    f
}

// ── witness bundles ─────────────────────────────────────────────────────

fn json(base: &Path, rel: &str) -> Option<Value> {
    serde_json::from_str(&read(base, rel)?).ok()
}

/// Decisions over all programs in `verdict-evidence/`. One unreadable report
/// makes the whole sum `None`: a total with a program missing would look like
/// the total.
fn decisions(dir: &Path) -> Option<Result<Branches, ()>> {
    let mut programs: Vec<_> = fs::read_dir(dir.join("verdict-evidence"))
        .ok()?
        .flatten()
        .filter(|e| !e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    programs.sort();
    if programs.is_empty() {
        return None;
    }
    let (mut full, mut total) = (0, 0);
    for p in &programs {
        let one = json(dir, &format!("verdict-evidence/{p}/report.json")).and_then(|r| {
            let o = &r["overall"];
            let (f, t) = (
                o["decisions_full_mcdc"].as_u64()?,
                o["decisions_total"].as_u64()?,
            );
            (f <= t).then_some((f, t))
        });
        let Some((a, b)) = one else {
            return Some(Err(()));
        };
        full += a;
        total += b;
    }
    Some(Ok(Branches::Decisions {
        full,
        total,
        programs: programs.len() as u64,
    }))
}

/// The matrix lists its requirements, and only counts features and design
/// decisions. The two counts of requirements must agree.
fn matrix_types(m: &Value) -> Option<BTreeMap<String, u64>> {
    let totals = &m["totals"];
    let listed = m["requirements"].as_array()?.len() as u64;
    if totals["requirements"].as_u64()? != listed {
        return None;
    }
    let mut out = BTreeMap::from([("requirement".to_string(), listed)]);
    for (key, kind) in [
        ("features", "feature"),
        ("design_decisions", "design-decision"),
    ] {
        if let Some(n) = totals[key].as_u64() {
            out.insert(kind.to_string(), n);
        }
    }
    Some(out)
}

/// A witness evidence bundle: `dir` is the extracted `mcdc/` directory.
pub fn witness(dir: &Path, version: &str) -> Facts {
    if let Some(f) = another_version(dir, "README.txt", version) {
        return f;
    }
    let mut f = Facts::default();
    f.branches = match decisions(dir) {
        Some(Ok(b)) => Some(b),
        Some(Err(())) => {
            f.unread.push(
                "The result of at least one program could not be read, so no total is shown."
                    .into(),
            );
            None
        }
        None => json(dir, "coverage-report.json").and_then(|c| {
            let (covered, total) = (
                c["covered_branches"].as_u64()?,
                c["total_branches"].as_u64()?,
            );
            (total > 0 && covered <= total).then_some(Branches::Taken { covered, total })
        }),
    };
    let matrix = "traceability-matrix.json";
    if fs::symlink_metadata(dir.join(matrix)).is_ok() {
        f.types = json(dir, matrix).and_then(|m| matrix_types(&m));
        if f.types.is_none() {
            f.unread
                .push("The report's list of requirements could not be read.".into());
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: &str = r##"<h2>Artifacts by Type</h2>
<table><thead><tr><th>Type</th><th>Count</th></tr></thead><tbody>
<tr><td>hazard</td><td>2</td></tr><tr><td>sw-req</td><td>1</td></tr>
<tr><th>Total</th><th>3</th></tr></tbody></table>
<section id="coverage"><p>Overall coverage: <span class="badge">65.9%</span></p>
<table><thead><tr><th>Rule</th><th>Source Type</th><th>Covered</th><th>Total</th><th>%</th></tr></thead>
<tbody><tr><td>r</td><td>hazard</td><td>1</td><td>2</td><td>50%</td></tr></tbody></table></section>
<section id="validation"><div class="summary-card"><div class="label">Errors</div><div class="value severity-error">1</div></div>
<div class="summary-card"><div class="label">Warnings</div><div class="value severity-warning">2</div></div>
<h2 class="severity-error">Errors (1)</h2><ul class="diag-list">
<li><span class="severity-error">x</span> <a href="#art-A"><strong>A-1</strong></a> <span class="diag-rule">[broken-link]</span> link &#39;x&#39; to &lt;script&gt;alert(1)&lt;/script&gt; {% raw %}</li></ul>
<h2 class="severity-warning">Warnings (2)</h2><ul class="diag-list">
<li><strong>B-1</strong> <span class="diag-rule">[r2]</span> one</li><li><strong>B-2</strong> <span class="diag-rule">[r2]</span> two</li></ul></section>"##;

    #[test]
    fn long_page() {
        let t = types_from_html(LONG).unwrap();
        assert_eq!((t["hazard"], t["sw-req"], t.len()), (2, 1, 2));
        assert_eq!(trace_from_html(LONG).unwrap().percent, "65.9");
        let v = validation_from_section(LONG).unwrap();
        assert_eq!((v.errors, v.warnings), (1, 2));
        assert_eq!(v.error_list[0].entry, "A-1");
        assert_eq!(v.error_list[0].rule, "broken-link");
        assert_eq!(
            v.error_list[0].text,
            "link 'x' to <script>alert(1)</script> { % raw %}"
        );
        assert_eq!(v.warning_rules, vec![("r2".to_string(), 2)]);
    }

    #[test]
    fn a_total_that_does_not_add_up_is_not_used() {
        assert!(types_from_html(&LONG.replace("<th>3</th>", "<th>4</th>")).is_none());
        assert!(
            types_from_html(&LONG.replace("<td>2</td></tr><tr>", "<td>?</td></tr><tr>")).is_none()
        );
    }

    #[test]
    fn a_missing_field_is_none_not_zero() {
        assert!(trace_from_html(&LONG.replace("Overall coverage", "x")).is_none());
        assert!(
            trace_from_html(&LONG.replace("<td>1</td><td>2</td>", "<td>0</td><td>0</td>"))
                .is_none()
        );
        assert!(validation_from_section(&LONG.replace(">Errors</div>", ">Faults</div>")).is_none());
        assert!(recorded_from_html(LONG, None).is_none());
    }

    #[test]
    fn one_page_per_view() {
        let over = r#"<h3>Traceability Coverage</h3><div>1108 / 1547 coverage checks across 35 rules</div>
<h3>Test Results</h3><div>100%</div><div><span>1 runs</span><span>10 passed</span><span>0 failed</span></div><a>View all test runs</a>"#;
        let t = trace_from_html(over).unwrap();
        assert_eq!((t.percent.as_str(), t.covered), ("71.6", Some(1108)));
        assert_eq!(
            recorded_from_html(over, None).unwrap(),
            Recorded {
                runs: 1,
                passed: 10,
                failed: 0,
                newest: None
            }
        );
        assert!(recorded_from_html(&over.replace("1 runs", "0 runs"), None).is_none());
        let v = validation_from_view(
            r#"<div class="validation-bar fail">3 issues found &mdash; 1 errors, 1 warnings, 1 info</div>
<table><thead><tr><th>Severity</th><th>Artifact</th><th>Rule</th><th>Message</th></tr></thead><tbody>
<tr><td><span>ERROR</span></td><td><a>CP-2</a></td><td>u</td><td>bad</td></tr>
<tr><td>WARN</td><td>SG-1</td><td>w</td><td>hm</td></tr></tbody></table>"#,
        )
        .unwrap();
        assert_eq!((v.errors, v.warnings), (1, 1));
        assert_eq!(v.error_list[0].entry, "CP-2");
    }

    #[test]
    fn yaml_counts_own_entries_only() {
        let y = "artifacts:\n- id: REQ-1\n  type: requirement\n  description: |\n    - id: no\n    type: no\n- id: kiln:REQ-1\n  type: requirement\n- id: 'H-1'\n  type: hazard\n";
        let t = types_from_yaml(y).unwrap();
        assert_eq!((t["requirement"], t["hazard"]), (1, 1));
        assert!(types_from_yaml("artifacts:\n- id: A\n- id: B\n  type: x\n").is_none());
        assert!(types_from_yaml("artifacts:\n- id: A\n").is_none());
        assert!(types_from_yaml("<html>").is_none());
        assert!(types_from_yaml("").is_none());
    }

    #[test]
    fn a_matrix_whose_counts_disagree_is_not_used() {
        let m = |n: u64| {
            serde_json::json!({"requirements": [{"id": "A"}, {"id": "B"}],
                "totals": {"requirements": n, "features": 5}})
        };
        let t = matrix_types(&m(2)).unwrap();
        assert_eq!((t["requirement"], t["feature"], t.len()), (2, 5, 2));
        assert!(matrix_types(&m(3)).is_none());
    }

    #[test]
    fn stated_versions() {
        assert_eq!(
            stated_version("# Rivet compliance bundle — v0.44.1\n").as_deref(),
            Some("0.44.1")
        );
        assert_eq!(
            stated_version("Witness Compliance Evidence Bundle - v4.0.0").as_deref(),
            Some("4.0.0")
        );
        assert_eq!(stated_version("# About v1.0.0"), None);
    }

    #[test]
    fn text_is_plain() {
        assert_eq!(
            clean("a\u{0}\n b\u{202e}{{< x >}} [t](@/a)"),
            "a b{ {< x >}} [t] (@ /a)"
        );
        assert_eq!(
            text_of("a <b>&amp;lt;</b> &bogus; &#x26A0;"),
            "a &lt; &bogus; \u{26A0}"
        );
        assert!(clean(&"x".repeat(5000)).chars().count() <= MAX_TEXT + 1);
    }
}
