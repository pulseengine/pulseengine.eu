//! docs-pins against a fixture release served from a local directory
//! (tests/fixtures/serve/<repo>/<tag>/...): no network. The valid fixture must
//! pass; every negative control (a tampered page, a wrong pin, an unknown page
//! id, an unknown anchor, an unknown snippet, ...) must make the tool exit
//! non-zero with a message that names the problem.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const PIN: &str = "79aaa62fa2d1f1c12c93203813c879f90392c173cf98f9544eb6c693a2667206";
const TAG: &str = "v0.0.0-fixture";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/serve")
}

fn scratch(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("docs-pins-{}-{}-{name}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_dir(&src, &dst);
        } else {
            std::fs::copy(&src, &dst).unwrap();
        }
    }
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn pins_toml(sha: &str) -> String {
    format!("[[pin]]\nrepo = \"loom\"\ntag = \"{TAG}\"\ninventory_sha256 = \"{sha}\"\n")
}

/// A site root with the given pin and no content.
fn site(name: &str, sha: &str) -> PathBuf {
    let r = scratch(name);
    write(&r, "data/docs-pins.toml", &pins_toml(sha));
    std::fs::create_dir_all(r.join("content")).unwrap();
    r
}

fn tool(root: &Path, base: Option<&Path>, cmd: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_docs-pins"));
    c.arg("--root").arg(root);
    if let Some(b) = base {
        c.arg("--base-url").arg(format!("file://{}", b.display()));
    }
    c.arg(cmd).output().unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn ok(o: &Output) {
    assert!(o.status.success(), "expected exit 0, got {:?}:\n{}", o.status.code(), out(o));
}

fn fails(o: &Output, needle: &str) {
    assert_eq!(o.status.code(), Some(1), "expected exit 1:\n{}", out(o));
    assert!(out(o).contains(needle), "expected {needle:?} in:\n{}", out(o));
}

/// A fetched site: the valid fixture, pinned and downloaded.
fn fetched(name: &str) -> PathBuf {
    let r = site(name, PIN);
    ok(&tool(&r, Some(&fixtures()), "fetch"));
    r
}

/// A line of the fixture's `optimize` output block, verbatim.
const EXPECT: &str = "✓ Optimized in <n> ms";

fn exercise(page: &str, snippet: &str, after: &str) -> String {
    exercise_expecting(page, snippet, after, &format!("expect = \"{EXPECT}\"\n"))
}

/// An exercise with its expect lines given verbatim ("" for none).
fn exercise_expecting(page: &str, snippet: &str, after: &str, expect: &str) -> String {
    format!("+++\ntitle = \"x\"\n\n[extra.exercise]\nrepo = \"loom\"\npage = \"{page}\"\nsnippet = \"{snippet}\"\nafter = [{after}]\n{expect}+++\nstory\n")
}

// ─── fetch ───────────────────────────────────────────────────────────────

#[test]
fn valid_fixture_fetches_and_checks() {
    let r = fetched("valid");
    let data = std::fs::read_to_string(r.join("data/docs/loom.json")).unwrap();
    assert!(data.contains("loom optimize c.wasm"), "the command block is extracted into the data file");
    write(&r, "content/blog/a.md", "+++\ntitle = \"a\"\n+++\n{{< extref target=\"extref://loom/how-to/optimize#run\" />}}\n");
    write(&r, "content/learn/optimize.md", &exercise("how-to/optimize", "optimize", ""));
    let o = tool(&r, None, "check");
    ok(&o);
    assert!(out(&o).contains("1 links, 1 exercises checked"), "{}", out(&o));
}

#[test]
fn fetch_over_http_too() {
    let base = fixtures();
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            match std::fs::read(base.join(path.trim_start_matches('/'))) {
                Ok(b) => {
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len());
                    let _ = s.write_all(&b);
                }
                Err(_) => {
                    let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                }
            }
        }
    });
    let r = site("http", PIN);
    let o = Command::new(env!("CARGO_BIN_EXE_docs-pins"))
        .args(["--root"])
        .arg(&r)
        .args(["--base-url", &format!("http://127.0.0.1:{port}"), "fetch"])
        .output()
        .unwrap();
    ok(&o);
    assert!(r.join("data/docs/loom.json").exists());
}

#[test]
fn empty_pins_and_no_extref_pass() {
    let r = scratch("empty");
    write(&r, "data/docs-pins.toml", "# nothing pinned yet\n");
    write(&r, "content/a.md", "+++\ntitle = \"a\"\n+++\nplain text\n");
    ok(&tool(&r, None, "fetch"));
    let o = tool(&r, None, "check");
    ok(&o);
    assert!(out(&o).contains("0 links, 0 exercises checked"));
}

