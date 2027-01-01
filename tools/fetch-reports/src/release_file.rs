//! Evidence that lies as a file of its own on a release, beside or instead of
//! a report archive: JUnit test results, rivet's numbers as JSON, a rivet
//! report in HTML.
//!
//! `read` gives the numbers of exactly this version or the reason why not. A
//! file that names another version, contradicts itself, or holds a form this
//! reader does not know is refused as a whole; a part that is missing stays
//! `None`, as in `facts`.

use crate::facts::{self, Facts, Message, TestRun, Trace};
use crate::fetch::read_members;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// How a file is read. Named in `reports.toml`.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Reader {
    /// JUnit XML whose first element is named `<tool>-<tag>`.
    Junit,
    /// An archive with `metadata.json` (names the tag) and JUnit XML.
    TestEvidence,
    /// rivet's HTML report, one page per view. It names no version.
    RivetHtml,
    /// rivet's `snapshot` JSON. It names the commit.
    RivetSnapshot,
}

pub fn read(
    reader: Reader,
    path: &Path,
    tool: &str,
    tag: &str,
    commit: Option<&str>,
) -> Result<Facts, String> {
    match reader {
        Reader::Junit => {
            let (name, run) = junit(&text(path)?)?;
            if name != format!("{tool}-{tag}") {
                return Err("it does not name this version".into());
            }
            Ok(tests(run))
        }
        Reader::TestEvidence => {
            let (meta, xml) = (
                "test-evidence/metadata.json",
                "test-evidence/test-results/junit.xml",
            );
            let mut files = read_members(path, &[meta, xml])?;
            let meta: Value = files
                .get(meta)
                .and_then(|t| serde_json::from_str(t).ok())
                .unwrap_or_default();
            if meta["tag"].as_str() != Some(tag) {
                return Err("it does not name this version".into());
            }
            let xml = files.remove(xml).ok_or("it holds no test results")?;
            Ok(tests(junit(&xml)?.1))
        }
        Reader::RivetHtml => {
            let names = ["index.html", "validate/index.html", "results/index.html"];
            let files = read_members(path, &names)?;
            if !files.contains_key("index.html") {
                return Err("it holds no first page".into());
            }
            let mut f = facts::rivet_pages(&|name| files.get(name).cloned(), false);
            f.note = Some(
                "The report itself names no version. It is the one on this version's release."
                    .into(),
            );
            Ok(f)
        }
        Reader::RivetSnapshot => snapshot(&text(path)?, commit),
    }
}

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|_| "it is not text".into())
}

fn tests(run: TestRun) -> Facts {
    Facts {
        tests: Some(run),
        ..Default::default()
    }
}

// ── JUnit XML ───────────────────────────────────────────────────────────

/// One tag: its name, attributes, and whether it opens, closes or is empty.
#[derive(Debug, PartialEq)]
enum Tag {
    Open(String, BTreeMap<String, String>),
    Close(String),
    Empty(String, BTreeMap<String, String>),
}

/// The tags of an XML file in order; text, comments and CDATA are left out.
/// Only what test results need. `None` for anything else.
fn tags(xml: &str) -> Option<Vec<Tag>> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        rest = &rest[i..];
        let skip = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find(|(open, _)| rest.starts_with(open));
        if let Some((_, end)) = skip {
            rest = &rest[rest.find(end)? + end.len()..];
            continue;
        }
        // The end of the tag: the first `>` outside quotes.
        let mut quote = None;
        let end = rest.char_indices().find_map(|(i, c)| {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '>' => return Some(i),
                None => {}
            }
            None
        })?;
        let inner = &rest[1..end];
        rest = &rest[end + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            out.push(Tag::Close(name.trim().into()));
            continue;
        }
        let (inner, empty) = match inner.strip_suffix('/') {
            Some(i) => (i, true),
            None => (inner, false),
        };
        let name_end = inner.find(char::is_whitespace).unwrap_or(inner.len());
        let (name, mut list) = (inner[..name_end].to_string(), inner[name_end..].trim());
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
            || name.is_empty()
        {
            return None; // also `<!DOCTYPE`, which could bring its own names
        }
        let mut attrs = BTreeMap::new();
        while !list.is_empty() {
            let (key, after) = list.split_once('=')?;
            let after = after.trim_start();
            let q = after.chars().next().filter(|c| "\"'".contains(*c))?;
            let (value, more) = after[1..].split_once(q)?;
            attrs.insert(key.trim().to_string(), facts::decode_entities(value));
            list = more.trim_start();
        }
        out.push(if empty {
            Tag::Empty(name, attrs)
        } else {
            Tag::Open(name, attrs)
        });
    }
    Some(out)
}

