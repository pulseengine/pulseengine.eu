// rivet: verifies REQ-CLAIM-CHECK-RUST

//! Equivalence gate: claim-check.py (the reference, while it exists) and this
//! crate run on the same inputs and must agree.
//!
//! CLI cases (stdout, stderr and exit code): `--self-test`, the real
//! claims.yaml from four working directories and argument spellings, and a
//! fixture corpus with every evidence kind in its holding and failing forms,
//! every failure message, the crash paths (missing keys, wrong types, bad
//! patterns, unreadable YAML) and text quirks (CRLF, invalid UTF-8, a BOM,
//! hidden files, recursive and literal globs).
//!
//! Library cases: claims.yaml as PyYAML and rivet-yaml read it (the same JSON);
//! `_count` for every count predicate in the real claims.yaml; every distinct
//! real pattern, plus hand-written edge patterns, through `re.findall` and
//! `re.search` on an edge-text corpus with and without re.M; and seeded random
//! patterns and texts.
//!
//! One normalisation, counted: where Python dies with a traceback, the port
//! must exit 1 with the same stdout and an "internal error" line; the wording
//! of the two stderr texts differs. Every other stderr line is compared as is.
//!
//! Negative controls: three planted mutants of the Python script (a rule, the
//! output format, a regex flag) must each make cases differ, and a claims.yaml
//! perturbed on the Rust side only must be noticed.
//!
//! The reference needs python3 with PyYAML. Without it the test FAILS rather
//! than skips: CLAIM_CHECK_PYTHON names another interpreter, and
//! CLAIM_CHECK_REFERENCE another copy of the script (to watch a mutant fail).

use claim_check::check::Ctx;
use claim_check::cli::from_yaml_text;
use claim_check::pypath::PPath;
use claim_check::pyre;
use claim_check::pyval::{json_dumps, V};
use claim_check::selftest::Scratch;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repo root")
}

fn script() -> PathBuf {
    match std::env::var("CLAIM_CHECK_REFERENCE") {
        Ok(p) => PathBuf::from(p),
        Err(_) => root().join("claude-tooling/plugins/pulseengine-claude/skills/claim-verification/claim-check.py"),
    }
}

fn require_python(py: &str) -> String {
    let ok = Command::new(py).args(["-c", "import yaml"]).output().map(|o| o.status.success()).unwrap_or(false);
    assert!(ok, "the reference needs {} with PyYAML (set CLAIM_CHECK_PYTHON); refusing to pass without it", py);
    py.to_string()
}

fn python() -> String {
    require_python(&std::env::var("CLAIM_CHECK_PYTHON").unwrap_or_else(|_| "python3".into()))
}

