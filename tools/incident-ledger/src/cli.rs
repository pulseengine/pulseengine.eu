//! The command line: incident-ledger.py's argparse surface for the offline
//! subcommands (check-ledger, trend, --self-test). `run` and `publish` need
//! GitHub and are not ported yet; they exit 2 and point at the script.

use crate::ledger::{check_entries, entries_of, load_ledger};
use crate::pyval::{item, py_str, Crash, V, INDENT1};
use crate::report::append_trend;
use std::path::{Path, PathBuf};

pub struct Out {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

impl Out {
    fn new() -> Out {
        Out { stdout: String::new(), stderr: String::new(), code: 0 }
    }
    fn out(&mut self, s: &str) {
        self.stdout.push_str(s);
        self.stdout.push('\n');
    }
    fn err(&mut self, s: &str) {
        self.stderr.push_str(s);
        self.stderr.push('\n');
    }
}

const PROG: &str = "incident-ledger.py";
const TOP_USAGE: &str = "usage: incident-ledger.py [-h] {run,check-ledger,trend,publish} ...";
const TOP_HELP: &str = "usage: incident-ledger.py [-h] {run,check-ledger,trend,publish} ...

Incident ledger: escape and catch rates per 100 merges, org-wide.

positional arguments:
  {run,check-ledger,trend,publish}

options:
  -h, --help            show this help message and exit
";
const CHECK_USAGE: &str = "usage: incident-ledger.py check-ledger [-h] [--ledger LEDGER]";
const CHECK_HELP: &str = "usage: incident-ledger.py check-ledger [-h] [--ledger LEDGER]

options:
  -h, --help       show this help message and exit
  --ledger LEDGER
";
const TREND_USAGE: &str = "usage: incident-ledger.py trend [-h] --run RUN [--out OUT]";
const TREND_HELP: &str = "usage: incident-ledger.py trend [-h] --run RUN [--out OUT]

options:
  -h, --help  show this help message and exit
  --run RUN   a run json made with --month
  --out OUT
";

/// The repository the defaults point into: like the script's ROOT (the
/// checkout it lives in), found upward from the binary, else from the cwd.
pub fn root() -> PathBuf {
    let has = |d: &Path| d.join("docs").join("incidents").is_dir();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.ancestors().skip(1).find(|d| has(d)) {
            return d.to_path_buf();
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(d) = cwd.ancestors().find(|d| has(d)) {
            return d.to_path_buf();
        }
        return cwd;
    }
    PathBuf::from(".")
}

fn usage_error(o: &mut Out, usage: &str, prog: &str, msg: &str) {
    o.err(usage);
    o.err(&format!("{}: error: {}", prog, msg));
    o.code = 2;
}

/// argparse for one subparser: long options with unique-prefix abbreviation,
/// `--opt value` and `--opt=value`; the last one given wins. Ok(None): help
/// was printed or an error was reported.
fn parse_sub(
    o: &mut Out,
    args: &[String],
    opts: &[&str],
    required: &[&str],
    usage: &str,
    help: &str,
    sub: &str,
) -> Option<Vec<(String, String)>> {
    let prog = format!("{} {}", PROG, sub);
    let mut got: Vec<(String, String)> = vec![];
    let mut extras: Vec<String> = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-h" {
            o.stdout.push_str(help);
            return None;
        }
        if a.starts_with("--") && a.len() > 2 {
            let (name, inline) = match a.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (a.clone(), None),
            };
            let all: Vec<&str> = std::iter::once("--help").chain(opts.iter().copied()).collect();
            let exact = all.iter().find(|x| **x == name);
            let cands: Vec<&&str> = all.iter().filter(|x| x.starts_with(&name)).collect();
            let hit = match (exact, cands.len()) {
                (Some(x), _) => Some(*x),
                (None, 1) => Some(*cands[0]),
                (None, 0) => None,
                (None, _) => {
                    let names: Vec<&str> = cands.iter().map(|x| **x).collect();
                    usage_error(
                        o,
                        usage,
                        &prog,
                        &format!("ambiguous option: {} could match {}", name, names.join(", ")),
                    );
                    return None;
                }
            };
            match hit {
                Some("--help") => {
                    o.stdout.push_str(help);
                    return None;
                }
                Some(opt) => {
                    let val = match inline {
                        Some(v) => v,
                        None => match args.get(i + 1) {
                            Some(v) if !(v.starts_with('-') && v.len() > 1) => {
                                i += 1;
                                v.clone()
                            }
                            _ => {
                                usage_error(o, usage, &prog, &format!("argument {}: expected one argument", opt));
                                return None;
                            }
                        },
                    };
                    got.retain(|(k, _)| k != opt);
                    got.push((opt.to_string(), val));
                }
                None => extras.push(a.clone()),
            }
        } else {
            extras.push(a.clone());
        }
        i += 1;
    }
    let missing: Vec<&str> = required.iter().copied().filter(|r| !got.iter().any(|(k, _)| k == r)).collect();
    if !missing.is_empty() {
        usage_error(o, usage, &prog, &format!("the following arguments are required: {}", missing.join(", ")));
        return None;
    }
    if !extras.is_empty() {
        usage_error(o, TOP_USAGE, PROG, &format!("unrecognized arguments: {}", extras.join(" ")));
        return None;
    }
    Some(got)
}

