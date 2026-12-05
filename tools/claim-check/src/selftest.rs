//! `--self-test`: claim-check.py's `self_test()`, case for case and line for
//! line. Each rule in both directions over throwaway fixtures; a rule seen only
//! to pass is indistinguishable from one that cannot fail (pulseengine.eu#198).

use crate::check::Ctx;
use crate::cli::from_yaml_text;
use crate::pypath::PPath;
use crate::pyval::{Crash, V};
use std::path::PathBuf;

/// A temporary directory removed on drop.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(tag: &str) -> Scratch {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!(
            "claim-check-{}-{}-{}",
            tag,
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("scratch dir");
        Scratch(d)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Write `files` under `root`, creating parents.
pub fn write_files(root: &std::path::Path, files: &[(&str, &str)]) {
    for (rel, body) in files {
        let p = root.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("mkdir");
        }
        std::fs::write(&p, body).expect("write");
    }
}

fn run(files: &[(&str, &str)], ev: &str, out: &mut String) -> Result<bool, Crash> {
    let tmp = Scratch::new("self-test");
    write_files(&tmp.0, files);
    let doc = tmp.0.join("doc.md");
    let body = std::fs::read_to_string(&doc).unwrap_or_else(|_| "x".into());
    std::fs::write(&doc, body).expect("doc.md");
    let ev = from_yaml_text(ev).expect("self-test evidence is valid YAML");
    let claim = V::Dict(vec![
        (V::s("id"), V::s("T")),
        (V::s("doc"), V::s("doc.md")),
        (V::s("evidence"), V::List(vec![ev])),
    ]);
    let mut ctx = Ctx::new(PPath::new(&tmp.0.to_string_lossy()));
    let fails = ctx.check_claim(&claim);
    out.push_str(&ctx.out);
    Ok(!fails?.is_empty())
}

const DISK: &str = "{glob: 's/*/SKILL.md', name: 's/([^/]+)/'}";
const TABLE: &str = "{file: doc.md, pattern: '^- `([a-z]+)`', after: '## S', before: '## E'}";
const NUMBER: &str = "{file: doc.md, pattern: '# (\\d+) custom'}";

/// (name, files, evidence as YAML, expect_fail)
pub fn cases() -> Vec<(&'static str, Vec<(&'static str, String)>, String, bool)> {
    let two = |doc: Option<&str>| {
        let mut v = vec![("s/a/SKILL.md", String::new()), ("s/b/SKILL.md", String::new())];
        if let Some(d) = doc {
            v.push(("doc.md", d.to_string()));
        }
        v
    };
    let only_doc = |d: &str| vec![("doc.md", d.to_string())];
    let se = |extra: &str| format!("{{kind: set-equal, left: {}, right: {}{}}}", DISK, TABLE, extra);
    let ce = || format!("{{kind: count-equals, number: {}, set: {}}}", NUMBER, DISK);
    vec![
        ("set-equal: sets match -> holds", two(Some("## S\n- `a`\n- `b`\n## E\n")), se(""), false),
        ("set-equal: doc lacks one -> fails", two(Some("## S\n- `a`\n## E\n")), se(""), true),
        ("set-equal: doc lists a phantom -> fails", two(Some("## S\n- `a`\n- `b`\n- `c`\n## E\n")), se(""), true),
        ("set-equal: empty doc side -> FAILS, not 0 mismatches", two(Some("## S\n## E\n")), se(""), true),
        ("set-equal: empty disk side -> FAILS", only_doc("## S\n- `a`\n## E\n"), se(""), true),
        ("set-equal: empty doc side, differences waived -> still FAILS", two(Some("## S\n## E\n")), se(", waive: [a, b]"), true),
        ("set-equal: empty disk side, differences waived -> still FAILS", only_doc("## S\n- `a`\n## E\n"), se(", waive: [a]"), true),
        ("set-equal: waived name excluded", two(Some("## S\n- `a`\n## E\n")), se(", waive: [b]"), false),
        ("set-equal: section bounds respected", two(Some("- `z`\n## S\n- `a`\n- `b`\n## E\n- `y`\n")), se(""), false),
        ("count-equals: stated == actual -> holds", two(Some("# 2 custom skills")), ce(), false),
        ("count-equals: stated != actual -> fails", two(Some("# 18 custom skills")), ce(), true),
        ("count-equals: number missing -> fails", two(Some("no number here")), ce(), true),
        ("count-equals: empty set -> fails", only_doc("# 0 custom skills"), ce(), true),
    ]
}

/// Prints into `out` exactly what claim-check.py's self_test() prints; returns its exit code.
pub fn self_test(out: &mut String) -> Result<i32, Crash> {
    let cases = cases();
    let mut bad = 0;
    out.push_str("claim-check self-test\n");
    for (name, files, ev, expect_fail) in &cases {
        let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (*a, b.as_str())).collect();
        let got = run(&files, ev, out)?;
        let ok = got == *expect_fail;
        if !ok {
            bad += 1;
        }
        out.push_str(&format!("  [{}] {}\n", if ok { "ok  " } else { "FAIL" }, name));
    }
    out.push_str(&format!("  {}/{} cases hold\n", cases.len() - bad, cases.len()));
    Ok(if bad > 0 { 1 } else { 0 })
}
