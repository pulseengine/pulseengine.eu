//! The built binary, run as CI runs it, over the self-test's fixture site:
//! clean passes; each planted fault (leftover shortcode, deny-list hit, and
//! the rest of selftest::CASES) fails with exit 1 and the expected message;
//! removing it passes again.

use site_agent::selftest::{temp_root, write_fixture, CASES};
use std::fs;
use std::path::Path;
use std::process::Command;

fn run(root: &Path, cmd: &str) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_site-agent"))
        .arg(cmd)
        .arg("--site")
        .arg(root.join("public"))
        .arg("--content")
        .arg(root.join("content"))
        .arg("--config")
        .arg(root.join("config.toml"))
        .arg("--deny-list")
        .arg(root.join("deny.txt"))
        .output()
        .expect("run site-agent");
    let text =
        String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
    (o.status.code().unwrap_or(-1), text)
}

#[test]
fn planted_faults_fail_and_removal_passes() {
    let root = temp_root("itest");
    write_fixture(&root);
    let (code, log) = run(&root, "all");
    assert_eq!(code, 0, "clean fixture must pass:\n{}", log);
    println!("{}", log.trim());

    for c in CASES {
        let path = root.join(c.file);
        let before = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{}{}", before, c.plant)).unwrap();
        let (code, log) = run(&root, "validate");
        assert_eq!(code, 1, "planted {} must fail:\n{}", c.name, log);
        assert!(
            log.contains(c.expect),
            "planted {}: expected `{}` in:\n{}",
            c.name,
            c.expect,
            log
        );
        println!("planted {}: exit 1, `{}`", c.name, c.expect);
        fs::write(&path, &before).unwrap();
        let (code, log) = run(&root, "validate");
        assert_eq!(code, 0, "removed {} must pass:\n{}", c.name, log);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn deny_list_hits_never_echo_the_pattern_or_the_text() {
    let root = temp_root("itest-quiet");
    write_fixture(&root);
    assert_eq!(run(&root, "all").0, 0);
    let p = root.join("public/about/index.md");
    let before = fs::read_to_string(&p).unwrap();
    fs::write(&p, format!("{}\nhost 192.168.200.7 here\n", before)).unwrap();
    let (code, log) = run(&root, "validate");
    assert_eq!(code, 1, "{}", log);
    assert!(
        !log.contains("192.168"),
        "the log must not repeat the hit or the pattern:\n{}",
        log
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn bad_deny_list_is_a_usage_error_before_anything_is_written() {
    let root = temp_root("itest-badlist");
    write_fixture(&root);
    fs::write(root.join("deny.txt"), "(unclosed\n").unwrap();
    let (code, log) = run(&root, "all");
    assert_eq!(code, 2, "{}", log);
    assert!(
        log.contains("line 1 is not a valid regular expression"),
        "{}",
        log
    );
    assert!(!log.contains("(unclosed"), "{}", log);
    assert!(!root.join("public/llms.txt").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn self_test_passes() {
    let o = Command::new(env!("CARGO_BIN_EXE_site-agent"))
        .arg("--self-test")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{}", text);
    assert!(!text.contains("FAIL"), "{}", text);
}

#[test]
fn llms_ctx_missing_or_leaking_optional_fails() {
    let root = temp_root("itest-ctx");
    write_fixture(&root);
    assert_eq!(run(&root, "all").0, 0);
    let ctx = root.join("public/llms-ctx.txt");
    let text = fs::read_to_string(&ctx).unwrap();
    assert!(
        !text.contains("/docs/guide/index.md"),
        "an Optional doc is in llms-ctx.txt:\n{}",
        text
    );
    assert!(fs::read_to_string(root.join("public/llms-ctx-full.txt"))
        .unwrap()
        .contains("url=\"https://example.org/docs/guide/index.md\">"));

    // A missing file fails.
    fs::remove_file(&ctx).unwrap();
    let (code, log) = run(&root, "validate");
    assert_eq!(code, 1, "{}", log);
    assert!(log.contains("llms-ctx.txt is missing"), "{}", log);
    println!("removed llms-ctx.txt: exit 1");

    // An Optional doc inside llms-ctx.txt fails, before </project> too.
    let leaked = text.replace(
        "</project>\n",
        "<doc title=\"Guide\" url=\"https://example.org/docs/guide/index.md\">\nA guide.\n</doc>\n</project>\n",
    );
    fs::write(&ctx, leaked).unwrap();
    let (code, log) = run(&root, "validate");
    assert_eq!(code, 1, "{}", log);
    assert!(
        log.contains("llms-ctx.txt carries /docs/guide/, which llms.txt lists under ## Optional"),
        "{}",
        log
    );
    println!("leaked an Optional doc into llms-ctx.txt: exit 1");

    fs::write(&ctx, &text).unwrap();
    let (code, log) = run(&root, "validate");
    assert_eq!(code, 0, "restored must pass:\n{}", log);
    let _ = fs::remove_dir_all(&root);
}
