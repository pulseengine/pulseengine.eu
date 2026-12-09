//! `--self-test`: a small site written to a temporary directory, run through
//! twin, index, llms and validate. The clean run must pass; then each planted
//! fault must make `validate` fail with the expected message, and removing
//! it must make it pass again. A check that cannot go red is not a check.

use crate::cli;
use std::fs;
use std::path::{Path, PathBuf};

pub const DENY: &str = "# private-network addresses\n\\b192\\.168\\.\\d{1,3}\\.\\d{1,3}\\b\n";

fn page(alt: Option<&str>, main: &str) -> String {
    let link = alt
        .map(|a| format!("<link title=x href={} rel=alternate type=text/markdown>", a))
        .unwrap_or_default();
    format!(
        "<!doctype html><html><head>{}<script type=application/ld+json>{{\"@type\":\"WebPage\"}}</script></head>\
<body><a href=/ class=site-logo>Site</a><main id=main-content>{}</main></body></html>",
        link, main
    )
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// Writes the fixture site (config.toml, content/, public/) under `root`.
pub fn write_fixture(root: &Path) {
    put(root, "config.toml", "base_url = \"https://example.org\"\ntitle = \"Example\"\ndescription = \"A fixture site.\"\n");
    put(
        root,
        "content/_index.md",
        "+++\ntitle = \"Example\"\ndescription = \"Home.\"\ntemplate = \"index.html\"\n+++\n",
    );
    put(
        root,
        "content/about.md",
        "+++\ntitle = \"About\"\ndescription = \"About us.\"\n+++\nSee the [first post](@/blog/2026-01-02-first-v1.0.md).\n",
    );
    put(
        root,
        "content/blog/_index.md",
        "+++\ntitle = \"Blog\"\ndescription = \"Posts.\"\ntemplate = \"blog.html\"\npage_template = \"blog-page.html\"\nsort_by = \"date\"\n+++\n",
    );
    put(
        root,
        "content/blog/2026-01-02-first-v1.0.md",
        "+++\ntitle = \"First v1.0\"\ndescription = \"The first post.\"\ndate = 2026-01-02\n[taxonomies]\ntags = [\"news\"]\n+++\n\
Intro.\n\n{% <note kind=\"tip\"> %}\nA tip.\n{% </note> %}\n\n{% <mermaid> %}\ngraph LR\n  A --> B\n{% </mermaid> %}\n\nBack to [about](@/about.md).\n",
    );
    put(
        root,
        "content/blog/2026-01-03-draft.md",
        "+++\ntitle = \"Draft\"\ndescription = \"Not yet.\"\ndate = 2026-01-03\ndraft = true\n+++\nUnpublished.\n",
    );
    put(
        root,
        "public/index.html",
        &page(
            Some("/index.md"),
            "<h1>Example</h1><p>Evidence: <strong>3</strong> checks.</p>",
        ),
    );
    put(
        root,
        "public/about/index.html",
        &page(Some("/about/index.md"), "<p>About</p>"),
    );
    put(
        root,
        "public/blog/index.html",
        &page(Some("/blog/index.md"), "<p>Blog</p>"),
    );
    put(
        root,
        "public/blog/first-v1-0/index.html",
        &page(Some("/blog/first-v1-0/index.md"), "<p>First</p>"),
    );
    // An area llms.txt lists under `## Optional` (llms::OPTIONAL_AREAS), so
    // llms-ctx.txt has something it must leave out.
    put(
        root,
        "content/docs/_index.md",
        "+++\ntitle = \"Docs\"\ndescription = \"Reference.\"\n+++\nThe docs.\n",
    );
    put(
        root,
        "content/docs/guide.md",
        "+++\ntitle = \"Guide\"\ndescription = \"The guide.\"\n+++\nA guide.\n",
    );
    put(
        root,
        "public/docs/index.html",
        &page(Some("/docs/index.md"), "<p>Docs</p>"),
    );
    // A page that renders data for agents (data-agent-file), as /learn/ does.
    put(
        root,
        "public/docs/guide/index.html",
        &(page(Some("/docs/guide/index.md"), "<p>Guide</p>")
            + "<script type=application/json data-agent-file=guide.json>{\"steps\": [\"a<b\"]}</script>"),
    );
    put(root, "public/tags/index.html", &page(None, "<p>Tags</p>"));
    put(
        root,
        "public/old/index.html",
        "<!doctype html><meta http-equiv=refresh content=\"0; url=/about/\">",
    );
    put(root, "public/atom.xml", "<feed/>");
    put(root, "deny.txt", DENY);
}

pub fn temp_root(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!(
        "site-agent-{}-{}-{}",
        tag,
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&p).unwrap();
    p
}

fn args(root: &Path, cmd: &str) -> Vec<String> {
    let s = |p: &str| root.join(p).to_string_lossy().into_owned();
    vec![
        cmd.into(),
        "--site".into(),
        s("public"),
        "--content".into(),
        s("content"),
        "--config".into(),
        s("config.toml"),
        "--deny-list".into(),
        s("deny.txt"),
    ]
}

fn invoke(root: &Path, cmd: &str) -> (i32, String) {
    let mut out = String::new();
    let mut err = String::new();
    let code = cli::run(&args(root, cmd), &mut out, &mut err);
    (code, out + &err)
}

pub struct Case {
    pub name: &'static str,
    pub file: &'static str,
    pub plant: &'static str,
    pub expect: &'static str,
}

/// Faults planted into a built fixture, each appended to one file.
pub const CASES: &[Case] = &[
    Case {
        name: "leftover shortcode in a twin",
        file: "public/blog/first-v1-0/index.md",
        plant: "\n{% <note kind=\"tip\"> %}left behind{% </note> %}\n",
        expect: "shortcode syntax",
    },
    Case {
        name: "deny-list hit in a twin",
        file: "public/about/index.md",
        plant: "\nReach the box at 192.168.17.4.\n",
        expect: "matches pattern 1 of deny list deny.txt",
    },
    Case {
        name: "deny-list hit in llms.txt",
        file: "public/llms.txt",
        plant: "\n- [x](http://192.168.0.1/)\n",
        expect: "llms.txt:",
    },
    Case {
        name: "a data-agent-file block that does not parse",
        file: "public/about/index.html",
        plant: "<script type=application/json data-agent-file=about.json>{\"a\":}</script>",
        expect: "agent data block about.json does not parse",
    },
    Case {
        name: "a data-agent-file edited by hand, not written from its block",
        file: "public/docs/guide/guide.json",
        plant: "{}",
        expect: "docs/guide/guide.json does not match the data-agent-file block in docs/guide/index.html",
    },
    Case {
        name: "broken JSON-LD on a page",
        file: "public/about/index.html",
        plant: "<script type=application/ld+json>{\"@type\":}</script>",
        expect: "JSON-LD block does not parse",
    },
    Case {
        name: "an Optional doc leaking into llms-ctx.txt",
        file: "public/llms-ctx.txt",
        plant: "\n<doc title=\"Guide\" url=\"https://example.org/docs/guide/index.md\">\nA guide.\n</doc>\n",
        expect: "llms-ctx.txt carries /docs/guide/, which llms.txt lists under ## Optional",
    },
    Case {
        name: "an H3 in llms.txt",
        file: "public/llms.txt",
        plant: "\n### Extra\n",
        expect: "heading deeper than H2",
    },
    Case {
        name: "a link target twice in llms.txt",
        file: "public/llms.txt",
        plant: "\n- [Blog again](https://example.org/blog/index.md)\n",
        expect: "links to https://example.org/blog/index.md again",
    },
    Case {
        name: "llms.txt links to a missing file",
        file: "public/llms.txt",
        plant: "\n- [gone](https://example.org/gone/index.md)\n",
        expect: "links to /gone/index.md, which is not in the build",
    },
];

/// Runs the self-test, printing one line per check; 0 when every check
/// behaved as expected.
pub fn run(out: &mut String) -> i32 {
    let root = temp_root("selftest");
    write_fixture(&root);
    let mut bad = 0;
    let mut check = |ok: bool, what: &str, detail: &str, out: &mut String| {
        if ok {
            out.push_str(&format!("ok   {}\n", what));
        } else {
            bad += 1;
            out.push_str(&format!("FAIL {}\n{}\n", what, detail));
        }
    };

    let (code, log) = invoke(&root, "all");
    check(
        code == 0,
        "clean fixture: twin, index, llms and validate pass",
        &log,
        out,
    );

    let twin = fs::read_to_string(root.join("public/blog/first-v1-0/index.md")).unwrap_or_default();
    check(
        twin.contains("```mermaid\ngraph LR") && twin.contains("> [!TIP]") && !twin.contains("{%"),
        "shortcodes become markdown (mermaid fence, tip alert)",
        &twin,
        out,
    );
    check(
        twin.contains("canonical_url: \"https://example.org/blog/first-v1-0/\"")
            && twin.contains("date: 2026-01-02"),
        "twin front matter carries the canonical URL and date",
        &twin,
        out,
    );
    check(
        twin.contains("[about](https://example.org/about/)"),
        "@/ links resolve to canonical URLs",
        &twin,
        out,
    );
    check(
        !root.join("public/blog/draft/index.md").exists(),
        "a draft gets no twin",
        "",
        out,
    );
    let home = fs::read_to_string(root.join("public/index.md")).unwrap_or_default();
    check(
        home.contains("Evidence: **3** checks.") && home.contains("## In this section"),
        "a data-drawn page's twin is its rendered text, plus the section list",
        &home,
        out,
    );
    let guide = fs::read_to_string(root.join("public/docs/guide/guide.json")).unwrap_or_default();
    check(
        guide.contains("\"a<b\""),
        "index writes a data-agent-file block next to its page, as JSON",
        &guide,
        out,
    );
    let llms = fs::read_to_string(root.join("public/llms.txt")).unwrap_or_default();
    check(
        llms.starts_with("# Example\n\n> A fixture site.")
            && llms.contains("- [First v1.0](https://example.org/blog/first-v1-0/index.md): 2026-01-02. The first post."),
        "llms.txt: H1, summary, and links to the twins with notes",
        &llms,
        out,
    );

    for c in CASES {
        let path = root.join(c.file);
        let before = fs::read_to_string(&path).unwrap_or_default();
        fs::write(&path, format!("{}{}", before, c.plant)).unwrap();
        let (code, log) = invoke(&root, "validate");
        check(
            code == 1 && log.contains(c.expect),
            &format!("planted {}: validate fails", c.name),
            &log,
            out,
        );
        fs::write(&path, &before).unwrap();
        let (code, log) = invoke(&root, "validate");
        check(
            code == 0,
            &format!("removed {}: validate passes", c.name),
            &log,
            out,
        );
    }

    // Structural faults: a missing twin, and a site page with no twin link.
    let twin_path = root.join("public/about/index.md");
    let saved = fs::read_to_string(&twin_path).unwrap_or_default();
    fs::remove_file(&twin_path).ok();
    let (code, log) = invoke(&root, "validate");
    check(
        code == 1 && log.contains("has no markdown twin"),
        "planted a missing twin: validate fails",
        &log,
        out,
    );
    fs::write(&twin_path, saved).unwrap();
    put(
        &root,
        "public/orphan/index.html",
        &page(None, "<p>Orphan</p>"),
    );
    let (code, log) = invoke(&root, "validate");
    check(
        code == 1 && log.contains("orphan/index.html: site page without a markdown twin"),
        "planted a site page without a twin link: validate fails",
        &log,
        out,
    );
    fs::remove_dir_all(root.join("public/orphan")).ok();
    let (code, log) = invoke(&root, "validate");
    check(code == 0, "removed both: validate passes", &log, out);

    // llms-ctx files: the right docs on each side of `## Optional`, and a
    // missing file fails.
    let ctx = fs::read_to_string(root.join("public/llms-ctx.txt")).unwrap_or_default();
    let full = fs::read_to_string(root.join("public/llms-ctx-full.txt")).unwrap_or_default();
    let guide = "url=\"https://example.org/docs/guide/index.md\">";
    check(
        ctx.starts_with("<project title=\"Example\" summary=\"A fixture site.\">\n# Example\n")
            && ctx.contains(
                "<doc title=\"First v1.0\" url=\"https://example.org/blog/first-v1-0/index.md\">\n",
            )
            && !ctx.contains(guide)
            && full.contains(guide)
            && ctx.trim_end().ends_with("</project>"),
        "llms-ctx.txt: llms_txt2ctx shape, Optional left out; llms-ctx-full.txt includes it",
        &format!("{}\n---\n{}", ctx, full),
        out,
    );
    for (name, expect) in [
        ("llms-ctx.txt", "llms-ctx.txt is missing"),
        ("llms-ctx-full.txt", "llms-ctx-full.txt is missing"),
    ] {
        let p = root.join("public").join(name);
        let saved = fs::read_to_string(&p).unwrap_or_default();
        fs::remove_file(&p).ok();
        let (code, log) = invoke(&root, "validate");
        check(
            code == 1 && log.contains(expect),
            &format!("planted a missing {}: validate fails", name),
            &log,
            out,
        );
        fs::write(&p, saved).unwrap();
    }
    let p = root.join("public/llms-ctx-full.txt");
    let saved = fs::read_to_string(&p).unwrap_or_default();
    let start = saved.find("<doc title=\"Guide\"").unwrap_or(0);
    let end = saved[start..]
        .find("</doc>\n")
        .map(|i| start + i + 7)
        .unwrap_or(start);
    fs::write(&p, format!("{}{}", &saved[..start], &saved[end..])).unwrap();
    let (code, log) = invoke(&root, "validate");
    check(
        code == 1 && log.contains("llms-ctx-full.txt carries /docs/guide/ 0 times, not once"),
        "planted an Optional doc dropped from llms-ctx-full.txt: validate fails",
        &log,
        out,
    );
    fs::write(&p, saved).unwrap();
    let (code, log) = invoke(&root, "validate");
    check(
        code == 0,
        "restored the llms-ctx files: validate passes",
        &log,
        out,
    );

    let _ = fs::remove_dir_all(&root);
    if bad == 0 {
        out.push_str("self-test: all checks behaved as expected\n");
        0
    } else {
        out.push_str(&format!(
            "self-test: {} checks did not behave as expected\n",
            bad
        ));
        1
    }
}