#[test]
fn wrong_pin_fails() {
    let r = site("wrongpin", &"0".repeat(64));
    let o = tool(&r, Some(&fixtures()), "fetch");
    fails(&o, "the pin says");
    assert!(!r.join("data/docs/loom.json").exists(), "nothing is written on a mismatch");
}

#[test]
fn inventory_tampered_after_pinning_fails() {
    let s = scratch("serve-inv");
    copy_dir(&fixtures(), &s);
    let inv = s.join(format!("loom/{TAG}/docs-inventory.json"));
    let t = std::fs::read_to_string(&inv).unwrap().replace("Optimize a module", "Optimise a module");
    std::fs::write(&inv, t).unwrap();
    fails(&tool(&site("tinv", PIN), Some(&s), "fetch"), "the pin says");
}

#[test]
fn sha256sums_disagreeing_with_the_pin_fails() {
    let s = scratch("serve-sums");
    copy_dir(&fixtures(), &s);
    let sums = s.join(format!("loom/{TAG}/SHA256SUMS.txt"));
    let t = std::fs::read_to_string(&sums).unwrap().replace(PIN, &"1".repeat(64));
    std::fs::write(&sums, t).unwrap();
    fails(&tool(&site("sums", PIN), Some(&s), "fetch"), "SHA256SUMS.txt lists docs-inventory.json as");
}

#[test]
fn sha256sums_with_a_dot_slash_name_is_accepted() {
    // loom v1.6.0's release writes `sha256sum ./*`.
    let s = scratch("serve-dotslash");
    copy_dir(&fixtures(), &s);
    let sums = s.join(format!("loom/{TAG}/SHA256SUMS.txt"));
    let t = std::fs::read_to_string(&sums).unwrap().replace("  docs-inventory.json", "  ./docs-inventory.json");
    assert!(t.contains("./docs-inventory.json"));
    std::fs::write(&sums, t).unwrap();
    ok(&tool(&site("dotslash", PIN), Some(&s), "fetch"));
}

#[test]
fn sha256sums_with_a_deeper_path_fails() {
    let s = scratch("serve-subdir");
    copy_dir(&fixtures(), &s);
    let sums = s.join(format!("loom/{TAG}/SHA256SUMS.txt"));
    let t = std::fs::read_to_string(&sums).unwrap().replace("  docs-inventory.json", "  ./dist/docs-inventory.json");
    std::fs::write(&sums, t).unwrap();
    fails(&tool(&site("subdir", PIN), Some(&s), "fetch"), "no line for docs-inventory.json");
}

#[test]
fn sha256sums_without_the_inventory_fails() {
    let s = scratch("serve-nosum");
    copy_dir(&fixtures(), &s);
    std::fs::write(s.join(format!("loom/{TAG}/SHA256SUMS.txt")), format!("{}  other.tar.gz\n", "2".repeat(64))).unwrap();
    fails(&tool(&site("nosum", PIN), Some(&s), "fetch"), "no line for docs-inventory.json");
}

#[test]
fn tampered_page_fails() {
    let s = scratch("serve-page");
    copy_dir(&fixtures(), &s);
    let page = s.join(format!("loom/{TAG}/docs/how-to/optimize.md"));
    let t = std::fs::read_to_string(&page).unwrap().replace("loom optimize c.wasm", "loom optimize c.wasm --evil");
    std::fs::write(&page, t).unwrap();
    let r = site("tpage", PIN);
    fails(&tool(&r, Some(&s), "fetch"), "page how-to/optimize");
    assert!(!r.join("data/docs/loom.json").exists());
}

#[test]
fn missing_page_fails() {
    let s = scratch("serve-missing");
    copy_dir(&fixtures(), &s);
    std::fs::remove_file(s.join(format!("loom/{TAG}/docs/how-to/optimize.md"))).unwrap();
    assert_eq!(tool(&site("missing", PIN), Some(&s), "fetch").status.code(), Some(1));
}

// ─── check ───────────────────────────────────────────────────────────────

fn link_site(name: &str, target: &str) -> PathBuf {
    let r = fetched(name);
    write(&r, "content/a.md", &format!("+++\ntitle = \"a\"\n+++\nline two\n{{{{< extref target=\"{target}\" />}}}}\n"));
    r
}

#[test]
fn unknown_repo_fails() {
    fails(&tool(&link_site("urepo", "extref://nope/how-to/optimize"), None, "check"), "content/a.md:5: unknown repo \"nope\"");
}