fn fingerprint() -> String {
    // FNV-1a over the sources this test binary was built from: the build that
    // was compared is the build that was checked in.
    let srcs = [
        include_str!("../src/check.rs"),
        include_str!("../src/cli.rs"),
        include_str!("../src/lib.rs"),
        include_str!("../src/main.rs"),
        include_str!("../src/pyglob.rs"),
        include_str!("../src/pypath.rs"),
        include_str!("../src/pyre.rs"),
        include_str!("../src/pyval.rs"),
        include_str!("../src/selftest.rs"),
    ];
    let mut h: u64 = 0xcbf29ce484222325;
    for s in srcs {
        for b in s.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{:016x}", h)
}

struct Run {
    stdout: String,
    stderr: String,
    code: i32,
}

fn exec(cmd: &str, pre: &[String], args: &[String], cwd: &Path) -> Run {
    let o = Command::new(cmd).args(pre).args(args).current_dir(cwd).output().expect("spawn");
    Run {
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        code: o.status.code().unwrap_or(-1),
    }
}

// ── CLI cases ───────────────────────────────────────────────────────────────

struct Case {
    name: String,
    /// Files to write into a fresh directory; None runs in `cwd` as given.
    files: Option<Vec<(String, Vec<u8>)>>,
    args: Vec<String>,
    /// Relative to the fresh directory (or the repo root when files is None).
    cwd: String,
}

fn fx(name: &str, files: &[(&str, &[u8])], claims: &str) -> Case {
    let mut f: Vec<(String, Vec<u8>)> = files.iter().map(|(p, b)| (p.to_string(), b.to_vec())).collect();
    f.push(("claims.yaml".into(), claims.as_bytes().to_vec()));
    Case { name: name.into(), files: Some(f), args: vec!["claims.yaml".into()], cwd: ".".into() }
}

fn real(name: &str, args: &[&str], cwd: &str) -> Case {
    Case { name: name.into(), files: None, args: args.iter().map(|s| s.to_string()).collect(), cwd: cwd.into() }
}

const README: &[u8] = b"# Demo\nTranslation-validated optimizer\n## Skills\n- `alpha`\n- `beta`\n## Other\n- `gamma`\nWe ship 2 custom skills.\n";

fn base() -> Vec<(&'static str, &'static [u8])> {
    vec![
        ("README.md", README),
        ("skills/alpha/SKILL.md", b"alpha"),
        ("skills/beta/SKILL.md", b"beta"),
        ("src/a.rs", b"#[verifier::external_body]\nfn a() {}\n#[verifier::external_body]\nfn b() {}\n"),
        ("src/deep/b.rs", b"#[verifier::external_body]\n"),
        ("src/.hidden/c.rs", b"#[verifier::external_body]\n"),
        (".hidden/d.rs", b"#[verifier::external_body]\n"),
        ("proofs/x.v", b"Admitted.\nQed.\nAdmitted.\n"),
        ("Cargo.toml", b"[package]\nversion = \"3.2.4\"\n"),
    ]
}

/// One claim around one evidence item.
fn ev(e: &str) -> String {
    format!("claims:\n  - id: C\n    doc: README.md\n    evidence:\n      - {}\n", e)
}

fn fixture_cases() -> Vec<Case> {
    let b = base();
    let mut v = vec![];
    let mut add = |name: &str, claims: String| v.push(fx(name, &b, &claims));

    // text and verbatim
    add("text holds", "claims:\n  - id: T\n    doc: README.md\n    text: \"Translation-validated optimizer\"\n".into());
    add("text missing", "claims:\n  - id: T\n    doc: README.md\n    text: \"Formally verified\"\n".into());
    add("doc not found", "claims:\n  - id: T\n    doc: NOPE.md\n    text: x\n".into());
    add("doc is a directory (crash)", "claims:\n  - id: T\n    doc: skills\n".into());
    add("doc path with ./ and //", "claims:\n  - id: T\n    doc: ./skills//alpha/SKILL.md\n    text: alpha\n".into());
    add("text 0 is falsy, skipped", "claims:\n  - id: T\n    doc: README.md\n    text: 0\n".into());
    add("text int (crash)", "claims:\n  - id: T\n    doc: README.md\n    text: 5\n".into());
    add("text with a newline (block scalar)", "claims:\n  - id: T\n    doc: README.md\n    text: |\n      Translation-validated optimizer\n".into());
    add("verbatim defaults to text", "claims:\n  - id: T\n    doc: README.md\n    text: \"Demo\"\n    evidence:\n      - kind: verbatim\n".into());
    add("verbatim own text absent", ev("{kind: verbatim, text: \"not here\"}"));
    add("verbatim own text present", ev("{kind: verbatim, text: \"custom skills\"}"));
    add("verbatim text null", ev("{kind: verbatim, text: null}"));
    // file-exists
    add("file-exists holds", ev("{kind: file-exists, path: proofs/x.v}"));
    add("file-exists missing", ev("{kind: file-exists, path: proofs/y.v}"));
    add("file-exists on a directory", ev("{kind: file-exists, path: proofs}"));
    add("file-exists path missing (crash)", ev("{kind: file-exists}"));
    // count-max
    add("count-max holds", ev("{kind: count-max, pattern: '#\\[verifier::external_body\\]', glob: ['src/**/*.rs'], max: 3}"));
    add("count-max over", ev("{kind: count-max, pattern: '#\\[verifier::external_body\\]', glob: ['src/**/*.rs'], max: 2}"));
    add("count-max matched no files", ev("{kind: count-max, pattern: 'x', glob: ['nope/**/*.rs'], max: 0}"));
    add("count-max glob as a string", ev("{kind: count-max, pattern: 'external_body', glob: 'src/*.rs', max: 1}"));
    add("count-max same glob twice counts twice", ev("{kind: count-max, pattern: 'external_body', glob: ['src/a.rs', 'src/a.rs'], max: 3}"));
    add("count-max empty glob list", ev("{kind: count-max, pattern: 'x', glob: [], max: 0}"));
    add("count-max hidden dirs skipped by **", ev("{kind: count-max, pattern: 'external_body', glob: ['**/*.rs'], max: 0}"));
    add("count-max explicit hidden glob", ev("{kind: count-max, pattern: 'external_body', glob: ['.hidden/*.rs', 'src/.hidden/*'], max: 0}"));
    add("count-max ** at the end", ev("{kind: count-max, pattern: 'external_body', glob: ['src/**'], max: 0}"));
    add("count-max ? and [ab] wildcards", ev("{kind: count-max, pattern: 'external_body', glob: ['src/?.rs', 'src/[ab].rs', 'src/[!a].rs'], max: 0}"));
    add("count-max max float", ev("{kind: count-max, pattern: 'Admitted', glob: ['proofs/*.v'], max: 1.5}"));
    add("count-max max bool", ev("{kind: count-max, pattern: 'Admitted', glob: ['proofs/*.v'], max: true}"));
    add("count-max max string (crash)", ev("{kind: count-max, pattern: 'Admitted', glob: ['proofs/*.v'], max: '9'}"));
    add("count-max max missing (crash)", ev("{kind: count-max, pattern: 'Admitted', glob: ['proofs/*.v']}"));
    add("count-max max missing, no files", ev("{kind: count-max, pattern: 'Admitted', glob: ['none/*.v']}"));
    add("count-max glob null (crash)", ev("{kind: count-max, pattern: 'x', glob: null, max: 0}"));
    add("count-max glob a mapping", ev("{kind: count-max, pattern: 'x', glob: {'src/a.rs': 1}, max: 0}"));
    add("count-max absolute glob", ev("{kind: count-max, pattern: 'x', glob: ['/nonexistent-claim-check-dir/*.rs'], max: 0}"));
    add("count-max invalid pattern (crash)", ev("{kind: count-max, pattern: '(unclosed', glob: ['src/*.rs'], max: 0}"));
    add("count-max pattern int (crash)", ev("{kind: count-max, pattern: 7, glob: ['src/*.rs'], max: 0}"));
    // count-min
    add("count-min holds", ev("{kind: count-min, pattern: 'version = \"3\\.2\\.4\"', glob: ['Cargo.toml'], min: 1}"));
    add("count-min absent", ev("{kind: count-min, pattern: 'version = \"3\\.2\\.5\"', glob: ['Cargo.toml'], min: 1}"));
    add("count-min no files", ev("{kind: count-min, pattern: 'x', glob: ['Nope.toml'], min: 1}"));
    add("count-min min 0 with zero matches", ev("{kind: count-min, pattern: 'zzz', glob: ['Cargo.toml'], min: 0}"));
    // no-new
    add("no-new holds", ev("{kind: no-new, pattern: '\\bAdmitted\\b', glob: ['proofs/**/*.v'], recorded: 2}"));
    add("no-new over", ev("{kind: no-new, pattern: '\\bAdmitted\\b', glob: ['proofs/**/*.v'], recorded: 1}"));
    add("no-new default recorded 0", ev("{kind: no-new, pattern: 'Admitted', glob: ['proofs/*.v']}"));
    add("no-new recorded null (crash)", ev("{kind: no-new, pattern: 'Admitted', glob: ['proofs/*.v'], recorded: null}"));
    add("no-new no files", ev("{kind: no-new, pattern: 'Admitted', glob: ['proofs/*.x']}"));
    // set-equal
    let disk = "{glob: 'skills/*/SKILL.md', name: 'skills/([^/]+)/'}";
    let table = "{file: README.md, pattern: '^- `([a-z]+)`', after: '## Skills', before: '## '}";
    let se = |left: &str, right: &str, extra: &str| ev(&format!("{{kind: set-equal, left: {}, right: {}{}}}", left, right, extra));
    add("set-equal holds", se(disk, table, ""));
    add("set-equal without section bounds", se(disk, "{file: README.md, pattern: '^- `([a-z]+)`'}", ""));
    add("set-equal waive printed", se(disk, "{file: README.md, pattern: '^- `([a-z]+)`'}", ", waive: [gamma, zeta]"));
    add("set-equal waive as a string", se(disk, table, ", waive: ab"));
    add("set-equal waive ints sorted", se(disk, table, ", waive: [3, 1, 2]"));
    add("set-equal waive mixed (crash)", se(disk, table, ", waive: [1, a]"));
    add("set-equal waive null (crash)", se(disk, table, ", waive: null"));
    add("set-equal side file missing", se(disk, "{file: NOPE.md, pattern: x}", ""));
    add("set-equal section start missing", se(disk, "{file: README.md, pattern: x, after: '## Nope'}", ""));
    add("set-equal section end missing keeps the rest", se(disk, "{file: README.md, pattern: '^- `([a-z]+)`', after: '## Skills', before: '## Nope'}", ""));
    add("set-equal side needs glob or file", se(disk, "{}", ""));
    add("set-equal side a plain string", se(disk, "'x'", ""));
    add("set-equal side a string containing glob (crash)", se(disk, "'myglob'", ""));
    add("set-equal side a list", se(disk, "[a, b]", ""));
    add("set-equal side null (crash)", se(disk, "null", ""));
    add("set-equal both sides empty", se("{glob: 'nope/*'}", "{file: README.md, pattern: 'zzz(q)'}", ""));
    add("set-equal default name regex", se("{glob: 'skills/*/SKILL.md'}", "{file: README.md, pattern: '(SKILL)'}", ""));
    add("set-equal name without a group (crash)", se("{glob: 'skills/*/SKILL.md', name: 'skills'}", table, ""));
    add("set-equal name group not taking part (crash on join)", se("{glob: 'skills/*/SKILL.md', name: '(x)?skills'}", table, ""));
    add("set-equal two groups, tuples differ (crash on join)", se(disk, "{file: README.md, pattern: '^- `([a-z])([a-z]+)`'}", ""));
    add("set-equal no group in the file pattern", se("{glob: 'skills/*/SKILL.md', name: '(alpha|beta)'}", "{file: README.md, pattern: 'alpha|beta'}", ""));
    add("set-equal phantom in the doc", se(disk, "{file: README.md, pattern: '^- `([a-z]+)`', after: '## Skills'}", ""));
    add("set-equal glob list (crash)", se("{glob: ['skills/*']}", table, ""));
    add("set-equal file pattern missing (crash)", se(disk, "{file: README.md}", ""));
    add("set-equal after not a string (crash)", se(disk, "{file: README.md, pattern: x, after: 5}", ""));
    // count-equals
    let ce = |number: &str, set: &str| ev(&format!("{{kind: count-equals, number: {}, set: {}}}", number, set));
    add("count-equals holds", ce("{file: README.md, pattern: 'ship (\\d+) custom'}", disk));
    add("count-equals mismatch", ce("{file: README.md, pattern: 'ship (\\d+) custom'}", "{glob: 'skills/alpha/SKILL.md'}"));
    add("count-equals number missing", ce("{file: README.md, pattern: 'ships (\\d+) custom'}", disk));
    add("count-equals number file missing", ce("{file: NOPE.md, pattern: '(\\d+)'}", disk));
    add("count-equals empty set", ce("{file: README.md, pattern: 'ship (\\d+) custom'}", "{glob: 'nope/*'}"));
    add("count-equals empty set and no pattern on a missing file", ce("{file: NOPE.md}", "{glob: 'nope/*'}"));
    add("count-equals no pattern on an existing file (crash)", ce("{file: README.md}", disk));
    add("count-equals no group (crash)", ce("{file: README.md, pattern: 'ship \\d+'}", disk));
    add("count-equals group not taking part (crash)", ce("{file: README.md, pattern: 'ship (x)?2'}", disk));
    add("count-equals non-numeric group (crash)", ce("{file: README.md, pattern: 'We (ship)'}", disk));
    add("count-equals number not a mapping (crash)", ce("'README.md'", disk));
    // kinds
    add("unknown kind", ev("{kind: count-maximum, pattern: x}"));
    add("kind missing", ev("{pattern: x}"));
    add("kind an int", ev("{kind: 3}"));
    add("evidence item not a mapping (crash)", ev("just-a-string"));
    // claim and file shapes
    add("evidence null (crash)", "claims:\n  - id: E\n    doc: README.md\n    evidence: null\n".into());
    add("evidence empty string", "claims:\n  - id: E\n    doc: README.md\n    evidence: ''\n".into());
    add("evidence non-empty string (crash)", "claims:\n  - id: E\n    doc: README.md\n    evidence: 'ab'\n".into());
    add("evidence empty mapping", "claims:\n  - id: E\n    doc: README.md\n    evidence: {}\n".into());
    add("claims empty list", "claims: []\n".into());
    add("claims key missing", "other: 1\n".into());
    add("file empty", String::new());
    add("comment-only file", "# nothing\n".into());
    add("top level a list (crash)", "- a\n- b\n".into());
    add("claims a mapping (crash)", "claims: {a: 1}\n".into());
    add("claims a string (crash)", "claims: abc\n".into());
    add("claims a number (crash)", "claims: 5\n".into());
    add(
        "second claim missing id (crash after the first)",
        "claims:\n  - id: A\n    doc: README.md\n  - doc: README.md\n    text: Demo\n".into(),
    );
    add("claim missing doc (crash)", "claims:\n  - id: A\n".into());
    add("claim doc an int (crash)", "claims:\n  - id: A\n    doc: 5\n".into());
    add("claim id an int", "claims:\n  - id: 42\n    doc: README.md\n".into());
    add("invalid YAML (crash)", "claims:\n  - id: [unclosed\n".into());
    add("anchors and aliases", "base: &b {kind: file-exists, path: proofs/x.v}\nclaims:\n  - id: A\n    doc: README.md\n    evidence: [*b, *b]\n".into());
    add(
        "mixed results, exit 1",
        "claims:\n  - id: OK\n    doc: README.md\n    text: Demo\n  - id: BAD\n    doc: README.md\n    text: Nope\n    evidence:\n      - {kind: file-exists, path: nope}\n      - {kind: count-max, pattern: 'Admitted', glob: ['proofs/*.v'], max: 0}\n  - id: OK2\n    doc: Cargo.toml\n".into(),
    );
    // patterns and text quirks
    add("lookbehind and lookahead", ev("{kind: count-max, pattern: '(?<!fn )\\b(?!b\\b)[a-z]\\(\\)', glob: ['src/*.rs'], max: 0}"));
    add("dollar before a final newline", ev("{kind: count-min, pattern: 'Admitted\\.$', glob: ['proofs/x.v'], min: 2}"));
    add("multiline anchors", ev("{kind: count-max, pattern: '(?m)^Admitted\\.$', glob: ['proofs/x.v'], max: 1}"));
    add("dotall across lines", ev("{kind: count-max, pattern: '(?s)Admitted.*Admitted', glob: ['proofs/x.v'], max: 0}"));
    add("ignorecase", ev("{kind: count-max, pattern: '(?i)ADMITTED', glob: ['proofs/x.v'], max: 1}"));
    add("brace literal and {,n}", ev("{kind: count-max, pattern: 'fn [a-z]{,3}\\(\\) \\{', glob: ['src/a.rs'], max: 1}"));
    v.push(fx("CRLF doc and pattern", &[("doc.md", b"line one\r\nline two\rline three\r\n")], &format!(
        "claims:\n  - id: C\n    doc: doc.md\n    text: \"one\\nline two\\nline\"\n    evidence:\n      - {{kind: count-min, pattern: 'line \\w+$', glob: ['doc.md'], min: 1}}\n      - {{kind: count-max, pattern: '\\r', glob: ['doc.md'], max: 0}}\n"
    )));
    v.push(fx("invalid UTF-8 in a doc", &[("doc.md", b"ab\xffcd \xe2\x82 ef")], "claims:\n  - id: U\n    doc: doc.md\n    text: abcd\n    evidence:\n      - {kind: count-min, pattern: 'cd  ?ef', glob: ['doc.md'], min: 1}\n"));
    v.push(fx("a BOM in a doc", &[("doc.md", "\u{feff}Title\n".as_bytes())], "claims:\n  - id: B\n    doc: doc.md\n    evidence:\n      - {kind: count-min, pattern: '^Title', glob: ['doc.md'], min: 1}\n"));
    v.push(fx("Unicode word and space classes", &[("doc.md", "x\u{1c}y Ⓐ² é_1 ı İ\n".as_bytes())], "claims:\n  - id: W\n    doc: doc.md\n    evidence:\n      - {kind: count-max, pattern: '\\w+', glob: ['doc.md'], max: 0}\n      - {kind: count-max, pattern: '\\s', glob: ['doc.md'], max: 0}\n      - {kind: count-max, pattern: '\\b', glob: ['doc.md'], max: 0}\n      - {kind: count-max, pattern: '(?i)i', glob: ['doc.md'], max: 0}\n"));
    // A claims.yaml that is not UTF-8 at all.
    let mut bad = fx("claims.yaml with an invalid byte (crash)", &[("README.md", README)], "");
    if let Some(f) = bad.files.as_mut() {
        f.retain(|(p, _)| p != "claims.yaml");
        f.push(("claims.yaml".into(), b"claims:\n  - id: \xff\n    doc: README.md\n".to_vec()));
    }
    v.push(bad);

    // Same fixtures, other spellings and working directories.
    let mut sub = fx("claims.yaml in a subdirectory, run from above", &b, &ev("{kind: count-max, pattern: 'external_body', glob: ['../src/*.rs'], max: 0}"));
    if let Some(f) = sub.files.as_mut() {
        if let Some(c) = f.iter_mut().find(|(p, _)| p == "claims.yaml") {
            c.0 = "docs/claims.yaml".into();
            c.1 = "claims:\n  - id: S\n    doc: ../README.md\n    evidence:\n      - {kind: count-max, pattern: 'external_body', glob: ['../src/*.rs'], max: 0}\n      - {kind: set-equal, left: {glob: '../skills/*/SKILL.md', name: 'skills/([^/]+)/'}, right: {file: ../README.md, pattern: '^- `([a-z]+)`'}}\n".into();
        }
    }
    sub.args = vec!["docs/claims.yaml".into()];
    v.push(sub);
    let mut no_arg = fx("no argument reads ./claims.yaml", &b, &ev("{kind: file-exists, path: Cargo.toml}"));
    no_arg.args = vec![];
    v.push(no_arg);
    let mut dot = fx("./claims.yaml spelling", &b, &ev("{kind: file-exists, path: Cargo.toml}"));
    dot.args = vec!["./claims.yaml".into()];
    v.push(dot);
    let mut slash = fx("claims.yaml/ spelling", &b, &ev("{kind: file-exists, path: Cargo.toml}"));
    slash.args = vec!["claims.yaml/".into()];
    v.push(slash);
    let mut missing = fx("missing claims file", &b, "");
    missing.args = vec!["nope.yaml".into()];
    v.push(missing);
    let mut dir = fx("claims path is a directory (crash)", &b, "");
    dir.args = vec!["src".into()];
    v.push(dir);
    let mut st = fx("--self-test among other arguments", &b, "");
    st.args = vec!["claims.yaml".into(), "--self-test".into()];
    v.push(st);
    let mut extra = fx("extra arguments ignored", &b, &ev("{kind: file-exists, path: Cargo.toml}"));
    extra.args = vec!["claims.yaml".into(), "more".into()];
    v.push(extra);
    v
}

fn cli_cases() -> Vec<Case> {
    let mut v = vec![
        real("--self-test", &["--self-test"], "."),
        real("real claims.yaml", &["claims.yaml"], "."),
        real("real claims.yaml, ./ spelling", &["./claims.yaml"], "."),
        real("real claims.yaml, no argument", &[], "."),
        real("real claims.yaml from tools/claim-check", &["../../claims.yaml"], "tools/claim-check"),
    ];
    v.push(Case {
        name: "real claims.yaml by absolute path from /".into(),
        files: None,
        args: vec![root().join("claims.yaml").to_string_lossy().into_owned()],
        cwd: "/".into(),
    });
    v.extend(fixture_cases());
    v
}

struct Tally {
    total: usize,
    identical: usize,
    crash_normalised: usize,
    diffs: Vec<String>,
}

impl Tally {
    fn new() -> Tally {
        Tally { total: 0, identical: 0, crash_normalised: 0, diffs: vec![] }
    }
}

fn run_cli(py: &str, script: &Path, t: &mut Tally, cases: Vec<Case>, perturb_rust: Option<&dyn Fn(&Path)>) {
    let bin = env!("CARGO_BIN_EXE_claim-check");
    for c in cases {
        let tmp = Scratch::new("cli");
        let (py_cwd, rs_cwd, _keep) = match &c.files {
            Some(files) => {
                let pd = tmp.0.join("py");
                let rd = tmp.0.join("rs");
                for d in [&pd, &rd] {
                    std::fs::create_dir_all(d).expect("dir");
                    for (p, bytes) in files {
                        let f = d.join(p);
                        std::fs::create_dir_all(f.parent().unwrap_or(d)).expect("mkdir");
                        std::fs::write(&f, bytes).expect("write");
                    }
                }
                if let Some(p) = perturb_rust {
                    p(&rd);
                }
                (pd.join(&c.cwd), rd.join(&c.cwd), Some(tmp))
            }
            None => {
                let d = if c.cwd.starts_with('/') { PathBuf::from(&c.cwd) } else { root().join(&c.cwd) };
                (d.clone(), d, None)
            }
        };
        let p = exec(py, &[script.to_string_lossy().into_owned()], &c.args, &py_cwd);
        let r = exec(bin, &[], &c.args, &rs_cwd);
        t.total += 1;
        let py_crashed = p.stderr.contains("Traceback (most recent call last)");
        let stderr_ok = if py_crashed {
            r.stderr.starts_with("claim-check: internal error: ")
        } else {
            p.stderr == r.stderr
        };
        if p.code == r.code && p.stdout == r.stdout && stderr_ok {
            t.identical += 1;
            if py_crashed {
                t.crash_normalised += 1;
            }
        } else {
            t.diffs.push(format!(
                "--- {}\nargs: {:?}\npython exit {}:\n{}{}\nrust exit {}:\n{}{}",
                c.name, c.args, p.code, p.stdout, p.stderr, r.code, r.stdout, r.stderr
            ));
        }
    }
}

// ── library cases ───────────────────────────────────────────────────────────

/// Run a Python snippet with the script importable as `cc`; stdin carries data.
fn py_lib(py: &str, script: &Path, code: &str, stdin: &str, cwd: &Path) -> String {
    let root_arg = root().to_string_lossy().into_owned();
    use std::io::Write;
    let prelude = "import importlib.util, json, re, sys\n\
        spec = importlib.util.spec_from_file_location('cc', sys.argv[1])\n\
        cc = importlib.util.module_from_spec(spec); spec.loader.exec_module(cc)\n";
    let mut child = Command::new(py)
        .args(["-c", &format!("{}{}", prelude, code), &script.to_string_lossy(), &root_arg])
        .current_dir(cwd)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::inherit())
        .spawn()
        .expect("python");
    child.stdin.take().expect("stdin").write_all(stdin.as_bytes()).expect("write");
    let o = child.wait_with_output().expect("python");
    assert!(o.status.success(), "the Python side of a library comparison failed");
    String::from_utf8(o.stdout).expect("utf-8")
}

