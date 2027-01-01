//! The pages from a small planted site: what a missing field, a wrong version,
//! a broken archive, a report with errors and HTML in foreign text do to them.

use fetch_reports::pages::{Fetched, PageConfig, ReleaseInfo, Releases, build};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG: &str = r#"
[about]
synth = "Turns this into that."
[[product]]
name = "wohl"
repo = "o/wohl"
[[product]]
name = "relay"
repo = "o/relay"
tag_prefix = "falcon-v"
[[on_release]]
repo = "o/kiln"
file = "rivet-snapshot-{tag}.json"
what = "numbers"
column = "requirements"
"#;

fn site(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    for d in ["static/reports", "content/reports"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    let tool = |name: &str, repo: &str, v: &str| json!({"name": name, "version": v, "repo": format!("o/{repo}"), "release": format!("v{v}")});
    let status = json!({"state": "problems", "covered": true, "unmatched": 0,
        "tools": {"kiln": {"count": 2, "worst": "high", "rank": 2, "first": 3}}});
    fs::write(dir.join("static/layers.json"), json!({"generated_utc": "2027-01-01T00:00:00Z", "realms": {"pulseengine": {
        "order": ["2", "1", "0"],
        "layers": {
            "2": {"status": status, "tools": {
                "a": tool("synth", "synth", "2.0.0"), "b": tool("wsc", "sigil", "1.0.0"),
                "c": tool("rivet", "rivet", "1.0.0"), "d": tool("rivet-sdlc", "rivet", "1.0.0"),
                "e": tool("kiln", "kiln", "1.0.0"), "f": tool("loom", "loom", "3.0.0"),
                "g": tool("../../evil", "evil", "1.0.0"),
            }},
            "0": {"status": {"state": "problems", "covered": false, "unmatched": 0, "tools": {}},
                  "tools": {"e": tool("kiln", "kiln", "0.8.0")}},
            "1": {"status": {"state": "not_covered", "covered": false, "unmatched": 0, "tools": {}},
                  "tools": {"a": tool("synth", "synth", "1.0.0"), "e": tool("kiln", "kiln", "0.9.0")}},
        }}}}).to_string()).unwrap();
    fs::write(dir.join("content/errata.md"),
        "+++\ntitle = \"E\"\n[[extra.errata]]\nid = \"WOHL-1\"\nproduct = \"wohl\"\naffected = [\"0.1.0\", \"0.7.0\"]\n+++\ntext\n").unwrap();
    fs::write(
        dir.join("content/reports/_index.md"),
        "+++\ntemplate = \"reports.html\"\n+++\n",
    )
    .unwrap();
    dir
}

fn report(site: &Path, tool: &str, v: &str, html: &str) {
    let d = site.join(format!("static/reports/{tool}/{v}/compliance"));
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("index.html"), html).unwrap();
}

const PAGE: &str = r#"<h2>Artifacts by Type</h2><table><tr><th>Type</th><th>Count</th></tr>
<tr><td>sw-req</td><td>7</td></tr><tr><td>odd&lt;b&gt;</td><td>1</td></tr></table>
<section id="validation"><div class="label">Errors</div><div class="v">2</div><div class="label">Warnings</div><div class="v">0</div>
<h2 class="severity-error">Errors (2)</h2><ul><li><strong>A</strong><span class="diag-rule">[x]</span> bad &lt;img src=x onerror=alert(1)&gt;</li></ul></section>"#;

fn project(name: &str, versions: &[&str]) -> Fetched {
    Fetched {
        name: name.into(),
        repo: format!("o/{name}"),
        mcdc: false,
        entry: "compliance/index.html".into(),
        versions: versions.iter().map(|v| v.parse().unwrap()).collect(),
        unreadable: Vec::new(),
    }
}

fn releases(list: &[(&str, &str, &[&str])]) -> Releases {
    let mut out = Releases::new();
    for (repo, tag, files) in list {
        out.entry(format!("o/{repo}"))
            .or_default()
            .push(ReleaseInfo {
                tag: (*tag).into(),
                files: files.iter().map(|f| f.to_string()).collect(),
                ..Default::default()
            });
    }
    out
}

fn run(site: &Path, fetched: &[Fetched], releases: &Releases) -> Value {
    let config: PageConfig = toml::from_str(CONFIG).unwrap();
    build(site, &config, fetched, releases).unwrap();
    serde_json::from_str(&fs::read_to_string(site.join("static/reports/overview.json")).unwrap())
        .unwrap()
}

fn cell<'a>(o: &'a Value, row: &str, column: usize) -> &'a Value {
    &o["rows"][row]["cells"][column]
}