#[test]
fn unknown_page_id_fails() {
    fails(&tool(&link_site("upage", "extref://loom/how-to/nothing"), None, "check"), "content/a.md:5: unknown page id \"how-to/nothing\"");
}

#[test]
fn unknown_anchor_fails() {
    fails(&tool(&link_site("uanchor", "extref://loom/how-to/optimize#nowhere"), None, "check"), "content/a.md:5: unknown anchor #nowhere");
}

#[test]
fn known_anchor_passes() {
    ok(&tool(&link_site("kanchor", "extref://loom/how-to/optimize#check-the-result"), None, "check"));
}

#[test]
fn bare_markdown_link_fails() {
    let r = fetched("bare");
    write(&r, "content/a.md", "+++\ntitle = \"a\"\n+++\nsee [loom](extref://loom/how-to/optimize)\n");
    fails(&tool(&r, None, "check"), "content/a.md:4: bare extref:// link; use the extref shortcode");
}

#[test]
fn unknown_snippet_fails() {
    let r = fetched("usnip");
    write(&r, "content/learn/x.md", &exercise("how-to/optimize", "made-up", ""));
    fails(&tool(&r, None, "check"), "snippet \"made-up\" is not listed by loom/how-to/optimize");
}

#[test]
fn snippet_without_marker_fails() {
    let r = fetched("nomarker");
    write(&r, "content/learn/x.md", &exercise("how-to/nomarker", "ghost", ""));
    fails(&tool(&r, None, "check"), "has no `<!-- snippet:ghost command -->` block");
}

#[test]
fn exercise_with_unknown_page_fails() {
    let r = fetched("expage");
    write(&r, "content/learn/x.md", &exercise("how-to/gone", "optimize", ""));
    fails(&tool(&r, None, "check"), "unknown page id \"how-to/gone\"");
}

#[test]
fn exercise_with_unpinned_repo_fails() {
    let r = fetched("exrepo");
    write(&r, "content/learn/x.md", &exercise("how-to/optimize", "optimize", "").replace("repo = \"loom\"", "repo = \"meld\""));
    fails(&tool(&r, None, "check"), "unknown repo \"meld\"");
}

#[test]
fn after_unknown_and_cycles_fail() {
    let r = fetched("after");
    write(&r, "content/learn/a.md", &exercise("how-to/optimize", "optimize", "\"ghost\""));
    fails(&tool(&r, None, "check"), "after names unknown exercise \"ghost\"");

    let r = fetched("cycle");
    write(&r, "content/learn/a.md", &exercise("how-to/optimize", "optimize", "\"b\""));
    write(&r, "content/learn/b.md", &exercise("how-to/optimize", "optimize", "\"a\""));
    fails(&tool(&r, None, "check"), "in a cycle: a -> b -> a");

    let r = fetched("chain");
    write(&r, "content/learn/a.md", &exercise("how-to/optimize", "optimize", ""));
    write(&r, "content/learn/b.md", &exercise("how-to/optimize", "optimize", "\"a\""));
    ok(&tool(&r, None, "check"));
}

#[test]
fn drafts_are_skipped_and_listed() {
    let r = scratch("drafts");
    write(&r, "data/docs-pins.toml", "");
    write(&r, "content/learn/_index.md", "+++\ntitle = \"Learn\"\ndraft = true\n+++\n");
    write(&r, "content/learn/a.md", &exercise("how-to/optimize", "optimize", "").replace("title = \"x\"\n", "title = \"x\"\ndraft = true\n"));
    write(&r, "content/b.md", "+++\ntitle = \"b\"\ndraft = true\n+++\n{{< extref target=\"extref://nope/x\" />}}\n");
    let o = tool(&r, None, "check");
    ok(&o);
    assert!(out(&o).contains("skipped (draft): 3"), "{}", out(&o));
}

#[test]
fn stale_or_tampered_data_fails() {
    let r = fetched("stale");
    let p = r.join("data/docs/loom.json");
    let t = std::fs::read_to_string(&p).unwrap().replace("loom optimize c.wasm", "loom optimize c.wasm --evil");
    std::fs::write(&p, t).unwrap();
    fails(&tool(&r, None, "check"), "no longer hashes to the inventory's sha256");

    let r = fetched("nodata");
    std::fs::remove_dir_all(r.join("data/docs")).unwrap();
    fails(&tool(&r, None, "check"), "run `docs-pins fetch`");

    let r = fetched("repin");
    write(&r, "data/docs-pins.toml", &pins_toml(&"3".repeat(64)));
    fails(&tool(&r, None, "check"), "but the pin is");
}

