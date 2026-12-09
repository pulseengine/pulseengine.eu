//! Command line. Exit codes: 0 clean, 1 validation failures, 2 usage or I/O
//! error.

use crate::{api, llms, model, selftest, twin, validate};
use std::path::PathBuf;

pub const USAGE: &str = "\
site-agent: the agent-readable surface of the site, built after `zola build`.

usage: site-agent <command> [options]
       site-agent --self-test | --version | --help

commands (run in this order; `all` runs the four):
  twin       write a markdown twin at <page path>index.md for every published page
  index      write each page's data-agent-file blocks next to it (for
             example learn/learn.json), then api/pages.json, api/posts.json
             and api/index.json
  llms       write llms.txt, llms-full.txt, llms-ctx.txt and llms-ctx-full.txt
             (reads the twins)
  validate   fail if a page lacks a twin, a link or JSON file is broken, a twin
             still holds shortcode syntax, or a deny-list pattern matches
  all        twin, index, llms, then validate

options:
  --site DIR         built site (default: public)
  --content DIR      markdown sources (default: content)
  --config FILE      Zola config (default: config.toml)
  --deny-list FILE   regular expressions, one per line (# comments); repeatable
";

struct Opts {
    site: PathBuf,
    content: PathBuf,
    config: PathBuf,
    deny: Vec<PathBuf>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        site: "public".into(),
        content: "content".into(),
        config: "config.toml".into(),
        deny: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let val = args
            .get(i + 1)
            .ok_or_else(|| format!("{} needs a value", flag))?;
        match flag {
            "--site" => o.site = val.into(),
            "--content" => o.content = val.into(),
            "--config" => o.config = val.into(),
            "--deny-list" => o.deny.push(val.into()),
            _ => return Err(format!("unknown option {}", flag)),
        }
        i += 2;
    }
    Ok(o)
}

/// Runs a command; messages go to `out` (stdout) and `err` (stderr).
pub fn run(argv: &[String], out: &mut String, err: &mut String) -> i32 {
    let Some(cmd) = argv.first() else {
        err.push_str(USAGE);
        return 2;
    };
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            out.push_str(USAGE);
            return 0;
        }
        "-V" | "--version" => {
            out.push_str(&format!("site-agent {}\n", env!("CARGO_PKG_VERSION")));
            return 0;
        }
        "--self-test" => return selftest::run(out),
        "twin" | "index" | "llms" | "validate" | "all" => {}
        other => {
            err.push_str(&format!("unknown command {}\n\n{}", other, USAGE));
            return 2;
        }
    }
    let o = match parse(&argv[1..]) {
        Ok(o) => o,
        Err(e) => {
            err.push_str(&format!("site-agent: {}\n", e));
            return 2;
        }
    };
    match steps(cmd, &o, out) {
        Ok(code) => code,
        Err(e) => {
            err.push_str(&format!("site-agent: {}\n", e));
            2
        }
    }
}

fn steps(cmd: &str, o: &Opts, out: &mut String) -> Result<i32, String> {
    if !o.site.is_dir() {
        return Err(format!(
            "{} not found: run `zola build` first",
            o.site.display()
        ));
    }
    // Deny lists are read first, so a bad list fails before anything is written.
    let lists = o
        .deny
        .iter()
        .map(|p| validate::read_deny_list(p))
        .collect::<Result<Vec<_>, _>>()?;
    let content = model::load(&o.content, &o.config)?;
    let all = cmd == "all";
    if all || cmd == "twin" {
        let (n, warnings) = twin::write_all(&content, &o.site)?;
        for w in &warnings {
            out.push_str(&format!("warning: {}\n", w));
        }
        out.push_str(&format!("twin: {} markdown twins written\n", n));
    }
    if all || cmd == "index" {
        let agent = api::write_agent_files(&o.site)?;
        if !agent.is_empty() {
            out.push_str(&format!("index: wrote {} from page data\n", agent.join(", ")));
        }
        let files = api::write(&content, &o.site)?;
        out.push_str(&format!("index: wrote {}\n", files.join(", ")));
    }
    if all || cmd == "llms" {
        let [a, b, c, d] = llms::write(&content, &o.site)?;
        out.push_str(&format!(
            "llms: llms.txt {} bytes, llms-full.txt {} bytes, {} {} bytes, {} {} bytes\n",
            a,
            b,
            llms::CTX,
            c,
            llms::CTX_FULL,
            d
        ));
    }
    if all || cmd == "validate" {
        let r = validate::run(&content, &o.site, &lists);
        for f in &r.failures {
            out.push_str(&format!("FAIL {}\n", f));
        }
        out.push_str(&format!(
            "validate: {} pages, {} twins, {} HTML files, {} links checked, {} JSON-LD blocks, {} deny patterns over {} files: {}\n",
            r.pages,
            r.twins,
            r.html_files,
            r.links_checked,
            r.json_ld_blocks,
            r.deny_patterns,
            r.files_scanned,
            if r.failures.is_empty() { "ok".to_string() } else { format!("{} failures", r.failures.len()) }
        ));
        if !r.failures.is_empty() {
            return Ok(1);
        }
    }
    Ok(0)
}