fn opt<'a>(got: &'a [(String, String)], k: &str) -> Option<&'a str> {
    got.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str())
}

fn check_ledger(o: &mut Out, ledger: &Path) -> Result<(), Crash> {
    let entries = entries_of(&load_ledger(ledger)?)?;
    let errs = check_entries(&entries)?;
    for e in &errs {
        o.err(&format!("ledger: {}", e));
    }
    if errs.is_empty() {
        let mut closed = 0;
        for e in &entries {
            if *item(e, "status")? == V::s("closed") {
                closed += 1;
            }
        }
        o.out(&format!("ledger: {} entries, {} closed, all well-formed", entries.len(), closed));
    }
    o.code = if errs.is_empty() { 0 } else { 1 };
    Ok(())
}

fn read_json(p: &Path) -> Result<V, Crash> {
    let text = std::fs::read_to_string(p).map_err(|e| Crash(format!("cannot read {}: {}", p.display(), e)))?;
    crate::json::loads(&text).map_err(|e| Crash(format!("JSONDecodeError: {}", e)))
}

fn trend(o: &mut Out, run: &Path, out: &Path) -> Result<(), Crash> {
    let res = read_json(run)?;
    let old = if out.exists() { read_json(out)? } else { V::Dict(vec![]) };
    let new = match append_trend(&old, &res)? {
        Ok(n) => n,
        Err(msg) => {
            o.err(&format!("incident-ledger trend: {}", msg));
            o.code = 1;
            return Ok(());
        }
    };
    let text = INDENT1.dumps(&new)? + "\n";
    std::fs::write(out, text).map_err(|e| Crash(format!("cannot write {}: {}", out.display(), e)))?;
    let month = py_str(item(item(&res, "window")?, "month")?);
    let n = crate::pyval::py_len(item(&new, "months")?)?;
    o.out(&format!("trend: added {} ({} months)", month, n));
    o.code = 0;
    Ok(())
}

/// Run the CLI. Err: where the script would die with a traceback (exit 1).
pub fn run(argv: &[String]) -> Result<Out, Crash> {
    let mut o = Out::new();
    if argv.iter().any(|a| a == "--self-test") {
        let (line, fails, code) = crate::selftest::self_test();
        for f in fails {
            o.err(&f);
        }
        o.out(&line);
        o.code = code;
        return Ok(o);
    }
    // the top-level parser: [-h] cmd ...
    let mut i = 0;
    while i < argv.len() && argv[i].starts_with('-') {
        let a = &argv[i];
        if a == "-h" || (a.len() > 2 && "--help".starts_with(a.as_str())) {
            o.stdout.push_str(TOP_HELP);
            return Ok(o);
        }
        // an unknown option before the command: argparse still wants the command
        i += 1;
    }
    let Some(cmd) = argv.get(i) else {
        usage_error(&mut o, TOP_USAGE, PROG, "the following arguments are required: cmd");
        return Ok(o);
    };
    let rest = &argv[i + 1..];
    let root = root();
    match cmd.as_str() {
        "check-ledger" => {
            let Some(got) = parse_sub(&mut o, rest, &["--ledger"], &[], CHECK_USAGE, CHECK_HELP, "check-ledger") else {
                return Ok(o);
            };
            let ledger = opt(&got, "--ledger")
                .map(PathBuf::from)
                .unwrap_or_else(|| root.join("docs").join("incidents").join("ledger.yaml"));
            check_ledger(&mut o, &ledger)?;
        }
        "trend" => {
            let Some(got) = parse_sub(&mut o, rest, &["--run", "--out"], &["--run"], TREND_USAGE, TREND_HELP, "trend")
            else {
                return Ok(o);
            };
            let run = PathBuf::from(opt(&got, "--run").unwrap_or_default());
            let out = opt(&got, "--out")
                .map(PathBuf::from)
                .unwrap_or_else(|| root.join("docs").join("incidents").join("trend.json"));
            trend(&mut o, &run, &out)?;
        }
        "run" | "publish" => {
            o.err(&format!(
                "incident-ledger: `{}` needs GitHub and is not ported to Rust yet (port 2); use scripts/incident-ledger.py {}",
                cmd, cmd
            ));
            o.code = 2;
        }
        other => {
            usage_error(
                &mut o,
                TOP_USAGE,
                PROG,
                &format!(
                    "argument cmd: invalid choice: {} (choose from run, check-ledger, trend, publish)",
                    crate::pyval::repr_str(other)
                ),
            );
        }
    }
    Ok(o)
}