#[test]
fn a_report_fills_its_own_version_only() {
    let s = site("own");
    report(&s, "synth", "1.0.0", PAGE);
    let o = run(&s, &[project("synth", &["1.0.0"])], &Releases::new());
    assert_eq!(cell(&o, "synth/1.0.0", 0)["main"], "7");
    // 2.0.0 has no report: the older one is named, its number is not shown.
    let c = cell(&o, "synth/2.0.0", 0);
    assert_eq!(
        (c["state"].as_str(), c["main"].as_str()),
        (Some("older"), Some("older report"))
    );
    assert_eq!(c["sub"][0], "1.0.0");
    assert_eq!(c["href"], "/reports/synth/1.0.0/compliance/index.html");
    // A newer report never stands in for an older version.
    let s = site("newer");
    report(&s, "synth", "2.0.0", PAGE);
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    assert_eq!(cell(&o, "synth/1.0.0", 0)["main"], "not in a report");
}

#[test]
fn missing_is_not_zero() {
    let s = site("missing");
    report(&s, "synth", "2.0.0", "<h1>nothing here</h1>");
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    for column in 0..5 {
        assert_eq!(cell(&o, "synth/2.0.0", column)["state"], "none");
        assert_eq!(cell(&o, "synth/2.0.0", column)["main"], "not in a report");
    }
    let d: Value = serde_json::from_str(
        &fs::read_to_string(s.join("static/reports/synth/2.0.0/report.json")).unwrap(),
    )
    .unwrap();
    assert!(d["trace"].is_null() && d["validation"].is_null() && d["tests"].is_null());
    assert_eq!(d["missing"].as_array().unwrap().len(), 5);
}

#[test]
fn an_archive_for_another_version_fills_nothing() {
    let s = site("wrong-version");
    report(&s, "synth", "2.0.0", PAGE);
    fs::write(
        s.join("static/reports/synth/2.0.0/compliance/README.md"),
        "# Rivet compliance bundle — v1.9.0\n",
    )
    .unwrap();
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    assert_eq!(cell(&o, "synth/2.0.0", 0)["state"], "none");
    let d = fs::read_to_string(s.join("static/reports/synth/2.0.0/report.json")).unwrap();
    assert!(d.contains("report of version 1.9.0"));
}

#[test]
fn a_broken_archive_is_unread_not_empty() {
    let s = site("broken");
    report(&s, "synth", "2.0.0", PAGE);
    let yaml = s.join("static/reports/synth/2.0.0/compliance/artifacts.yaml");
    fs::write(&yaml, "artifacts:\n- id: A\n  type: sw-req\n- id: B\n").unwrap();
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    assert_eq!(cell(&o, "synth/2.0.0", 0)["state"], "none");
    // Readable, but not what the first page says.
    fs::write(&yaml, "artifacts:\n- id: A\n  type: sw-req\n").unwrap();
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    assert_eq!(cell(&o, "synth/2.0.0", 0)["state"], "none");
    // The landing file is gone: the version has no report and no dead link.
    fs::remove_file(s.join("static/reports/synth/2.0.0/compliance/index.html")).unwrap();
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    assert!(o["archive"].as_array().unwrap().is_empty());
}