/// claims.yaml as PyYAML and as rivet-yaml read it.
fn yaml_same(py: &str, script: &Path, t: &mut Tally) {
    let text = std::fs::read_to_string(root().join("claims.yaml")).expect("claims.yaml");
    let p = py_lib(py, script, "import yaml\nprint(json.dumps(yaml.safe_load(sys.stdin.read()), indent=2, sort_keys=True))", &text, &root());
    let r = json_dumps(&from_yaml_text(&text).expect("rivet-yaml reads claims.yaml")) + "\n";
    t.total += 1;
    if p == r {
        t.identical += 1;
    } else {
        t.diffs.push("--- claims.yaml parsed differently by PyYAML and rivet-yaml".into());
    }
}

/// `_count` for every count predicate in the real claims.yaml.
fn counts_same(py: &str, script: &Path, t: &mut Tally) {
    let text = std::fs::read_to_string(root().join("claims.yaml")).expect("claims.yaml");
    let data = from_yaml_text(&text).expect("yaml");
    let mut preds: Vec<(V, V)> = vec![];
    if let Some(V::List(claims)) = data.get("claims") {
        for c in claims {
            if let Some(V::List(evs)) = c.get("evidence") {
                for e in evs {
                    if matches!(e.get("kind").and_then(|k| k.as_str()), Some("count-max" | "count-min" | "no-new")) {
                        preds.push((e.get("pattern").cloned().unwrap_or(V::None), e.get("glob").cloned().unwrap_or(V::None)));
                    }
                }
            }
        }
    }
    let payload = json_dumps(&V::List(preds.iter().map(|(p, g)| V::List(vec![p.clone(), g.clone()])).collect()));
    let out = py_lib(
        py,
        script,
        "import pathlib\nfor p, g in json.loads(sys.stdin.read()):\n    print(json.dumps(list(cc._count(p, g, pathlib.Path(sys.argv[2])))))",
        &payload,
        &root(),
    );
    let py_lines: Vec<&str> = out.lines().collect();
    assert_eq!(py_lines.len(), preds.len(), "one Python line per predicate");
    let mut ctx = Ctx::new(PPath::new(&root().to_string_lossy()));
    for ((p, g), want) in preds.iter().zip(py_lines) {
        let (n, m) = ctx.count(p, g).expect("count");
        let got = format!("[{}, {}]", n, if m { "true" } else { "false" });
        t.total += 1;
        if got == want {
            t.identical += 1;
        } else {
            t.diffs.push(format!("--- _count {:?} over {:?}: python {} rust {}", p, g, want, got));
        }
    }
}