/// The name of the first element, and the run. The cases are counted one by
/// one and must give the totals that the first element states.
fn junit(xml: &str) -> Result<(String, TestRun), String> {
    let not_understood = || "its test results are in a form this site doesn't know".to_string();
    let tags = tags(xml).ok_or_else(not_understood)?;
    let Some(Tag::Open(root, head)) = tags.first() else {
        return Err(not_understood());
    };
    if root != "testsuites" && root != "testsuite" {
        return Err(not_understood());
    }
    let mut run = TestRun::default();
    let mut open: Vec<&str> = Vec::new();
    // What the case that is open turned out to be.
    let mut case: Option<&str> = None;
    fn count(run: &mut TestRun, outcome: &str) {
        match outcome {
            "failure" => run.failed += 1,
            "skipped" => run.skipped += 1,
            "notrun" => run.not_run += 1,
            _ => run.passed += 1,
        }
    }
    for (i, tag) in tags.iter().enumerate() {
        match tag {
            Tag::Open(name, attrs) | Tag::Empty(name, attrs) => {
                let parent = open.last().copied();
                let known = match name.as_str() {
                    "testsuites" => i == 0,
                    "testsuite" => i == 0 || matches!(parent, Some("testsuites" | "testsuite")),
                    "testcase" => parent == Some("testsuite"),
                    "failure" | "error" | "skipped" => parent == Some("testcase"),
                    "system-out" | "system-err" | "properties" | "property" => parent.is_some(),
                    _ => false,
                };
                if !known {
                    return Err(not_understood());
                }
                let empty = matches!(tag, Tag::Empty(..));
                match name.as_str() {
                    "testcase" => {
                        let started = match attrs.get("status").map(String::as_str) {
                            Some("notrun" | "disabled") => "notrun",
                            _ => "passed",
                        };
                        if empty {
                            count(&mut run, started);
                        } else {
                            case = Some(started);
                        }
                    }
                    // A failure outweighs whatever else the case says.
                    "failure" | "error" => case = Some("failure"),
                    "skipped" if case != Some("failure") => case = Some("skipped"),
                    _ => {}
                }
                if !empty {
                    open.push(name);
                }
            }
            Tag::Close(name) => {
                if open.pop() != Some(name.as_str()) {
                    return Err(not_understood());
                }
                if name == "testcase" {
                    count(&mut run, case.take().unwrap_or("passed"));
                }
            }
        }
    }
    if !open.is_empty() {
        return Err("it is cut off".into());
    }
    let says = |key: &str| head.get(key).map(|n| n.parse::<u64>());
    let total = says("tests").and_then(Result::ok);
    let failed = [says("failures"), says("errors")]
        .into_iter()
        .flatten()
        .try_fold(0, |sum, n| n.map(|n| sum + n));
    let fits = total == Some(run.total())
        && failed == Ok(run.failed)
        && says("skipped").is_none_or(|n| n == Ok(run.skipped));
    if !fits {
        return Err("its totals and its list of tests don't agree".into());
    }
    run.date = head.get("timestamp").and_then(|t| facts::day(t));
    Ok((head.get("name").cloned().unwrap_or_default(), run))
}

// ── rivet snapshot ──────────────────────────────────────────────────────

fn snapshot(text: &str, commit: Option<&str>) -> Result<Facts, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "it is not complete JSON")?;
    if !matches!(v["schema_version"].as_u64(), Some(1 | 2)) {
        return Err("its format is not known to this site".into());
    }
    let commit = commit.ok_or("the release's commit could not be looked up")?;
    let made_from = v["git_commit"].as_str().unwrap_or("");
    if made_from.len() < 7 || !commit.starts_with(made_from) {
        return Err("it was not made from this version's commit".into());
    }
    let mut f = Facts::default();

    let types: Option<BTreeMap<String, u64>> = v["stats"]["by_type"].as_object().and_then(|o| {
        o.iter()
            .map(|(k, n)| Some((facts::clean(k), n.as_u64()?)))
            .collect()
    });
    let types = types
        .filter(|t| !t.is_empty())
        .ok_or("it lists no entries")?;
    if v["stats"]["total"].as_u64() != Some(types.values().sum()) {
        return Err("its numbers of entries don't add up".into());
    }
    f.types = Some(types);

    f.trace = trace(&v["coverage"]);
    if f.trace.is_none() {
        f.unread
            .push("The report's trace numbers are missing or don't add up.".into());
    }

    let d = &v["diagnostics"];
    let list = |severity: &str| -> Vec<Message> {
        let text = |i: &Value, key: &str| facts::clean(i[key].as_str().unwrap_or(""));
        d["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["severity"] == severity)
            .map(|i| Message {
                entry: text(i, "artifact_id"),
                rule: text(i, "rule"),
                text: text(i, "message"),
            })
            .collect()
    };
    let (e, w) = (list("error"), list("warning"));
    if d["errors"].as_u64() == Some(e.len() as u64)
        && d["warnings"].as_u64() == Some(w.len() as u64)
    {
        f.validation = Some(facts::validation(e.len() as u64, w.len() as u64, e, w));
    } else {
        f.unread
            .push("The report's errors and warnings are missing or don't add up.".into());
    }
    if v["git_dirty"] == true {
        f.note = Some(format!(
            "The numbers were made from commit {made_from} while files in the working copy differed from it."
        ));
    }
    Ok(f)
}

/// The share over all rules, counted again from the rules.
fn trace(c: &Value) -> Option<Trace> {
    let (mut covered, mut total) = (0, 0);
    for r in c["rules"].as_array()? {
        let (a, b) = (r["covered"].as_u64()?, r["total"].as_u64()?);
        if a > b {
            return None;
        }
        covered += a;
        total += b;
    }
    let share = facts::share(covered, total)?;
    let overall = c["overall"].as_f64()?;
    let counted = covered as f64 * 100.0 / total as f64;
    ((overall - counted).abs() < 0.01).then_some(share)
}