#[test]
fn errors_are_shown_and_foreign_text_stays_text() {
    let s = site("errors");
    report(&s, "synth", "2.0.0", PAGE);
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    assert_eq!(
        cell(&o, "synth/2.0.0", 0)["sub"][0],
        "report lists 2 errors"
    );
    let d: Value = serde_json::from_str(
        &fs::read_to_string(s.join("static/reports/synth/2.0.0/report.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        d["validation"]["error_list"][0]["text"],
        "bad <img src=x onerror=alert(1)>"
    );
    assert_eq!(d["other"][0]["what"], "odd<b>");
    // Nothing from the archive is in the file Zola reads as markdown.
    let md = fs::read_to_string(s.join("content/reports/synth-2.0.0.md")).unwrap();
    assert!(!md.contains("img") && !md.contains("odd"));
}

#[test]
fn tools_are_matched_by_repository() {
    let s = site("repo");
    report(&s, "sigil", "1.0.0", PAGE);
    let o = run(&s, &[project("sigil", &["1.0.0"])], &Releases::new());
    assert_eq!(o["rows"]["sigil/1.0.0"]["name"], "sigil (wsc)");
    assert_eq!(cell(&o, "sigil/1.0.0", 0)["main"], "7");
    // Two payloads of one release are one row, and a path in a name is none.
    let ids: Vec<&str> = o["layers"]["2"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.iter().filter(|i| i.starts_with("rivet/")).count(), 1);
    assert_eq!(ids.len(), 5);
}

#[test]
fn on_the_release_only_when_the_file_is_there() {
    let s = site("release");
    let o = run(
        &s,
        &[],
        &releases(&[
            ("kiln", "v1.0.0", &["rivet-snapshot-v1.0.0.json"]),
            ("kiln", "v0.9.0", &["other.json"]),
        ]),
    );
    assert_eq!(cell(&o, "kiln/1.0.0", 0)["state"], "release");
    assert_eq!(cell(&o, "kiln/0.9.0", 0)["state"], "none");
}

#[test]
fn branch_coverage_names_its_note_and_needs_every_program() {
    let s = site("witness");
    let dir = s.join("static/reports/loom/3.0.0/mcdc");
    for (name, full, total) in [("a", 1, 4), ("b", 2, 5)] {
        let d = dir.join("verdict-evidence").join(name);
        fs::create_dir_all(&d).unwrap();
        let r = json!({"overall": {"decisions_full_mcdc": full, "decisions_total": total}});
        fs::write(d.join("report.json"), r.to_string()).unwrap();
    }
    fs::write(dir.join("verdict-evidence/suite-index.html"), "x").unwrap();
    let mut p = project("loom", &["3.0.0"]);
    (p.mcdc, p.entry) = (true, "mcdc/verdict-evidence/suite-index.html".into());
    let o = run(&s, std::slice::from_ref(&p), &Releases::new());
    assert_eq!(cell(&o, "loom/3.0.0", 4)["main"], "3 of 9");
    assert_eq!(cell(&o, "loom/3.0.0", 4)["sub"][2], "read the note below");
    fs::write(dir.join("verdict-evidence/b/report.json"), "{\"overall\": ").unwrap();
    let o = run(&s, &[p], &Releases::new());
    assert_eq!(cell(&o, "loom/3.0.0", 4)["main"], "not in a report");
}

#[test]
fn known_problems_never_become_an_all_clear() {
    let s = site("known");
    let o = run(&s, &[], &Releases::new());
    let known = |layer: &str, id: &str| -> Value {
        o["layers"][layer]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap()["known"]
            .clone()
    };
    assert_eq!(known("2", "kiln/1.0.0")["main"], "2 listed");
    assert_eq!(
        known("2", "kiln/1.0.0")["href"],
        "/layers/#problem/pulseengine/3"
    );
    assert_eq!(known("2", "loom/3.0.0")["main"], "none listed");
    assert_eq!(known("1", "kiln/0.9.0")["main"], "not covered yet");
    assert_eq!(known("0", "kiln/0.8.0")["main"], "not covered yet");
}

#[test]
fn products_show_their_newest_release() {
    let s = site("products");
    let r = releases(&[
        ("wohl", "v0.6.0", &[]),
        ("wohl", "v0.7.0", &[]),
        ("relay", "falcon-v1.9.0", &[]),
        ("relay", "falcon-v1.10.0", &[]),
    ]);
    let o = run(&s, &[], &r);
    let ids: Vec<&str> = o["products"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["wohl/0.7.0", "relay/1.10.0"]);
    assert_eq!(o["products"][0]["known"]["href"], "/errata/#wohl-1");
    assert_eq!(o["products"][1]["known"]["main"], "no list");
    // A release list that could not be read is said, not guessed.
    let o = run(&s, &[], &Releases::new());
    assert_eq!(o["unread_products"], json!(["wohl", "relay"]));
    // Pages of the run before are gone; the section's own file is not.
    assert!(!s.join("content/reports/wohl-0.7.0.md").exists());
    assert!(s.join("content/reports/_index.md").exists());
}

#[cfg(unix)]
#[test]
fn readers_do_not_follow_links() {
    use std::os::unix::fs::symlink;
    let s = site("links");
    let elsewhere = s.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("index.html"), PAGE).unwrap();
    // A linked file, and a plain file inside a linked folder.
    fs::create_dir_all(s.join("static/reports/synth/2.0.0/compliance")).unwrap();
    symlink(
        elsewhere.join("index.html"),
        s.join("static/reports/synth/2.0.0/compliance/index.html"),
    )
    .unwrap();
    fs::create_dir_all(s.join("static/reports/synth/1.0.0")).unwrap();
    symlink(&elsewhere, s.join("static/reports/synth/1.0.0/compliance")).unwrap();
    let o = run(
        &s,
        &[project("synth", &["2.0.0", "1.0.0"])],
        &Releases::new(),
    );
    assert_eq!(cell(&o, "synth/2.0.0", 0)["state"], "none");
    assert_eq!(cell(&o, "synth/1.0.0", 0)["state"], "none");
}

#[test]
fn a_refused_archive_is_named_everywhere() {
    let s = site("refused");
    report(&s, "synth", "1.0.0", PAGE);
    let mut p = project("synth", &["1.0.0"]);
    p.unreadable = vec!["2.0.0".parse().unwrap()];
    let o = run(&s, &[p], &Releases::new());
    // Not "older report", and not "not in a report" either.
    assert_eq!(cell(&o, "synth/2.0.0", 0)["main"], "report can't be read");
    assert_eq!(o["archive"][0]["unreadable"], json!(["2.0.0"]));
    let d = fs::read_to_string(s.join("static/reports/synth/2.0.0/report.json")).unwrap();
    assert!(d.contains("can't be read"));
    // A project without a single readable report is still listed.
    let mut p = project("loom", &[]);
    p.unreadable = vec!["3.0.0".parse().unwrap()];
    let o = run(&s, &[p], &Releases::new());
    assert_eq!(o["archive"][0]["name"], "loom");
}