#[test]
fn every_form_but_the_component_target_fails() {
    for (name, body) in [
        ("refstyle", "[x]: extref://loom/how-to/optimize\n"),
        ("autolink", "see <extref://loom/how-to/optimize>\n"),
        ("prose", "the link is extref://loom/how-to/optimize today\n"),
        ("html", "<a href=\"extref://loom/how-to/optimize\">x</a>\n"),
    ] {
        let r = fetched(name);
        write(&r, "content/a.md", &format!("+++\ntitle = \"a\"\n+++\n{body}"));
        fails(&tool(&r, None, "check"), "content/a.md:4: bare extref:// link; use the extref shortcode");
    }
}

#[test]
fn stored_anchors_edited_by_hand_fail() {
    // The copy under "pages" is what the templates read; the inventory keeps
    // the original. Editing one of them must not go unnoticed.
    let r = fetched("anchors");
    let p = r.join("data/docs/loom.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    v["pages"]["how-to/optimize"]["anchors"].as_array_mut().unwrap().push("invented".into());
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    fails(&tool(&r, None, "check"), "stored title, path or anchors differ from the inventory");
}

#[test]
fn unpinned_data_file_fails() {
    let r = fetched("unpinned");
    write(&r, "data/docs-pins.toml", "");
    fails(&tool(&r, None, "check"), "no pin for repo loom");
}

// ─── expect: the gold check's line must come from the pinned output ─────

fn expect_site(name: &str, expect: &str) -> PathBuf {
    let r = fetched(name);
    write(&r, "content/learn/optimize.md", &exercise_expecting("how-to/optimize", "optimize", "", expect));
    r
}

#[test]
fn expect_found_in_the_pinned_output_passes() {
    ok(&tool(&expect_site("expect-ok", &format!("expect = \"{EXPECT}\"\n")), None, "check"));
    // Surrounding whitespace on either side does not matter.
    ok(&tool(&expect_site("expect-trim", &format!("expect = \"  {EXPECT} \"\n")), None, "check"));
}

#[test]
fn wrong_expect_fails() {
    // Negative control: one character off the pinned line.
    let o = tool(&expect_site("expect-wrong", "expect = \"✓ Optimized in <n> s\"\n"), None, "check");
    fails(&o, "content/learn/optimize.md:9: expect \"✓ Optimized in <n> s\" does not occur in the pinned output of loom/how-to/optimize snippet \"optimize\"");
}

#[test]
fn expect_must_be_a_whole_line() {
    // A fragment of a line is not the line.
    fails(&tool(&expect_site("expect-part", "expect = \"Optimized in\"\n"), None, "check"), "does not occur in the pinned output");
}

#[test]
fn missing_or_malformed_expect_fails() {
    fails(&tool(&expect_site("expect-none", ""), None, "check"), "[extra.exercise] needs `expect`");
    fails(&tool(&expect_site("expect-blank", "expect = \"  \"\n"), None, "check"), "`expect` must be one non-empty line");
    fails(&tool(&expect_site("expect-two", "expect = \"a\\nb\"\n"), None, "check"), "`expect` must be one non-empty line");
    fails(&tool(&expect_site("expect-num", "expect = 3\n"), None, "check"), "`expect` must be a string");
    fails(&tool(&expect_site("expect-how", &format!("expect = \"{EXPECT}\"\nexpect_match = \"fuzzy\"\n")), None, "check"), "`expect_match` must be \"exact\" or \"regex\"");
}

#[test]
fn expect_regex_matches_a_whole_line() {
    let re = |name: &str, pat: &str| expect_site(name, &format!("expect = '{pat}'\nexpect_match = \"regex\"\n"));
    ok(&tool(&re("re-ok", r"✓ Optimized in \S+ ms"), None, "check"));
    // Negative controls: no line matches; a partial match is not a whole line; a bad pattern.
    fails(&tool(&re("re-wrong", r"✗ Failed in \S+ ms"), None, "check"), "expect regex");
    fails(&tool(&re("re-part", r"Optimized"), None, "check"), "does not occur in the pinned output");
    fails(&tool(&re("re-bad", r"✓ (Optimized"), None, "check"), "`expect` is not a valid regex");
}

#[test]
fn expect_without_an_output_block_fails() {
    // The nomarker page lists a snippet with no blocks at all.
    let r = fetched("expect-noout");
    write(&r, "content/learn/x.md", &exercise("how-to/nomarker", "ghost", ""));
    fails(&tool(&r, None, "check"), "so `expect` cannot be checked against the pinned output");
}
