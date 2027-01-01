//! The pages from a small planted site: what a missing field, a wrong version,
//! a broken archive, a report with errors and HTML in foreign text do to them.

use fetch_reports::pages::{
    Fetched, PageConfig, ReleaseFile, ReleaseFiles, ReleaseInfo, Releases, build, wanted,
};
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
reader = "rivet-snapshot"
[[on_release]]
repo = "o/sigil"
file = "new-{version}.bin"
what = "something new"
column = "proofs"
[[on_release]]
repo = "o/loom"
file = "loom-{tag}.junit.xml"
what = "test results"
column = "tests"
reader = "junit"
[[on_release]]
repo = "o/synth"
file = "synth-{tag}-test-evidence.tar.gz"
what = "test evidence"
column = "tests"
reader = "test-evidence"
[[on_release]]
repo = "o/rivet"
file = "rivet-{version}-html.tar.gz"
what = "requirements and trace"
column = "requirements"
reader = "rivet-html"
"#;

const FAULTS: &str = r#"
[[fault]]
id = "loom#1"
tool = "loom"
from = "2.0.0"
to = "3.0.0"
line = "can be wrong <b>"
detail = "More."
url = "https://example.org/1"
[[fault]]
id = "synth#9"
tool = "synth"
from = "0.1.0"
to = "1.9.9"
line = "x"
url = "https://example.org/9"
[[notice]]
tool = "other"
version = "2.0.0"
url = "https://github.com/pulseengine/other/releases/tag/v2.0.0"
phrase = "can report a bound that is too low"
[[notice]]
tool = "synth"
version = "2.0.0"
url = "https://github.com/pulseengine/synth/releases/tag/v2.0.0"
phrase = "can report a bound that is too low"
[[notice]]
tool = "loom"
version = "3.0.0"
url = "https://github.com/pulseengine/loom/releases/tag/v3.0.0"
phrase = "can produce a program that is wrong"
"#;