fn edge_texts() -> Vec<String> {
    [
        "", "\n", "a", "a\n", "a\n\n", "abc abc\nabc", "x\u{1c}y\u{1f}z\u{85}w\u{a0}v\u{2028}u",
        "Ⓐ² é_1 ı İ i I ſ s K k \u{212a}", "word-word_word 123 ٣٤", "line one\nline two\n  indented\n",
        "#[verifier::external_body]\nfn a() {}\n// Admitted.\n", "- `alpha`\n- `beta`\n## Next\n",
        "run sigil verify now; `sigil sign` x", "tab\tsep\u{c}form\u{b}vert\rcr", "{} {a} {1} {,2} a{2}",
        "naïve café — “quotes” …", "aaa bbb aaa", "\u{301}e\u{301}",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

fn edge_patterns() -> Vec<String> {
    [
        r"a*", r"\s", r"\S+", r"\w+", r"\W", r"\d+", r"\D", r"\b", r"\B", r"\bword\b", r"^", r"$", r"^a$", r"a$",
        r"(?m)^\w", r"(?m)$", r"(?s).", r".", r"\A\w", r"\w\Z", r"\w\z", r"(?i)i", r"(?i)[a-z]+", r"(?i)k",
        r"(?i)S", r"[[]", r"[]a]", r"[^]a]", r"[a-]", r"[\w-]+", r"[^\s\w]", r"[\b]", r"\x41|é|\U0001F600",
        r"\101", r"\0", r"(a)\1", r"(?P<n>a)(?P=n)", r"(?:ab)+", r"a{2}", r"a{,2}", r"a{1,}", r"{", r"a{x",
        r"}", r"(?#c)a", r"(?x) a # comment", r"(?<=a)b", r"(?<!a)b", r"a(?=a)", r"a(?!a)", r"(?i:A)a",
        r"(?a)\w+", r"(?a)\s", r"(?a)\b\w", r"[&&]", r"[~~]", r"[a--b]", r"\-", r"\#", r"\ ", r"\'",
        r"\q", r"(?i)ı", r"[İ]", r"(?i)[İ]", r"a|", r"(a)|b", r"(a)(b)?", r"(?>a+)", r"a(?i)b", r"(", r"\N{EM DASH}",
        r"x*", r"(?m)^$", r"(?:x*?)*y", r"(a|)*", r"(?:a?)*b", r"(a*)*", r"(a*)+", r"(?:a|b*?)*c", r"(?:\w*?\b)*", r"(?:\w*?\B)*", r"(?:a??b?)*", r"(|a)*", r"(a|)+?", r"(?:\n*?|[\w-]+?)*", r"x*|a", r"|a", r".*?", r"a??", r"(?:|b)c?", r"\n", r"\r", r"[\n]", r"\t|\f|\v", r"(?s)\A.*\Z",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Patterns this port is known not to reproduce; kept out of the corpus and
/// pinned by documented_differences_still_differ.
const KNOWN_PATTERN_DIFFERENCES: [&str; 1] = [r"\N{EM DASH}"];

fn real_patterns() -> Vec<(String, bool)> {
    let text = std::fs::read_to_string(root().join("claims.yaml")).expect("claims.yaml");
    let data = from_yaml_text(&text).expect("yaml");
    let mut out: Vec<(String, bool)> = vec![];
    let mut push = |v: Option<&V>, m: bool| {
        if let Some(V::Str(s)) = v {
            if !out.iter().any(|(p, mm)| p == s && *mm == m) {
                out.push((s.clone(), m));
            }
        }
    };
    if let Some(V::List(claims)) = data.get("claims") {
        for c in claims {
            if let Some(V::List(evs)) = c.get("evidence") {
                for e in evs {
                    push(e.get("pattern"), false);
                    for side in ["left", "right", "set"] {
                        if let Some(s) = e.get(side) {
                            push(s.get("pattern"), true);
                            push(s.get("name"), false);
                        }
                    }
                    if let Some(n) = e.get("number") {
                        push(n.get("pattern"), false);
                    }
                }
            }
        }
    }
    out
}

/// A Rust result rendered the way the Python side prints it.
fn render(rx: &Result<pyre::Re, String>, text: &str) -> String {
    match rx {
        Err(_) => "ERROR".into(),
        Ok(re) => {
            let all = re.findall(text).map(|v| json_dumps(&V::List(v))).unwrap_or_else(|e| format!("CRASH {}", e.0));
            let s = match re.search(text) {
                Ok(None) => "null".into(),
                Ok(Some(g)) => json_dumps(&V::List(g.into_iter().map(|x| x.map(V::Str).unwrap_or(V::None)).collect())),
                Err(e) => format!("CRASH {}", e.0),
            };
            format!("{}\n{}", all, s)
        }
    }
}

const PY_RENDER: &str = r#"
data = json.loads(sys.stdin.read())
for p, m, t in data:
    try:
        rx = re.compile(p, re.M if m else 0)
    except (re.error, OverflowError, ValueError):
        print('ERROR'); print('--'); continue
    print(json.dumps(rx.findall(t), indent=2, sort_keys=True))
    s = rx.search(t)
    print('null' if s is None else json.dumps([s.group(0)] + list(s.groups()), indent=2, sort_keys=True))
    print('--')
"#;

fn regex_corpus(py: &str, script: &Path, t: &mut Tally, cases: Vec<(String, bool, String)>, label: &str) {
    let payload = json_dumps(&V::List(
        cases.iter().map(|(p, m, s)| V::List(vec![V::Str(p.clone()), V::Bool(*m), V::Str(s.clone())])).collect(),
    ));
    let out = py_lib(py, script, PY_RENDER, &payload, &root());
    let py_items: Vec<&str> = out.split("\n--\n").collect();
    assert_eq!(py_items.len(), cases.len() + 1, "one Python result per {} case", label);
    let mut cache: std::collections::HashMap<(String, bool), Result<pyre::Re, String>> = Default::default();
    for ((p, m, s), want) in cases.iter().zip(py_items) {
        let rx = cache.entry((p.clone(), *m)).or_insert_with(|| pyre::compile(p, *m));
        let got = render(rx, s);
        t.total += 1;
        if got == want {
            t.identical += 1;
        } else {
            t.diffs.push(format!("--- {} pattern {:?} (re.M {}) on {:?}\npython:\n{}\nrust:\n{}", label, p, m, s, want, got));
        }
    }
}

/// A small seeded generator (xorshift), so the random corpus is the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[(self.next() % xs.len() as u64) as usize]
    }
}

fn random_pattern(r: &mut Rng, depth: u32) -> String {
    const ATOMS: [&str; 24] = [
        "a", "b", "A", "_", " ", "-", "\\.", ".", "\\d", "\\w", "\\s", "\\W", "\\S", "[a-c]", "[^a]", "[\\w-]",
        "\\b", "\\B", "^", "$", "é", "i", "\\n", "[İı]",
    ];
    const QUANT: [&str; 10] = ["", "", "", "*", "+", "?", "{1,2}", "{,2}", "*?", "+?"];
    let n = 1 + r.next() % 4;
    let mut out = String::new();
    for _ in 0..n {
        let choice = r.next() % 10;
        let atom = if depth > 0 && choice == 0 {
            format!("({})", random_pattern(r, depth - 1))
        } else if depth > 0 && choice == 1 {
            format!("(?:{}|{})", random_pattern(r, depth - 1), random_pattern(r, depth - 1))
        } else if depth > 0 && choice == 2 {
            let look = r.pick(&["(?=", "(?!", "(?<=", "(?<!"]);
            let inner = if look.starts_with("(?<") { r.pick(&["a", "\\w", "[ab]", "\\s", "é"]).to_string() } else { random_pattern(r, depth - 1) };
            format!("{}{})", look, inner)
        } else {
            r.pick(&ATOMS).to_string()
        };
        let q = r.pick(&QUANT);
        // A quantifier on an assertion is an error in both; keep them bare.
        let bare = matches!(atom.as_str(), "\\b" | "\\B" | "^" | "$") || atom.starts_with("(?=") || atom.starts_with("(?!") || atom.starts_with("(?<");
        out.push_str(&atom);
        if !bare {
            out.push_str(q);
        }
    }
    let flags = r.pick(&["", "", "", "(?i)", "(?m)", "(?s)", "(?a)", "(?im)"]);
    format!("{}{}", flags, out)
}

fn random_text(r: &mut Rng) -> String {
    const PIECES: [&str; 18] = ["a", "b", "A", "_", " ", "-", ".", "\n", "1", "é", "İ", "ı", "I", "i", "²", "\u{1c}", "ab", "\u{a0}"];
    let n = r.next() % 12;
    (0..n).map(|_| r.pick(&PIECES)).collect()
}

// ── the tests ───────────────────────────────────────────────────────────────

/// The reference interpreter's (major, minor).
fn py_version(py: &str) -> (u32, u32) {
    let o = Command::new(py).args(["-c", "import sys; print(sys.version_info[0], sys.version_info[1])"]).output().expect("python");
    let s = String::from_utf8_lossy(&o.stdout).to_string();
    let mut it = s.split_whitespace().map(|x| x.parse().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// The port follows Python 3.14's `re`. Two things changed in 3.14: `\z` is
/// new (before, a bad escape), and `\B` now matches an empty string. Against
/// an older reference these cases are left out and counted, never compared.
fn version_dependent(ver: (u32, u32), pattern: &str, text: &str) -> bool {
    ver < (3, 14) && (pattern.contains("\\z") || (pattern.contains("\\B") && text.is_empty()))
}

fn compare_all(py: &str, script: &Path) -> (Tally, usize, usize) {
    let ver = py_version(py);
    let mut t = Tally::new();
    run_cli(py, script, &mut t, cli_cases(), None);
    let cli = t.total;
    yaml_same(py, script, &mut t);
    counts_same(py, script, &mut t);
    let mut regex_cases: Vec<(String, bool, String)> = vec![];
    let texts = edge_texts();
    println!(
        "corpus: {} fixtures, {} distinct real patterns, {} edge patterns, {} edge texts",
        fixture_cases().len(),
        real_patterns().len(),
        edge_patterns().iter().filter(|p| !KNOWN_PATTERN_DIFFERENCES.contains(&p.as_str())).count(),
        texts.len()
    );
    for (p, m) in real_patterns() {
        for s in &texts {
            regex_cases.push((p.clone(), m, s.clone()));
        }
    }
    for p in edge_patterns() {
        if KNOWN_PATTERN_DIFFERENCES.contains(&p.as_str()) {
            continue;
        }
        for m in [false, true] {
            for s in &texts {
                regex_cases.push((p.clone(), m, s.clone()));
            }
        }
    }
    let before = regex_cases.len();
    regex_cases.retain(|(p, _, s)| !version_dependent(ver, p, s));
    let mut skipped = before - regex_cases.len();
    regex_corpus(py, script, &mut t, regex_cases, "pattern corpus");
    // CLAIM_CHECK_RANDOM and CLAIM_CHECK_SEED widen the random corpus for a
    // local soak; CI runs the fixed 3000 from the fixed seed.
    let n_random: usize = std::env::var("CLAIM_CHECK_RANDOM").ok().and_then(|v| v.parse().ok()).unwrap_or(3000);
    let seed: u64 = std::env::var("CLAIM_CHECK_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0x5eed_c1a1_0c4e_c4ec);
    let mut r = Rng(seed | 1);
    let mut random_cases = vec![];
    while random_cases.len() < n_random {
        let p = random_pattern(&mut r, 2);
        random_cases.push((p, r.next() % 2 == 0, random_text(&mut r)));
    }
    let before = random_cases.len();
    random_cases.retain(|(p, _, s)| !version_dependent(ver, p, s));
    skipped += before - random_cases.len();
    regex_corpus(py, script, &mut t, random_cases, "random");
    (t, cli, skipped)
}

#[test]
fn rust_matches_python_on_every_case() {
    let py = python();
    println!("source fingerprint: {}", fingerprint());
    let v = Command::new(&py).args(["-c", "import sys, yaml; print(sys.version.split()[0], 'PyYAML', yaml.__version__)"]).output().expect("python");
    println!("reference: {} on Python {}", script().file_name().unwrap_or_default().to_string_lossy(), String::from_utf8_lossy(&v.stdout).trim());
    let (t, cli, skipped) = compare_all(&py, &script());
    for d in t.diffs.iter().take(40) {
        eprintln!("{}", d);
    }
    println!(
        "equivalence: {}/{} cases identical ({} CLI, {} library); {} needed the traceback normalisation; {} left out as Python-version dependent",
        t.identical,
        t.total,
        cli,
        t.total - cli,
        t.crash_normalised,
        skipped
    );
    assert!(cli >= 120, "the CLI case list shrank to {}", cli);
    assert!(t.total >= 10000, "the case list shrank to {}", t.total);
    assert!(skipped <= 150, "{} cases left out as version dependent: the reference is too old to compare", skipped);
    assert_eq!(t.identical, t.total, "{} case(s) differ", t.diffs.len());
}

#[test]
fn planted_mutants_break_equivalence() {
    let py = python();
    let src = std::fs::read_to_string(script()).expect("script");
    let mutants = [
        ("rule: count-max fails at the recorded max", "elif n > ev[\"max\"]:", "elif n >= ev[\"max\"]:"),
        ("output: the summary line loses its full stop", "claims hold.\")", "claims hold\")"),
        ("regex: a doc side read without re.M", "re.findall(spec[\"pattern\"], text, re.M)", "re.findall(spec[\"pattern\"], text)"),
    ];
    for (name, old, new) in mutants {
        assert!(src.contains(old), "mutant site gone: {}", old);
        let tmp = Scratch::new("mutant");
        let m = tmp.0.join("claim-check.py");
        std::fs::write(&m, src.replacen(old, new, 1)).expect("mutant");
        let mut t = Tally::new();
        run_cli(&py, &m, &mut t, cli_cases(), None);
        println!("negative control [{}]: {}/{} CLI cases differ", name, t.diffs.len(), t.total);
        assert!(!t.diffs.is_empty(), "mutant '{}' was not caught: the harness compares nothing", name);
    }
}

#[test]
fn perturbed_input_is_noticed() {
    let py = python();
    let case = fx("perturbed", &base(), "claims:\n  - id: P\n    doc: README.md\n    text: Demo\n");
    let mut t = Tally::new();
    let perturb = |d: &Path| {
        std::fs::write(d.join("README.md"), "# Changed\n").expect("perturb");
    };
    run_cli(&py, &script(), &mut t, vec![case], Some(&perturb));
    println!("negative control [README.md changed on the Rust side only]: {}/{} differ", t.diffs.len(), t.total);
    assert_eq!(t.diffs.len(), 1, "a perturbed input was not noticed");
}

#[test]
fn missing_reference_interpreter_fails() {
    let r = std::panic::catch_unwind(|| require_python("/nonexistent/python3-for-claim-check"));
    assert!(r.is_err(), "a missing interpreter must fail the harness, not skip it");
}

/// What is NOT equivalent, by design or by known limit. Each input must still
/// DIFFER, so this list stays the exact boundary: if one starts to agree, it
/// moves into the gate above.
#[test]
fn documented_differences_still_differ() {
    let py = python();
    let b = base();
    let max = |v: &str| ev(&format!("{{kind: count-max, pattern: 'Admitted', glob: ['proofs/*.v'], max: {}}}", v));
    let pat = |p: &str| ev(&format!("{{kind: count-max, pattern: '{}', glob: ['README.md'], max: 0}}", p));
    let known: Vec<Case> = vec![
        fx("YAML 1.1 octal 012 (PyYAML: 10, rivet-yaml: str)", &b, &max("012")),
        fx("YAML 1.2 octal 0o17 (PyYAML: str, rivet-yaml: 15)", &b, &max("0o17")),
        fx("YAML 1.1 underscore int 1_0 (PyYAML: 10, rivet-yaml: str)", &b, &max("1_0")),
        fx("YAML 1.1 sexagesimal 1:30 (PyYAML: 90, rivet-yaml: str)", &b, &max("1:30")),
        fx("YAML 1.1 boolean text: yes (PyYAML: bool)", &b, "claims:\n  - id: Y\n    doc: README.md\n    text: yes\n"),
        fx("YAML date text: 2026-12-05 (PyYAML: datetime.date)", &b, "claims:\n  - id: D\n    doc: README.md\n    text: 2026-12-05\n"),
        fx("a tag !!str (rivet-yaml: refused)", &b, "claims:\n  - id: G\n    doc: README.md\n    text: !!str Demo\n"),
        fx("a C0 control character in claims.yaml (PyYAML: refused)", &b, "claims:\n  - id: X\n    doc: README.md\n    text: \"a\u{1}b\"\n"),
        fx("\\N{EM DASH} named escape (port: unsupported)", &b, &pat("\\N{EM DASH}")),
    ];
    let n = known.len();
    let mut t = Tally::new();
    run_cli(&py, &script(), &mut t, known, None);
    // Library level: a group repeated by a bounded quantifier, whose last
    // iteration matches empty. sre accepts that iteration and records the
    // empty group; fancy-regex's VM refuses it and keeps the previous value.
    // Spans and counts are the same (an empty iteration does not move), so
    // only a findall or name group of that shape can see it.
    let mut lib = Tally::new();
    regex_corpus(&py, &script(), &mut lib, vec![(r"(a*?){,2}".to_string(), false, "a".to_string())], "known");
    let known_lib = 1;
    for d in t.diffs.iter().chain(lib.diffs.iter()) {
        println!("{}", d.lines().filter(|l| !l.starts_with("  ")).collect::<Vec<_>>().join(" | "));
    }
    let differ = t.diffs.len() + lib.diffs.len();
    println!("documented differences: {} listed, {} still differ", n + known_lib, differ);
    assert_eq!(differ, n + known_lib, "now equivalent, move them into the gate ({} of {} differ)", differ, n + known_lib);
}