fn site(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    for d in ["static/reports", "content/reports", "data"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    fs::write(dir.join("data/known-faults.toml"), FAULTS).unwrap();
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
    run_with(site, fetched, releases, &ReleaseFiles::new())
}

fn run_with(site: &Path, fetched: &[Fetched], releases: &Releases, files: &ReleaseFiles) -> Value {
    let config: PageConfig = toml::from_str(CONFIG).unwrap();
    build(site, &config, fetched, releases, files).unwrap();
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
        &releases(&[("sigil", "v1.0.0", &["new-1.0.0.bin"])]),
    );
    assert_eq!(cell(&o, "sigil/1.0.0", 3)["state"], "release");
    assert_eq!(o["some_not_read"], true);
    let o = run(
        &s,
        &[],
        &releases(&[("sigil", "v1.0.0", &["new-0.9.0.bin"])]),
    );
    assert_eq!(cell(&o, "sigil/1.0.0", 3)["state"], "none");
    assert_eq!(o["some_not_read"], false);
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
    // In neither list: never an all-clear, and it says whose list it was.
    let none = known("2", "rivet/1.0.0");
    assert_eq!(
        (&none["main"], &none["state"]),
        (&json!("nothing listed"), &json!("none"))
    );
    assert_eq!(none["sub"][0], "by the layer");
    assert_eq!(known("1", "kiln/0.9.0")["main"], "nothing listed");
    assert_eq!(known("1", "kiln/0.9.0")["sub"][0], "layer not covered yet");
    assert_eq!(known("0", "kiln/0.8.0")["sub"][0], "layer not covered yet");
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
    assert_eq!(o["products"][1]["known"]["main"], "nothing listed");
    assert_eq!(o["products"][1]["known"]["sub"][0], "not in a layer");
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

fn page_data(s: &Path, id: &str) -> Value {
    let f = s.join(format!("static/reports/{id}/report.json"));
    serde_json::from_str(&fs::read_to_string(f).unwrap()).unwrap()
}

#[test]
fn a_public_fault_is_not_hidden_by_the_layers_list() {
    let s = site("faults");
    let o = run(&s, &[], &Releases::new());
    let known = |layer: &str, id: &str| -> Value {
        let rows = o["layers"][layer].as_array().unwrap();
        rows.iter().find(|r| r["id"] == id).unwrap()["known"].clone()
    };
    let k = known("2", "loom/3.0.0");
    assert_eq!(k["main"], "1 known");
    assert_eq!(k["sub"][0], "not in the layer's list");
    assert_eq!(k["href"], "/reports/loom/3.0.0/#what-can-go-wrong");
    let d = page_data(&s, "loom/3.0.0");
    assert_eq!(d["faults"][0]["id"], "loom#1");
    assert_eq!(d["known"]["main"], "1 known");
    // Counted here and named on the release page: both are said.
    assert_eq!(
        k["also"],
        json!({"main": "named on the release page",
               "href": "https://github.com/pulseengine/loom/releases/tag/v3.0.0"})
    );
    // Only named there: no count of ours.
    let k = known("2", "synth/2.0.0");
    assert_eq!(k["main"], "named on the release page");
    assert_eq!(k["sub"], json!(["not in the layer's list"]));
    assert_eq!(k["state"], "has");
    assert_eq!(
        k["href"],
        "https://github.com/pulseengine/synth/releases/tag/v2.0.0"
    );
    assert_eq!(page_data(&s, "synth/2.0.0")["notice"], k["href"]);
    // Only the versions the source names, and the phrase stays in the list.
    let k = known("1", "synth/1.0.0");
    assert_eq!(k["main"], "1 known");
    assert!(k["also"].is_null());
    assert!(page_data(&s, "synth/1.0.0")["notice"].is_null());
    assert!(!page_data(&s, "synth/2.0.0").to_string().contains("too low"));
    assert!(
        page_data(&s, "synth/2.0.0")["faults"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // A version from before the fault is not affected.
    let path = s.join("data/known-faults.toml");
    fs::write(
        &path,
        FAULTS
            .split("[[notice]]")
            .next()
            .unwrap()
            .replace("2.0.0", "3.0.0")
            .replace("\"3.0.0\"", "\"3.0.1\""),
    )
    .unwrap();
    let o = run(&s, &[], &Releases::new());
    let rows = o["layers"]["2"].as_array().unwrap();
    let k = &rows.iter().find(|r| r["id"] == "loom/3.0.0").unwrap()["known"];
    assert_eq!(k["main"], "nothing listed");
    fs::write(&path, FAULTS).unwrap();
    // An entry in the errata counts for a tool in a layer too.
    let e = s.join("content/errata.md");
    let text = fs::read_to_string(&e).unwrap();
    fs::write(
        &e,
        text.replace("\"wohl\"", "\"rivet\"")
            .replace("0.7.0", "1.0.0"),
    )
    .unwrap();
    let o = run(&s, &[], &Releases::new());
    let rows = o["layers"]["2"].as_array().unwrap();
    let k = &rows.iter().find(|r| r["id"] == "rivet/1.0.0").unwrap()["known"];
    assert_eq!(k["main"], "1 known");
    assert_eq!(page_data(&s, "rivet/1.0.0")["errata"], json!(["WOHL-1"]));
    // Both lists have something: both are said.
    let more = FAULTS
        .split("[[notice]]")
        .next()
        .unwrap()
        .replace("tool = \"loom\"", "tool = \"kiln\"")
        .replace("2.0.0", "0.1.0");
    fs::write(s.join("data/known-faults.toml"), more).unwrap();
    let o = run(&s, &[], &Releases::new());
    let rows = o["layers"]["2"].as_array().unwrap();
    let k = &rows.iter().find(|r| r["id"] == "kiln/1.0.0").unwrap()["known"];
    assert_eq!(k["main"], "2 listed");
    assert_eq!(k["sub"][1], "1 more known");
}

#[test]
fn a_fault_list_that_cannot_be_read_stops_the_build() {
    let s = site("faults-broken");
    let config: PageConfig = toml::from_str(CONFIG).unwrap();
    let go = || build(&s, &config, &[], &Releases::new(), &ReleaseFiles::new());
    for bad in [
        FAULTS.replace("to = \"3.0.0\"", "to = \"three\""),
        FAULTS.replace("from = \"2.0.0\"", "from = \"4.0.0\""),
        FAULTS.replace("https://example.org/1", "see chat"),
        FAULTS.replace("tool = \"loom\"", "tol = \"loom\""),
        // A notice has to link the release page of exactly its version.
        FAULTS.replace("synth/releases/tag/v2.0.0", "synth/releases/tag/v2.0.1"),
        FAULTS.replace("synth/releases/tag/v2.0.0", "synth/releases/tag/v12.0.0"),
        FAULTS.replace("synth/releases/tag/v2.0.0", "loom/releases/tag/v2.0.0"),
        FAULTS.replace("can report a bound that is too low", "wrong"),
    ] {
        fs::write(s.join("data/known-faults.toml"), bad).unwrap();
        assert!(go().is_err());
    }
    fs::remove_file(s.join("data/known-faults.toml")).unwrap();
    assert!(go().is_err());
}

#[test]
fn the_fault_list_of_this_site_is_readable() {
    let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/known-faults.toml");
    let s = site("faults-real");
    fs::copy(real, s.join("data/known-faults.toml")).unwrap();
    run(&s, &[], &Releases::new());
}

#[test]
fn each_linked_page_must_still_hold_its_phrase() {
    use fetch_reports::pages::check_faults;
    let s = site("faults-linked");
    let page = |text: &str| format!("<p>{}</p><p>{text}</p>", "word ".repeat(9000));
    let good = |url: &str| -> Result<String, String> {
        Ok(page(if !url.contains("/loom/") {
            "`x` <em>can</em> report\n a bound that is too low."
        } else {
            "can produce a program that is wrong"
        }))
    };
    assert_eq!(check_faults(&s, &good).unwrap(), 3);
    assert!(check_faults(&s, &|_| Ok(page("can produce a program that is wrong"))).is_err());
    assert!(check_faults(&s, &|_| Err("404".into())).is_err());
    // Nothing to check is no pass.
    let path = s.join("data/known-faults.toml");
    fs::write(path, FAULTS.split("[[notice]]").next().unwrap()).unwrap();
    assert!(check_faults(&s, &good).is_err());
}

// ── files read from a release ───────────────────────────────────────────

/// Puts `bytes` on the planted release and hands it to the build.
fn with_file(s: &Path, repo: &str, tag: &str, file: &str, bytes: &[u8]) -> Value {
    let path = s.join(file);
    fs::write(&path, bytes).unwrap();
    let got = ReleaseFile {
        path,
        listed: true,
        commit: Some("58c9adcaabd2821dc96ca77c2d05e69dc65657f6".into()),
    };
    let files = ReleaseFiles::from([((format!("o/{repo}"), tag.into(), file.into()), Ok(got))]);
    run_with(s, &[], &releases(&[(repo, tag, &[file])]), &files)
}

fn junit(name: &str, attrs: &str, cases: &str) -> String {
    format!(
        "<?xml version='1.0'?>\n<testsuite name=\"{name}\" timestamp=\"2026-12-09T19:58:56Z\" {attrs}>{cases}</testsuite>"
    )
}

const CASES: &str = r#"<testcase name="a->b"/><testcase name="c"><system-out><![CDATA[1 > 0 <testcase/>]]></system-out></testcase>
<testcase name="d"><failure message="x > y">no</failure></testcase><testcase name="e"><error/></testcase>
<testcase name="f"><skipped/></testcase><testcase name="g" status="notrun"/>"#;

#[test]
fn passed_failed_skipped_and_not_run_are_kept_apart() {
    let s = site("junit");
    let go = |xml: &str| {
        with_file(
            &s,
            "loom",
            "v3.0.0",
            "loom-v3.0.0.junit.xml",
            xml.as_bytes(),
        )
    };
    let o = go(&junit(
        "loom-v3.0.0",
        "tests=\"6\" failures=\"1\" errors=\"1\" skipped=\"1\"",
        CASES,
    ));
    let c = cell(&o, "loom/3.0.0", 2);
    assert_eq!(c["main"], "2 test cases failed");
    assert_eq!(
        c["sub"],
        json!([
            "2 passed",
            "1 skipped",
            "1 not run",
            "in the file of this release"
        ])
    );
    let t = &page_data(&s, "loom/3.0.0")["tests"];
    assert_eq!(
        t,
        &json!({"passed": 2, "failed": 2, "skipped": 1, "not_run": 1, "date": "2026-12-09"})
    );
    let o = go(&junit(
        "loom-v3.0.0",
        "tests=\"1\" failures=\"0\" skipped=\"0\"",
        "<testcase name='x' />",
    ));
    assert_eq!(cell(&o, "loom/3.0.0", 2)["main"], "1 test case passed");
    assert_eq!(
        cell(&o, "loom/3.0.0", 2)["sub"],
        json!(["0 failed", "in the file of this release"])
    );
    // A case that says both failed and skipped has failed.
    let o = go(&junit(
        "loom-v3.0.0",
        "tests=\"1\" failures=\"1\" skipped=\"0\"",
        "<testcase name='x'><failure/><skipped/></testcase>",
    ));
    assert_eq!(cell(&o, "loom/3.0.0", 2)["main"], "1 test case failed");
}

#[test]
fn a_run_without_tests_is_not_a_pass() {
    let s = site("junit-empty");
    let go = |xml: &str| {
        with_file(
            &s,
            "loom",
            "v3.0.0",
            "loom-v3.0.0.junit.xml",
            xml.as_bytes(),
        )
    };
    for (attrs, cases) in [
        ("tests=\"0\" failures=\"0\"", ""),
        (
            "tests=\"1\" skipped=\"1\"",
            "<testcase name='x'><skipped/></testcase>",
        ),
    ] {
        let o = go(&junit("loom-v3.0.0", attrs, cases));
        let c = cell(&o, "loom/3.0.0", 2);
        assert_eq!(
            (&c["state"], &c["main"]),
            (&json!("none"), &json!("no test ran"))
        );
    }
}

#[test]
fn test_results_that_do_not_fit_are_not_used() {
    let s = site("junit-bad");
    let one = "<testcase name='x'/>";
    for (why, xml) in [
        ("another version", junit("loom-v2.9.0", "tests=\"1\"", one)),
        ("no version", junit("loom", "tests=\"1\"", one)),
        (
            "fewer than it says",
            junit("loom-v3.0.0", "tests=\"2\"", one),
        ),
        (
            "a failure it does not list",
            junit("loom-v3.0.0", "tests=\"1\" failures=\"1\"", one),
        ),
        ("no total", junit("loom-v3.0.0", "", one)),
        (
            "a word this reader doesn't know",
            junit("loom-v3.0.0", "tests=\"1\"", "<testcase><odd/></testcase>"),
        ),
        (
            "cut off",
            junit("loom-v3.0.0", "tests=\"1\"", one).replace("</testsuite>", ""),
        ),
        ("not XML", "hello".into()),
    ] {
        let o = with_file(
            &s,
            "loom",
            "v3.0.0",
            "loom-v3.0.0.junit.xml",
            xml.as_bytes(),
        );
        assert_eq!(
            cell(&o, "loom/3.0.0", 2)["main"],
            "report can't be read",
            "{why}"
        );
        let d = page_data(&s, "loom/3.0.0");
        assert!(d["tests"].is_null(), "{why}");
        assert!(
            d["unread"][0].as_str().unwrap().contains("junit.xml"),
            "{why}"
        );
    }
}

fn tar_gz(files: &[(&str, &str)]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    for (name, text) in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(text.len() as u64);
        h.set_mode(0o644);
        h.set_entry_type(tar::EntryType::Regular);
        tar.append_data(&mut h, name, text.as_bytes()).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

#[test]
fn test_evidence_counts_only_for_the_tag_it_names() {
    let s = site("evidence");
    let xml = "<testsuites tests=\"2\" failures=\"0\" timestamp=\"2026-12-23T10:06:10Z\"><testsuite name=\"q\" tests=\"2\"><testcase name=\"a\"/><testcase name=\"b\"/></testsuite></testsuites>";
    let go = |files: &[(&str, &str)]| {
        let o = with_file(
            &s,
            "synth",
            "v2.0.0",
            "synth-v2.0.0-test-evidence.tar.gz",
            &tar_gz(files),
        );
        cell(&o, "synth/2.0.0", 2)["main"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let junit = ("test-evidence/test-results/junit.xml", xml);
    let meta = |t| ("test-evidence/metadata.json", t);
    assert_eq!(
        go(&[meta("{\"tag\": \"v2.0.0\"}"), junit]),
        "2 test cases passed"
    );
    assert_eq!(
        go(&[meta("{\"tag\": \"v1.9.0\"}"), junit]),
        "report can't be read"
    );
    assert_eq!(go(&[junit]), "report can't be read");
    assert_eq!(go(&[meta("{\"tag\": \"v2.0.0\"}")]), "report can't be read");
}

fn snapshot() -> Value {
    json!({"schema_version": 2, "git_commit": "58c9adc", "git_dirty": true,
        "stats": {"total": 9, "by_type": {"requirement": 5, "verification": 4}},
        "coverage": {"overall": 57.596, "rules": [{"covered": 400, "total": 800}, {"covered": 89, "total": 49}]},
        "diagnostics": {"errors": 1, "warnings": 1, "infos": 1, "items": [
            {"severity": "error", "artifact_id": "A", "rule": "r", "message": "bad <b>"},
            {"severity": "warning", "artifact_id": "B", "rule": "r", "message": "m"},
            {"severity": "info", "artifact_id": "C", "rule": "r", "message": "m"}]}})
}

#[test]
fn a_snapshot_fills_the_row_of_its_commit() {
    let s = site("snapshot");
    let go = |v: &Value| {
        let o = with_file(
            &s,
            "kiln",
            "v1.0.0",
            "rivet-snapshot-v1.0.0.json",
            v.to_string().as_bytes(),
        );
        (
            cell(&o, "kiln/1.0.0", 0).clone(),
            page_data(&s, "kiln/1.0.0"),
        )
    };
    let mut good = snapshot();
    good["coverage"]["rules"] =
        json!([{"covered": 400, "total": 800}, {"covered": 89, "total": 89}]);
    good["coverage"]["overall"] = json!(55.005);
    let (c, d) = go(&good);
    assert_eq!(c["main"], "5");
    assert_eq!(c["sub"], json!(["trace 55.0%", "report lists 1 error"]));
    assert_eq!(d["tested"][0]["n"], 4);
    assert_eq!(d["validation"]["error_list"][0]["text"], "bad <b>");
    assert!(d["tests"].is_null());
    // A rule with more covered than there are, or a sum that isn't the total
    // the file gives: no trace, and the page says so.
    let (c, d) = go(&snapshot());
    assert_eq!(c["sub"], json!(["report lists 1 error"]));
    assert!(d["trace"].is_null() && !d["unread"].as_array().unwrap().is_empty());
    let mut v = good.clone();
    v["coverage"]["overall"] = json!(70.0);
    assert!(go(&v).1["trace"].is_null());
    // Counts that contradict each other.
    let mut v = good.clone();
    v["stats"]["total"] = json!(10);
    assert_eq!(go(&v).0["main"], "report can't be read");
    let mut v = good.clone();
    v["diagnostics"]["errors"] = json!(0);
    let (c, d) = go(&v);
    assert!(d["validation"].is_null() && c["sub"] == json!(["trace 55.0%"]));
    // Another commit, no commit, an unknown format, half a file.
    for (k, x) in [
        ("git_commit", json!("1111111")),
        ("git_commit", json!("58")),
        ("schema_version", json!(3)),
    ] {
        let mut v = good.clone();
        v[k] = x;
        assert_eq!(go(&v).0["main"], "report can't be read", "{k}");
    }
    let o = with_file(
        &s,
        "kiln",
        "v1.0.0",
        "rivet-snapshot-v1.0.0.json",
        b"{\"stats\": ",
    );
    assert_eq!(cell(&o, "kiln/1.0.0", 0)["main"], "report can't be read");
}

#[test]
fn a_rivet_report_is_read_from_the_archive_on_the_release() {
    let s = site("html");
    let go = |files: &[(&str, &str)]| {
        let o = with_file(
            &s,
            "rivet",
            "v1.0.0",
            "rivet-1.0.0-html.tar.gz",
            &tar_gz(files),
        );
        cell(&o, "rivet/1.0.0", 0).clone()
    };
    assert_eq!(go(&[("./index.html", PAGE)])["main"], "7");
    let note = page_data(&s, "rivet/1.0.0")["note"].clone();
    assert!(note.as_str().unwrap().contains("names no version"));
    assert_eq!(
        go(&[("./other.html", PAGE)])["main"],
        "report can't be read"
    );
    assert_eq!(
        go(&[("./index.html", "<p>x</p>")])["main"],
        "not in a report"
    );
}

#[test]
fn a_file_that_could_not_be_fetched_is_said() {
    let s = site("unfetched");
    let f = "rivet-snapshot-v1.0.0.json";
    let files = ReleaseFiles::from([(
        ("o/kiln".into(), "v1.0.0".into(), f.into()),
        Err("its checksum is not the one the release gives".into()),
    )]);
    let o = run_with(&s, &[], &releases(&[("kiln", "v1.0.0", &[f])]), &files);
    assert_eq!(cell(&o, "kiln/1.0.0", 0)["main"], "report can't be read");
    assert_eq!(cell(&o, "kiln/1.0.0", 2)["main"], "not in a report");
    assert!(
        page_data(&s, "kiln/1.0.0")["unread"][0]
            .as_str()
            .unwrap()
            .contains("checksum")
    );
}

#[test]
fn a_recorded_run_without_a_version_is_not_this_versions_result() {
    let s = site("old-run");
    let card = "<h3>Test Results</h3><b>100%</b><p>1 runs</p><p>10 passed</p><p>0 failed</p>View all test runs";
    report(&s, "synth", "2.0.0", &format!("{PAGE}{card}"));
    let r = s.join("static/reports/synth/2.0.0/compliance/results");
    fs::create_dir_all(&r).unwrap();
    fs::write(r.join("index.html"), "<table><tr><th>Run ID</th><th>Timestamp</th></tr><tr><td>run-001</td><td>2026-03-08T00:00:00Z</td></tr></table>").unwrap();
    let o = run(&s, &[project("synth", &["2.0.0"])], &Releases::new());
    let c = cell(&o, "synth/2.0.0", 2);
    assert_eq!(
        (&c["state"], &c["main"]),
        (&json!("none"), &json!("not in a report"))
    );
    assert_eq!(c["sub"][0], "1 run, version not named");
    let d = page_data(&s, "synth/2.0.0");
    assert_eq!(
        d["recorded"],
        json!({"runs": 1, "passed": 10, "failed": 0, "newest": "2026-03-08"})
    );
}

#[test]
fn only_files_of_versions_that_are_shown_are_wanted() {
    let s = site("wanted");
    let config: PageConfig = toml::from_str(CONFIG).unwrap();
    let r = releases(&[
        (
            "kiln",
            "v1.0.0",
            &["rivet-snapshot-v1.0.0.json", "SHA256SUMS.txt"],
        ),
        ("kiln", "v0.1.0", &["rivet-snapshot-v0.1.0.json"]),
        ("kiln", "v0.9.0", &["other.json"]),
        ("sigil", "v1.0.0", &["new-1.0.0.bin"]),
    ]);
    let w = wanted(&s, &config, &r).unwrap();
    let names: Vec<&str> = w.iter().map(|w| w.file.as_str()).collect();
    assert_eq!(names, ["rivet-snapshot-v1.0.0.json"]);
    assert_eq!(w[0].sums, ["SHA256SUMS.txt"]);
    assert!(w[0].needs_commit);
    // The build file and the parts lists, never a statement on weaknesses.
    let r = releases(&[(
        "kiln",
        "v1.0.0",
        &[
            "a.vex.cdx.json",
            "b.cdx.json",
            "b.cdx.json.sig",
            "build-env.txt",
            "sbom.json",
        ],
    )]);
    let w = wanted(&s, &config, &r).unwrap();
    let names: Vec<&str> = w.iter().map(|w| w.file.as_str()).collect();
    assert_eq!(names, ["b.cdx.json", "build-env.txt", "sbom.json"]);
    assert!(!w[1].needs_commit);
}

// ── build tools and packages ────────────────────────────────────────────

fn build_file(s: &Path, text: &str) -> Value {
    with_file(s, "loom", "v3.0.0", "build-env.txt", text.as_bytes());
    page_data(s, "loom/3.0.0")["build"].clone()
}

#[test]
fn build_tools_are_named_with_their_version_only() {
    let s = site("build");
    let b = build_file(
        &s,
        "tag: v3.0.0\ncommit: abc\nworkflow: Release\nworkflow_ref: o/loom/x@refs/tags/v3.0.0\n\
         runner: Linux 7.0.0-1020-azure x86_64\nrustc: rustc 1.100.1 (20ddd0171 2026-11-25)\n\
         cosign:   ______   ______        _______. __\nrivet: rivet 0.38.0 (a9 master) [1 untracked]\n\
         bazel: 8.5.1\n",
    );
    assert_eq!(
        b,
        json!({"os": "Linux", "processor": "x86_64", "unread": 0, "tools": [
            {"name": "rustc", "version": "1.100.1"},
            {"name": "cosign", "version": null},
            {"name": "rivet", "version": "0.38.0"},
            {"name": "bazel", "version": "8.5.1"}]})
    );
    for (line, v) in [
        ("cosign: v2.4.1", "2.4.1"),
        ("cosign: GitVersion:    v2.4.1", "2.4.1"),
        ("cosign: v2.4.1 (installer, pinned below)", "2.4.1"),
    ] {
        assert_eq!(build_file(&s, line)["tools"][0]["version"], v);
    }
    assert_eq!(build_file(&s, "runner: Linux (X64)")["processor"], "x86_64");
}

#[test]
fn nothing_about_the_build_machine_is_shown() {
    let s = site("build-machine");
    for line in [
        "runner: box7 Linux 7.0.0 x86_64",
        "runner: Linux box7 7.0.0-box7 x86_64 box7",
        "runner-name: box7",
        "host: 10.1.2.3",
        "host: box7 1.2.3",
        "box7",
        "tool: 1.2.3 on box7",
        "<b>box7</b>: 1.2.3",
    ] {
        let b = build_file(&s, &format!("cargo: 1.0.0\n{line}")).to_string();
        assert!(!b.contains("box7") && !b.contains("10.1"), "{b}");
        let counted = if line.starts_with("runner: ") { 0 } else { 1 };
        assert!(b.contains(&format!("\"unread\":{counted}")), "{line}: {b}");
    }
}

#[test]
fn a_build_file_that_does_not_fit_is_not_used() {
    let s = site("build-bad");
    assert_eq!(
        build_file(&s, "tag: v2.0.0\nrustc: rustc 1.100.1")["error"],
        "it does not name this version"
    );
    assert_eq!(build_file(&s, "\n")["error"], "it is empty");
    assert!(
        page_data(&s, "loom/3.0.0")["read"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // One that could not be fetched is said too; none at all is null.
    let key = ("o/loom".into(), "v3.0.0".into(), "build-env.txt".into());
    let files = ReleaseFiles::from([(key, Err("its checksum is not the one".into()))]);
    let r = releases(&[("loom", "v3.0.0", &["build-env.txt"])]);
    run_with(&s, &[], &r, &files);
    let b = &page_data(&s, "loom/3.0.0")["build"];
    assert_eq!(b["error"], "its checksum is not the one");
    run(&s, &[], &releases(&[("loom", "v3.0.0", &[])]));
    let d = page_data(&s, "loom/3.0.0");
    assert!(d["build"].is_null() && d["packages"].as_array().unwrap().is_empty());
}

#[test]
fn outside_packages_are_counted_without_the_projects_own() {
    let s = site("packages");
    let go = |text: &str| {
        with_file(&s, "loom", "v3.0.0", "loom.cdx.json", text.as_bytes());
        page_data(&s, "loom/3.0.0")["packages"][0].clone()
    };
    let list = |parts: &str| format!(r#"{{"bomFormat": "CycloneDX", "components": [{parts}]}}"#);
    let a = r#"{"purl": "pkg:cargo/a@1.0.0"}"#;
    let own = r#"{"purl": "pkg:cargo/own@1.0.0?download_url=file://../own"}"#;
    let p = go(&list(&format!(
        "{a}, {own}, {a}, {}",
        a.replace("1.0.0", "2.0.0")
    )));
    assert_eq!(p["outside"], 2);
    assert_eq!(
        p["url"],
        "https://github.com/o/loom/releases/download/v3.0.0/loom.cdx.json"
    );
    assert_eq!(go(&list(own))["outside"], 0);
    for bad in [
        "{",
        r#"{"bomFormat": "CycloneDX"}"#,
        &list(a).replace("CycloneDX", "other"),
        &list(r#"{"name": "a"}"#),
        &list(r#"{"purl": "pkg:cargo/a@1.0.0", "components": []}"#),
    ] {
        let p = go(bad);
        assert!(p["outside"].is_null() && p["error"].is_string(), "{bad}");
    }
}

/// The page's data for a release with these files: (name, content, listed).
fn with_files(s: &Path, list: &[(&str, &str, bool)]) -> Value {
    let files = list.iter().map(|(name, text, listed)| {
        let path = s.join(name);
        fs::write(&path, text).unwrap();
        let got = ReleaseFile {
            path,
            listed: *listed,
            commit: None,
        };
        let key = ("o/loom".into(), "v3.0.0".into(), name.to_string());
        (key, Ok(got))
    });
    let names: Vec<&str> = list.iter().map(|f| f.0).collect();
    let r = releases(&[("loom", "v3.0.0", &names)]);
    run_with(s, &[], &r, &files.collect());
    page_data(s, "loom/3.0.0")
}

const TOOLS: &str = "rustc: rustc 1.100.1";
const ONE: &str = r#"{"bomFormat": "CycloneDX", "components": [{"purl": "pkg:cargo/a@1.0.0"}]}"#;

#[test]
fn a_build_file_without_a_checksum_is_said() {
    let s = site("unlisted-build");
    let d = with_files(&s, &[("build-env.txt", TOOLS, false)]);
    assert_eq!(
        d["unlisted"],
        "This file is not in the checksums of its release, so a later change to it would not be noticed here."
    );
}

#[test]
fn parts_lists_without_a_checksum_are_said_once() {
    let s = site("unlisted-parts");
    let (a, b) = ("a.cdx.json", "b.cdx.json");
    let said = |list: &[(&str, &str, bool)]| with_files(&s, list)["unlisted"].clone();
    assert_eq!(
        said(&[(a, ONE, false), (b, ONE, false)]),
        "These files are not in the checksums of their release, so a later change to them would not be noticed here."
    );
    let one = said(&[("build-env.txt", TOOLS, true), (a, ONE, false)]);
    assert!(one.as_str().unwrap().starts_with("a.cdx.json is not in"));
    let two = said(&[
        ("build-env.txt", TOOLS, true),
        (a, ONE, false),
        (b, ONE, false),
    ]);
    assert!(two.as_str().unwrap().starts_with("2 of these 3 files are"));
}

#[test]
fn files_with_an_equal_checksum_get_no_remark() {
    let s = site("listed");
    let d = with_files(
        &s,
        &[("build-env.txt", TOOLS, true), ("a.cdx.json", ONE, true)],
    );
    assert!(d["unlisted"].is_null());
    // A file that wasn't used gets none either: nothing of it is shown.
    let d = with_files(&s, &[("build-env.txt", "", false)]);
    assert!(d["build"]["error"].is_string() && d["unlisted"].is_null());
}

#[test]
fn outside_is_explained_only_next_to_a_number() {
    let s = site("outside-word");
    let none = r#"{"bomFormat": "CycloneDX", "components": []}"#;
    let go = |text: &str| with_files(&s, &[("a.cdx.json", text, true)])["names_outside"].clone();
    assert_eq!(go(ONE), true);
    assert_eq!(go(none), false);
    assert_eq!(go("{"), false);
}
