// rivet: verifies REQ-INCIDENT-LEDGER

//! Equivalence gate: scripts/incident-ledger.py (the oracle, while it exists)
//! and this crate run on the same inputs and must agree byte for byte.
//!
//! Two layers:
//!  * CLI: `check-ledger` on the committed ledger and on planted variants of
//!    it (every error path of the closure rule), `trend` on the recorded run
//!    (docs/incidents/run.json) and variants of it into fresh, existing and
//!    malformed trend files (stdout, stderr, exit code and the written file),
//!    `--self-test`, and argparse edge cases.
//!  * Library: one Python process imports the script (from its path; no new
//!    Python file) and runs the offline functions on JSON cases; the same
//!    cases run through the Rust library. Cases: the rate grid, rounding
//!    ties, seeded random commit messages through every pattern and
//!    model_class, seeded random merge histories through build_units ->
//!    revert/hotfix/guard signals -> apply_ledger -> summarise -> render_md,
//!    the git fixture repository (_fixture_repo, via git) through
//!    first_parent_log and commit_before, month_window, check_entries on
//!    typed variants, and the recorded run.json through render_md, summarise
//!    (with the committed ledger, read by PyYAML and by rivet-yaml) and
//!    trend_entry.
//!
//! Normalisations, and only these: where Python dies with a traceback the
//! Rust binary must exit 1 with an empty stdout (stderr wording differs); for
//! argparse usage errors stdout, the exit code and the usage line are
//! compared, not the error sentence (it changes across Python versions); for
//! --help the first line; for --self-test stdout and the exit code (Python's
//! self-test also prints the publish check's stderr line, a network part).
//!
//! Negative controls: three planted mutants of the script (a rule, a message,
//! the z value) must each make at least one case differ, and a perturbed
//! input given to one side only must differ. The reference needs python3 with
//! PyYAML; without it the test FAILS, never skips.

use incident_ledger::classify::{
    change_type, co_claude, fmt_rate, generated, gh_pr_url, has_url, is_bot, model_class, norm_model, pr_merge,
    pr_refs, pr_subj, py_round, rate, revert_subj, reverts, session_links, wilson,
};
use incident_ledger::ledger::{check_entries, entries_of, load_ledger};
use incident_ledger::pyval::{dict, item, list_of_str, py_iter, py_str, Crash, V, COMPACT};
use incident_ledger::report::{month_window, render_md, summarise, trend_entry};
use incident_ledger::selftest::{fixture_repo, Scratch};
use incident_ledger::text;
use incident_ledger::units::{
    apply_ledger, build_units, commit_before, first_parent_log, guard_signals, hotfix_signals, incident_rows,
    public_unit, revert_signals, Row,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repo root")
}

fn script() -> PathBuf {
    match std::env::var("INCIDENT_LEDGER_REFERENCE") {
        Ok(p) if !p.is_empty() => PathBuf::from(p),
        _ => root().join("scripts/incident-ledger.py"),
    }
}

fn python() -> String {
    let py = std::env::var("INCIDENT_LEDGER_PYTHON").unwrap_or_else(|_| "python3".into());
    let ok = Command::new(&py).args(["-c", "import yaml"]).output().map(|o| o.status.success()).unwrap_or(false);
    assert!(ok, "the reference needs {} with PyYAML (set INCIDENT_LEDGER_PYTHON); refusing to pass without it", py);
    py
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn fingerprint() -> String {
    // FNV-1a over the sources this test binary was built from: the build that
    // was compared is the build that was checked in (a shared target dir once
    // linked the wrong one).
    let srcs = [
        include_str!("../src/classify.rs"),
        include_str!("../src/cli.rs"),
        include_str!("../src/json.rs"),
        include_str!("../src/ledger.rs"),
        include_str!("../src/lib.rs"),
        include_str!("../src/main.rs"),
        include_str!("../src/pyval.rs"),
        include_str!("../src/report.rs"),
        include_str!("../src/selftest.rs"),
        include_str!("../src/text.rs"),
        include_str!("../src/units.rs"),
    ];
    let mut h: u64 = 0xcbf29ce484222325;
    for b in srcs.iter().flat_map(|x| x.bytes()) {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

// ── a seeded generator ──────────────────────────────────────────────────────

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
    fn chance(&mut self, pct: usize) -> bool {
        self.below(100) < pct
    }
    fn hex(&mut self, n: usize) -> String {
        (0..n).map(|_| char::from_digit(self.below(16) as u32, 16).unwrap()).collect()
    }
}

const SUBJECTS: &[&str] = &[
    "feat: add x", "fix(core)!: repair y", "Fix: z", "FEAT: q", "chore(deps): bump serde", "docs: typo", "ci: pin",
    "Update readme", "wip", "feat(scope: no close", "feät: unicode word", "ci!: x", "test(x)(y): z", "_x: y", "x!:",
    "build:", "perf(x)!:y", "STYLE: x", "\u{212a}ind: kelvin", "\u{130}nfo: dotted", "refactor (x): space",
    "revert: undo", "Revert \"feat: add x (#12)\"", "Revert \"fix: \"quoted\" thing\" (#4)", "Revert \"\"",
    "Revert \"a\"\"", "Revert x", "Merge pull request #17 from a/b", "Merge pull request #\u{663}3 from a/b",
    "Merge pull request # 5", "ΣΟΦΟΣ: greek", "style(ui)!: x", "Docs: y", "fix", "fix!: z", "feat!:", "fix(a)b: c",
];

const SUFFIXES: &[&str] = &[
    "", " (#N)", " (#N)  ", " (#N) trailing", " (#\u{663}\u{661})", " (#N)\u{a0}", "(#N)", " (# N)", " (#N)\u{1f}",
    " (#N)(#M)", " (#N) (#M)", " (#0N)", " (#N)\t",
];

const BODY: &[&str] = &[
    "",
    "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>",
    "co-authored-by:claude sonnet 4.5 (beta) <x@y>",
    "  Co-Authored-By: Claude <noreply@anthropic.com>",
    "Co-Authored-By: Claudette <x@y>",
    "Co-Authored-By: Claude Opus\u{a0}5.5 <x@y>",
    "Co-Authored-By: Claude Opus (5.5 <x@y>",
    "Co-Authored-By: Claude ΣΟΦΟΣ <x@y>",
    "Co-Authored-By: Claude \u{130}nci <x@y>",
    "co-authored-by: CLAUDE HAIKU   4 <x@y>",
    "Co-Authored-By: Claude Opus 5.5\n<x@y>",
    "Co-Authored-By: Claude_x <x@y>",
    "Co-Authored-By: Claude2 <x@y>",
    "Co-Authored-By: Claude-Opus <x@y>",
    "Co-Authored-By: Claude (1M) (ctx) Opus <x@y>",
    "Co-Authored-By: Claude Opus 4.8 (1M context) <noreply@anthropic.com>",
    "Co-Authored-By: Claude Opus 4.8 (1M context <noreply@anthropic.com>",
    "\u{2028}Co-Authored-By: Claude Fable 5 <x@y>",
    "Co-Authored-By: Human <h@example.org>",
    "Claude-Session: https://claude.ai/code/session_AbC123",
    "see https://claude.ai/code/session_ and https://claude.ai/code/session_Z9-tail",
    "🤖 Generated with [Claude Code](https://claude.com/claude-code)",
    "generated w\u{131}th claude code",
    "GENERATED WITH CLAUDE CODE",
    "Generated with  Claude Code",
    "This reverts commit SHA.",
    "This reverts commit SHA7.",
    "This reverts commit ABCDEF1234.",
    "This reverts commit 0123456789abcdef0123456789abcdef0123456789abcdef.",
    "Regression from #N.",
    "Fixes #N and #M",
    "Inventory: #N #M #K",
    "Twice: #N #N #M",
    "see a/#N and x#M",
    "#N#M",
    "(#N)",
    "#Na",
    "#\u{663}",
    "#N_",
    "#N\u{e9}",
    "PR #N, follow-up to #M\r\nand #K",
    "line\u{2028}#N\u{85}#M",
    "tab\x0b#N",
    "https:// space",
    "https://\u{a0}nbsp",
];

const AUTHORS: &[(&str, &str)] = &[
    ("Ann", "ann@example.org"),
    ("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com"),
    ("renovate", "bot@renovate.example"),
    ("Claude", "noreply@ANTHROPIC.COM"),
    ("GitHub", "noreply@github.com"),
    ("x[bot]", "x@example.org"),
    ("Bea", "bea@anthropic.com.example"),
];

fn fill(t: &str, r: &mut Rng, prs: usize, shas: &[String]) -> String {
    let mut out = t.to_string();
    for key in ["N", "M", "K"] {
        let n = 1 + r.below(prs);
        out = out.replace(&format!("#{}", key), &format!("#{}", n)).replace(&format!("#0{}", key), &format!("#0{}", n));
    }
    if !shas.is_empty() {
        let sh = r.pick(shas).clone();
        out = out.replace("SHA7", &sh[..7]).replace("SHA", &sh);
    }
    out
}

fn message(r: &mut Rng, prs: usize, shas: &[String]) -> String {
    let mut m = format!("{}{}", r.pick(SUBJECTS), r.pick(SUFFIXES));
    for _ in 0..r.below(4) {
        let sep = *r.pick(&["\n\n", "\n", "\r\n", "\u{2029}"]);
        m.push_str(sep);
        m.push_str(r.pick(BODY));
    }
    fill(&m, r, prs, shas)
}

// ── library cases ───────────────────────────────────────────────────────────

const DRIVER: &str = r#"
import datetime as dt, importlib.util, json, sys
spec = importlib.util.spec_from_file_location("incident_ledger_ref", sys.argv[1])
il = importlib.util.module_from_spec(spec)
spec.loader.exec_module(il)

def plain(x):
    return json.loads(json.dumps(x))

def grp(m):
    return m.group(1) if m else None

def pipeline(c, rows):
    units = il.build_units(c["repo"], rows, dict((a, b) for a, b in c["pr_of"]))
    il.revert_signals(units)
    il.hotfix_signals(units)
    il.guard_signals(units, c["guards"])
    il.apply_ledger(units, c["entries"])
    res = il.summarise(units, c["entries"], c["window"], c["repos"], c["titles"])
    res["generated"] = c["generated"]
    return {"units": plain(units), "public": plain([il.public_unit(u) for u in units]),
            "rows": plain(il.incident_rows(units, c["entries"], True)),
            "res": plain(res), "md": il.render_md(res, c["causes"])}

def one(c):
    op = c["op"]
    if op == "rate":
        r = il.rate(c["k"], c["n"])
        w = il.wilson(c["k"], c["n"])
        return [r, il.fmt_rate(r), None if w is None else list(w)]
    if op == "round":
        return [round(c["x"], 4), format(c["x"], ".1f")]
    if op == "text":
        s = c["s"]
        a = [tuple(x) for x in c["authors"]]
        first = s.splitlines()[0] if s else ""
        return {"type": il.change_type(first), "norm": il._norm_model(s),
                "model": il.model_class([s], a), "sessions": il.session_links([s]),
                "bots": [il.is_bot(n, e) for n, e in a], "co": il.CO_CLAUDE.findall(s),
                "subj": grp(il.PR_SUBJ.search(first)), "merge": grp(il.PR_MERGE.match(first)),
                "refs": [sorted({int(x) for x in il.PR_REF.findall(l)}) for l in s.splitlines()],
                "reverts": il.REVERTS.findall(s), "rsubj": grp(il.REVERT_SUBJ.match(first)),
                "url": bool(il.URL.search(s)), "ghpr": bool(il.GH_PR_URL.match(s)),
                "gen": bool(il.GENERATED.search(s)), "lines": s.splitlines(), "split": s.split(),
                "strip": s.strip(), "lower": s.lower()}
    if op == "units":
        return pipeline(c, [dict(r, extra=[tuple(x) for x in r["extra"]]) for r in c["rows"]])
    if op == "fixture":
        rows = il.first_parent_log(c["path"], "main", c["since"], c["until"])
        out = pipeline(c, rows)
        out["log"] = plain(rows)
        out["before"] = [il.commit_before(c["path"], "main", d) for d in c["before"]]
        return out
    if op == "month":
        try:
            return list(il.month_window(c["m"], dt.date(*c["today"]) if c["today"] else None))
        except SystemExit as e:
            return {"exit": str(e.code)}
    if op == "check_entries":
        return il.check_entries(c["entries"])
    if op == "run_json":
        with open(c["path"]) as f:
            res = json.load(f)
        out = {"md": il.render_md(res, c["causes"])}
        entries = il.load_ledger(c["ledger"]).get("entries", [])
        units = c["units"]
        il.apply_ledger(units, entries)
        for titles in (False, True):
            r2 = il.summarise(units, entries, res["window"], res["repos"], titles)
            r2["generated"] = res["generated"]
            if res.get("baseline"):
                r2["baseline"] = res["baseline"]
            out["res%d" % titles] = plain(r2)
            out["md%d" % titles] = il.render_md(r2, c["causes"])
        out["entries"] = plain(entries)
        out["trend_entry"] = il.trend_entry(dict(res, window=dict(res["window"], month="2026-10")))
        return out
    raise ValueError(op)

for c in json.load(sys.stdin):
    try:
        r = one(c)
    except Exception:
        r = {"crash": True}
    print(json.dumps(r, separators=(",", ":")))
"#;

fn row_v(r: &Row) -> V {
    dict(vec![
        ("sha", V::Str(r.sha.clone())),
        ("parents", list_of_str(&r.parents)),
        ("date", V::Str(r.date.clone())),
        ("an", V::Str(r.an.clone())),
        ("ae", V::Str(r.ae.clone())),
        ("msg", V::Str(r.msg.clone())),
        (
            "extra",
            V::List(
                r.extra
                    .iter()
                    .map(|(a, b, c)| V::List(vec![V::Str(a.clone()), V::Str(b.clone()), V::Str(c.clone())]))
                    .collect(),
            ),
        ),
    ])
}

fn row_of(v: &V) -> Row {
    let st = |k: &str| py_str(v.get(k).unwrap());
    let strs = |x: &V| py_iter(x).unwrap().iter().map(py_str).collect::<Vec<_>>();
    Row {
        sha: st("sha"),
        parents: strs(v.get("parents").unwrap()),
        date: st("date"),
        an: st("an"),
        ae: st("ae"),
        msg: st("msg"),
        extra: py_iter(v.get("extra").unwrap())
            .unwrap()
            .iter()
            .map(|x| {
                let t = strs(x);
                (t[0].clone(), t[1].clone(), t[2].clone())
            })
            .collect(),
    }
}

fn opt_s(x: Option<String>) -> V {
    x.map_or(V::None, V::Str)
}

fn pipeline(c: &V, rows: &[Row]) -> Result<V, Crash> {
    let pr_of: Vec<(String, V)> = py_iter(item(c, "pr_of")?)?
        .iter()
        .map(|p| {
            let p = py_iter(p).unwrap();
            (py_str(&p[0]), p[1].clone())
        })
        .collect();
    let mut units = build_units(&py_str(item(c, "repo")?), rows, &pr_of)?;
    revert_signals(&mut units)?;
    hotfix_signals(&mut units)?;
    let guards: Vec<(String, String)> = py_iter(item(c, "guards")?)?
        .iter()
        .map(|g| (py_str(g.get("sha").unwrap()), py_str(g.get("url").unwrap())))
        .collect();
    guard_signals(&mut units, &guards)?;
    let entries = py_iter(item(c, "entries")?)?;
    apply_ledger(&mut units, &entries)?;
    let repos: Vec<String> = py_iter(item(c, "repos")?)?.iter().map(py_str).collect();
    let res = summarise(
        &units,
        &entries,
        item(c, "window")?,
        &repos,
        item(c, "titles")?.truthy(),
        &py_str(item(c, "generated")?),
    )?;
    let public = units.iter().map(public_unit).collect::<Result<Vec<_>, _>>()?;
    let md = render_md(&res, &py_str(item(c, "causes")?))?;
    Ok(dict(vec![
        ("units", V::List(units.clone())),
        ("public", V::List(public)),
        ("rows", V::List(incident_rows(&units, &entries, true)?)),
        ("res", res),
        ("md", V::Str(md)),
    ]))
}

fn rust_case(c: &V) -> Result<V, Crash> {
    let op = py_str(item(c, "op")?);
    let int = |k: &str| -> i128 {
        match c.get(k) {
            Some(V::Int(i)) => *i,
            _ => 0,
        }
    };
    Ok(match op.as_str() {
        "rate" => {
            let r = rate(int("k"), int("n"))?;
            let w = wilson(int("k"), int("n"))?.map_or(V::None, |(a, b)| V::List(vec![V::Float(a), V::Float(b)]));
            V::List(vec![r.clone(), V::Str(fmt_rate(&r)?), w])
        }
        "round" => {
            let x = match item(c, "x")? {
                V::Float(f) => *f,
                V::Int(i) => *i as f64,
                _ => f64::NAN,
            };
            V::List(vec![V::Float(py_round(x, 4)), V::Str(format!("{:.1}", x))])
        }
        "text" => {
            let st = py_str(item(c, "s")?);
            let authors: Vec<(String, String)> = py_iter(item(c, "authors")?)?
                .iter()
                .map(|a| {
                    let a = py_iter(a).unwrap();
                    (py_str(&a[0]), py_str(&a[1]))
                })
                .collect();
            let first = if st.is_empty() { "" } else { text::first_line(&st) };
            let mut refs = vec![];
            for l in text::splitlines(&st) {
                let mut f = pr_refs(l)?;
                f.sort();
                f.dedup();
                refs.push(V::List(f.into_iter().map(V::Int).collect()));
            }
            let msgs = vec![st.clone()];
            dict(vec![
                ("type", V::Str(change_type(first))),
                ("norm", V::Str(norm_model(&st))),
                ("model", V::Str(model_class(&msgs, &authors))),
                ("sessions", list_of_str(&session_links(&msgs))),
                ("bots", V::List(authors.iter().map(|(n, e)| V::Bool(is_bot(n, e))).collect())),
                ("co", list_of_str(&co_claude(&st))),
                ("subj", opt_s(pr_subj(first))),
                ("merge", opt_s(pr_merge(first))),
                ("refs", V::List(refs)),
                ("reverts", list_of_str(&reverts(&st))),
                ("rsubj", opt_s(revert_subj(first))),
                ("url", V::Bool(has_url(&st))),
                ("ghpr", V::Bool(gh_pr_url(&st))),
                ("gen", V::Bool(generated(&st))),
                ("lines", V::List(text::splitlines(&st).into_iter().map(V::s).collect())),
                ("split", list_of_str(&text::split_ws(&st))),
                ("strip", V::s(text::strip(&st))),
                ("lower", V::Str(text::lower(&st))),
            ])
        }
        "units" => {
            let rows: Vec<Row> = py_iter(item(c, "rows")?)?.iter().map(row_of).collect();
            pipeline(c, &rows)?
        }
        "fixture" => {
            let path = PathBuf::from(py_str(item(c, "path")?));
            let opt = |k: &str| match c.get(k) {
                Some(V::Str(x)) => Some(x.clone()),
                _ => None,
            };
            let (since, until) = (opt("since"), opt("until"));
            let rows = first_parent_log(&path, "main", since.as_deref(), until.as_deref())?;
            let mut out = pipeline(c, &rows)?;
            out.set("log", V::List(rows.iter().map(row_v).collect()));
            let mut before = vec![];
            for d in py_iter(item(c, "before")?)? {
                before.push(opt_s(commit_before(&path, "main", &py_str(&d))?));
            }
            out.set("before", V::List(before));
            out
        }
        "month" => {
            let today = match item(c, "today")? {
                V::List(t) => Some((
                    match t[0] { V::Int(i) => i as i64, _ => 0 },
                    match t[1] { V::Int(i) => i as u32, _ => 0 },
                    match t[2] { V::Int(i) => i as u32, _ => 0 },
                )),
                _ => None,
            };
            match month_window(&py_str(item(c, "m")?), today) {
                Ok((a, b, m)) => V::List(vec![V::Str(a), V::Str(b), V::Str(m)]),
                Err(e) => dict(vec![("exit", V::Str(e))]),
            }
        }
        "check_entries" => list_of_str(&check_entries(&py_iter(item(c, "entries")?)?)?),
        "run_json" => {
            let res = incident_ledger::json::loads(&std::fs::read_to_string(py_str(item(c, "path")?)).unwrap()).unwrap();
            let causes = py_str(item(c, "causes")?);
            let mut out = dict(vec![("md", V::Str(render_md(&res, &causes)?))]);
            let entries = entries_of(&load_ledger(Path::new(&py_str(item(c, "ledger")?)))?)?;
            let mut units = py_iter(item(c, "units")?)?;
            apply_ledger(&mut units, &entries)?;
            let repos: Vec<String> = py_iter(item(&res, "repos")?)?.iter().map(py_str).collect();
            for titles in [false, true] {
                let mut r2 = summarise(
                    &units,
                    &entries,
                    item(&res, "window")?,
                    &repos,
                    titles,
                    &py_str(item(&res, "generated")?),
                )?;
                if let Some(b) = res.get("baseline").filter(|b| b.truthy()) {
                    r2.set("baseline", b.clone());
                }
                let n = titles as i32;
                out.set(&format!("md{}", n), V::Str(render_md(&r2, &causes)?));
                out.set(&format!("res{}", n), r2);
            }
            // the Python side builds res0, md0, res1, md1 in that order
            if let V::Dict(d) = &mut out {
                let order = ["md", "res0", "md0", "res1", "md1"];
                d.sort_by_key(|(k, _)| order.iter().position(|o| k.as_str() == Some(o)).unwrap_or(99));
            }
            out.set("entries", V::List(entries.clone()));
            let mut res2 = res.clone();
            let mut w = item(&res, "window")?.clone();
            w.set("month", V::s("2026-10"));
            res2.set("window", w);
            out.set("trend_entry", trend_entry(&res2)?);
            out
        }
        other => panic!("unknown op {}", other),
    })
}

fn rust_line(c: &V) -> String {
    let v = rust_case(c).unwrap_or_else(|_| dict(vec![("crash", V::Bool(true))]));
    COMPACT.dumps(&v).unwrap_or_else(|e| format!("dumps crashed: {}", e.0))
}

fn ledger_entry_good() -> V {
    incident_ledger::json::loads(
        r#"{"id": "I1", "kind": "escape", "status": "closed",
            "change": {"repo": "r", "pr": 1, "model": "human-only"},
            "net": {"class": "vacuous-gate", "source": "manual"},
            "why": {"classifier": "gate could not fail", "source": "manual",
                    "evidence": ["https://github.com/pulseengine/r/pull/1"]},
            "countermeasure": {"gate": "g", "merged": true,
                               "pr": "https://github.com/pulseengine/r/pull/2",
                               "negative_control": "red on old bug: https://x/run/1"}}"#,
    )
    .unwrap()
}

fn set_path(e: &V, path: &[&str], val: Option<V>) -> V {
    let mut e = e.clone();
    let mut cur = &mut e;
    for p in &path[..path.len() - 1] {
        cur = cur.get_mut(p).unwrap();
    }
    let last = path[path.len() - 1];
    match val {
        Some(v) => cur.set(last, v),
        None => {
            if let V::Dict(d) = cur {
                d.retain(|(k, _)| k.as_str() != Some(last));
            }
        }
    }
    e
}

fn j(text: &str) -> V {
    incident_ledger::json::loads(text).unwrap()
}

fn check_entries_cases() -> Vec<V> {
    let g = ledger_entry_good();
    let mut out: Vec<V> = vec![];
    let variants: Vec<(Vec<&str>, Option<V>)> = vec![
        (vec!["countermeasure", "negative_control"], Some(V::s(""))),
        (vec!["countermeasure", "negative_control"], Some(V::s("seen red, trust me"))),
        (vec!["countermeasure", "negative_control"], Some(V::s("https:// x"))),
        (vec!["countermeasure", "negative_control"], Some(V::s("https://\nx"))),
        (vec!["countermeasure", "negative_control"], Some(j(r#"["https://\nx"]"#))),
        (vec!["countermeasure", "negative_control"], Some(j(r#"["https://"]"#))),
        (vec!["countermeasure", "negative_control"], Some(j(r#"{"https://": 1}"#))),
        (vec!["countermeasure", "negative_control"], Some(j("[\"https:// x\"]"))),
        (vec!["countermeasure", "negative_control"], Some(V::None)),
        (vec!["countermeasure", "negative_control"], None),
        (vec!["countermeasure", "merged"], Some(V::Bool(false))),
        (vec!["countermeasure", "merged"], Some(V::Int(1))),
        (vec!["countermeasure", "merged"], Some(V::s("true"))),
        (vec!["countermeasure", "merged"], None),
        (vec!["countermeasure", "pr"], Some(V::s("fix later"))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/pulseengine/r/pull/2\n"))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/pulseengine/r/pull/2\n\n"))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/pulseengine/r/pull/2 "))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/pulseengine/a.b-c_d/pull/12"))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/pulseengine/a/b/pull/12"))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/pulseengine/r\u{e9}/pull/\u{663}"))),
        (vec!["countermeasure", "pr"], Some(V::s("https://github.com/other/r/pull/2"))),
        (vec!["countermeasure", "pr"], Some(V::Int(2))),
        (vec!["countermeasure", "pr"], Some(j(r#"["https://github.com/pulseengine/r/pull/2"]"#))),
        (vec!["countermeasure"], Some(V::s("x"))),
        (vec!["countermeasure"], Some(V::None)),
        (vec!["status"], Some(V::s("open"))),
        (vec!["status"], Some(V::s("done"))),
        (vec!["status"], Some(V::Int(1))),
        (vec!["kind"], Some(V::s("near-miss"))),
        (vec!["kind"], Some(V::s("incident"))),
        (vec!["kind"], Some(j(r#"["escape"]"#))),
        (vec!["kind"], None),
        (vec!["id"], None),
        (vec!["id"], Some(V::Int(7))),
        (vec!["id"], Some(V::None)),
        (vec!["id"], Some(j("[1]"))),
        (vec!["change"], None),
        (vec!["change"], Some(V::None)),
        (vec!["change"], Some(V::s("r#1"))),
        (vec!["change", "repo"], Some(V::s(""))),
        (vec!["change", "model"], None),
        (vec!["change", "pr"], None),
        (vec!["change", "pr"], Some(V::Int(0))),
        (vec!["change", "commits"], Some(j(r#"["abc"]"#))),
        (vec!["change", "commits"], Some(j("[]"))),
        (vec!["net", "class"], Some(V::s("bad luck"))),
        (vec!["net", "class"], None),
        (vec!["net", "source"], Some(V::s("guess"))),
        (vec!["net"], Some(V::s("no-test"))),
        (vec!["why", "source"], Some(V::s("mechanical"))),
        (vec!["why", "source"], Some(V::s("Manual"))),
        (vec!["why", "evidence"], Some(j("[]"))),
        (vec!["why", "evidence"], None),
        (vec!["why"], None),
    ];
    for (path, val) in &variants {
        let e = set_path(&g, path, val.clone());
        out.push(V::List(vec![e.clone()]));
        out.push(V::List(vec![g.clone(), e])); // after a good one: the errs[-1] rule
    }
    out.push(V::List(vec![]));
    out.push(V::List(vec![g.clone(), g.clone()]));
    out.push(V::List(vec![set_path(&g, &["kind"], None), set_path(&g, &["status"], Some(V::s("x")))]));
    out.push(V::List(vec![V::s("not a mapping")]));
    out.push(V::List(vec![V::Int(1)]));
    out.push(V::List(vec![j("[]")]));
    out
}

fn lib_cases(tmp: &Path) -> Vec<(String, V)> {
    let mut cases: Vec<(String, V)> = vec![];
    let mut add = |name: String, v: V| cases.push((name, v));

    // rates: every k <= n <= 60, then large n
    for n in 0..=60i128 {
        for k in 0..=n {
            add(format!("rate {}/{}", k, n), dict(vec![("op", V::s("rate")), ("k", V::Int(k)), ("n", V::Int(n))]));
        }
    }
    for (k, n) in [(246, 2572), (0, 2572), (2572, 2572), (1, 1_000_000), (999_999, 1_000_000), (7, 123_457), (5, 3)] {
        add(format!("rate {}/{}", k, n), dict(vec![("op", V::s("rate")), ("k", V::Int(k)), ("n", V::Int(n))]));
    }
    // rounding: exact binary ties at the 5th decimal and the 2nd
    for x in [
        2.03125, 2.09375, 0.03125, 0.00005, 1.00005, 0.25, 0.75, 0.05, 0.15, 0.35, 2.5, 99.99995, 12.34565, 1e-5, 0.0, 100.0,
        33.333333333, 66.666666666, 9.5645, 8.48745,
    ] {
        add(format!("round {}", x), dict(vec![("op", V::s("round")), ("x", V::Float(x))]));
    }

    // commit messages through every pattern and the authoring class
    let mut r = Rng(0x1ced_1ed9_e5ee_d001);
    let shas: Vec<String> = (0..6).map(|_| r.hex(40)).collect();
    for i in 0..3000 {
        let m = message(&mut r, 30, &shas);
        let authors: Vec<V> = (0..r.below(3))
            .map(|_| {
                let (n, e) = r.pick(AUTHORS);
                V::List(vec![V::s(n), V::s(e)])
            })
            .collect();
        add(format!("text {}", i), dict(vec![("op", V::s("text")), ("s", V::Str(m)), ("authors", V::List(authors))]));
    }
    for (i, b) in BODY.iter().chain(SUBJECTS.iter()).enumerate() {
        let m = fill(b, &mut r, 30, &shas);
        add(
            format!("text fragment {}", i),
            dict(vec![("op", V::s("text")), ("s", V::Str(m)), ("authors", V::List(vec![]))]),
        );
    }

    // seeded merge histories through the whole offline pipeline
    let offsets = ["+00:00", "+02:00", "-07:00", "+05:30", "Z"];
    for i in 0..300 {
        let n = 1 + r.below(12);
        let mut rows: Vec<V> = vec![];
        let mut shas: Vec<String> = vec![];
        let mut hours = 0usize;
        for _ in 0..n {
            let sha = r.hex(40);
            hours += r.below(24 * 6);
            let day = 1 + hours / 24;
            let (mo, d) = if day > 31 { (11, day - 31) } else { (10, day) };
            let date = format!("2026-{:02}-{:02}T{:02}:{:02}:00{}", mo, d.min(30), hours % 24, r.below(60), r.pick(&offsets));
            let mut msg = message(&mut r, 12, &shas);
            if r.chance(20) {
                msg = text::strip(&msg).to_string();
            }
            let (an, ae) = *r.pick(AUTHORS);
            let merge = r.chance(15);
            let parents = if merge { vec![r.hex(40), r.hex(40)] } else { vec![r.hex(40)] };
            let extra: Vec<V> = if merge {
                (0..r.below(3))
                    .map(|_| {
                        let (xn, xe) = *r.pick(AUTHORS);
                        V::List(vec![V::s(xn), V::s(xe), V::Str(message(&mut r, 12, &shas))])
                    })
                    .collect()
            } else {
                vec![]
            };
            rows.push(dict(vec![
                ("sha", V::Str(sha.clone())),
                ("parents", list_of_str(&parents)),
                ("date", V::Str(date)),
                ("an", V::s(an)),
                ("ae", V::s(ae)),
                ("msg", V::Str(msg)),
                ("extra", V::List(extra)),
            ]));
            shas.push(sha);
        }
        let mut pr_of: Vec<V> = vec![];
        let mut guards: Vec<V> = vec![];
        for sh in &shas {
            if r.chance(20) {
                pr_of.push(V::List(vec![V::Str(sh.clone()), V::Int(1 + r.below(12) as i128)]));
            }
            if r.chance(10) {
                let n = 7 + r.below(6);
                guards.push(dict(vec![("sha", V::s(&sh[..n])), ("url", V::s("https://github.com/pulseengine/x/issues/1"))]));
            }
        }
        let repo = *r.pick(&["fx", "kiln", "other"]);
        let mut entries: Vec<V> = vec![];
        for k in 0..r.below(3) {
            let mut e = ledger_entry_good();
            e.set("id", V::Str(format!("E{}", k)));
            e.set("kind", V::s(r.pick(&["escape", "near-miss", "catch"])));
            let mut ch = dict(vec![("repo", V::s(repo)), ("model", V::s("human-only"))]);
            if r.chance(50) {
                ch.set("pr", V::Int(1 + r.below(12) as i128));
            } else {
                ch.set("merge_sha", V::s(&r.pick(&shas)[..7]));
            }
            e.set("change", ch);
            if r.chance(50) {
                e.set("expect_mechanical", list_of_str(&[r.pick(&["revert", "hotfix-ref", "ledger", "main-red"]).to_string()]));
            }
            if r.chance(30) {
                e.set("status", V::s("open"));
                e.set("net", dict(vec![("class", V::s(r.pick(&["no-test", "wrong-object"]))), ("source", V::s("manual"))]));
            }
            entries.push(e);
        }
        add(
            format!("units {}", i),
            dict(vec![
                ("op", V::s("units")),
                ("repo", V::s(repo)),
                ("rows", V::List(rows)),
                ("pr_of", V::List(pr_of)),
                ("guards", V::List(guards)),
                ("entries", V::List(entries)),
                ("window", dict(vec![("since", V::s("2026-10-01")), ("until", V::s("2026-11-30"))])),
                ("repos", list_of_str(&[repo.to_string()])),
                ("titles", V::Bool(r.chance(50))),
                ("generated", V::s("2026-12-01T00:00Z")),
                ("causes", V::s(r.pick(&["", "## Causes\n\n- x: 1\n\n\n"]))),
            ]),
        );
    }

    // the git fixture repository, read through git
    let repo = fixture_repo(tmp).expect("fixture repo");
    for (since, until) in [(None, None), (Some("2026-10-03"), None), (Some("2026-10-02"), Some("2026-10-06T23:59:59Z"))] {
        add(
            format!("fixture repo since {:?} until {:?}", since, until),
            dict(vec![
                ("op", V::s("fixture")),
                ("path", V::Str(s(&repo))),
                ("since", since.map_or(V::None, V::s)),
                ("until", until.map_or(V::None, V::s)),
                ("before", list_of_str(&["2026-09-01".into(), "2026-10-03".into(), "2026-10-06T09:30:00Z".into()])),
                ("repo", V::s("fx")),
                ("pr_of", V::List(vec![])),
                ("guards", V::List(vec![])),
                (
                    "entries",
                    V::List(vec![
                        set_path(&set_path(&ledger_entry_good(), &["change", "repo"], Some(V::s("fx"))), &["expect_mechanical"], Some(j(r#"["revert"]"#))),
                        set_path(
                            &set_path(&ledger_entry_good(), &["id"], Some(V::s("I2"))),
                            &["change"],
                            Some(j(r#"{"repo": "fx", "merge_sha": "", "model": "m"}"#)),
                        ),
                    ]),
                ),
                ("window", dict(vec![("since", V::s("a")), ("until", V::s("b"))])),
                ("repos", list_of_str(&["fx".into()])),
                ("titles", V::Bool(true)),
                ("generated", V::s("2026-12-01T00:00Z")),
                ("causes", V::s("")),
            ]),
        );
    }

    // month_window
    for y in ["0000", "0001", "1900", "2000", "2024", "2026", "2100", "9999", "\u{663}\u{660}\u{662}\u{666}"] {
        for m in 1..=12 {
            let mm = format!("{}-{:02}", y, m);
            add(format!("month {}", mm), dict(vec![("op", V::s("month")), ("m", V::Str(mm)), ("today", V::None)]));
        }
    }
    for bad in ["2026-13", "2026-00", "2026-1", "26-01", "2026-01\n", "2026_01", "", "previously", "2026-1\u{663}"] {
        add(format!("month {:?}", bad), dict(vec![("op", V::s("month")), ("m", V::s(bad)), ("today", V::None)]));
    }
    for (y, m, d) in [(2027, 1, 2), (2026, 12, 3), (2024, 3, 1), (1, 1, 1), (2000, 3, 31)] {
        add(
            format!("month previous from {}-{}-{}", y, m, d),
            dict(vec![
                ("op", V::s("month")),
                ("m", V::s("previous")),
                ("today", V::List(vec![V::Int(y), V::Int(m), V::Int(d)])),
            ]),
        );
    }

    // check_entries on typed variants (JSON, no YAML involved)
    for (i, e) in check_entries_cases().into_iter().enumerate() {
        add(format!("check_entries {}", i), dict(vec![("op", V::s("check_entries")), ("entries", e)]));
    }

    // the recorded run
    let run = root().join("docs/incidents/run.json");
    let res = incident_ledger::json::loads(&std::fs::read_to_string(&run).unwrap()).unwrap();
    let mut units = vec![];
    for (i, u) in py_iter(item(&res, "units").unwrap()).unwrap().into_iter().enumerate() {
        let mut u = u;
        let sha = item(&u, "sha").unwrap().clone();
        u.set("shas", V::List(vec![sha]));
        let subj = match i % 4 {
            0 => format!("feat: change {} (#{})", i, i),
            1 => format!("fix: a | piped | title {}", i),
            2 => "x".repeat(120),
            _ => "ünïcode ✓ title".to_string(),
        };
        u.set("subject", V::Str(subj));
        u.set("sessions", V::List(vec![]));
        units.push(u);
    }
    for causes in ["", "## Cause classes\n\n| class | n |\n|---|---|\n| no-test | 3 |\n"] {
        add(
            format!("run.json, causes {}", !causes.is_empty()),
            dict(vec![
                ("op", V::s("run_json")),
                ("path", V::Str(s(&run))),
                ("ledger", V::Str(s(&root().join("docs/incidents/ledger.yaml")))),
                ("units", V::List(units.clone())),
                ("causes", V::s(causes)),
            ]),
        );
    }
    cases
}

fn python_lines(py: &str, script: &Path, cases: &[(String, V)]) -> Vec<String> {
    let input = COMPACT.dumps(&V::List(cases.iter().map(|(_, c)| c.clone()).collect())).unwrap();
    let mut child = Command::new(py)
        .args(["-c", DRIVER, &s(script)])
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn python");
    {
        use std::io::Write;
        let mut stdin = child.stdin.take().unwrap();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let o = child.wait_with_output().expect("python");
        writer.join().unwrap();
        assert!(
            o.status.success(),
            "the reference driver failed: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let out = String::from_utf8(o.stdout).expect("utf-8");
        let lines: Vec<String> = out.lines().map(str::to_string).collect();
        assert_eq!(lines.len(), cases.len(), "the reference answered {} of {} cases", lines.len(), cases.len());
        lines
    }
}

// ── CLI cases ───────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Full,
    Usage,
    FirstLine,
    StdoutOnly,
}

struct Cli {
    name: String,
    args: Vec<String>,
    mode: Mode,
    /// For trend: the --out file's content before the run (None: absent).
    out_before: Option<Option<String>>,
}

const LEDGER_GOOD: &str = r#"entries:
  - id: I1
    kind: escape
    status: closed
    change:
      repo: r
      pr: 1
      model: human-only
    net:
      class: vacuous-gate
      source: manual
    why:
      classifier: "gate could not fail"
      source: manual
      evidence:
        - https://github.com/pulseengine/r/pull/1
    countermeasure:
      gate: g
      merged: true
      pr: https://github.com/pulseengine/r/pull/2
      negative_control: "red on old bug: https://x/run/1"
"#;

fn ledger_variants(real: &str) -> Vec<(String, String)> {
    let g = |a: &str, b: &str| LEDGER_GOOD.replacen(a, b, 1);
    let two = format!("{}{}", LEDGER_GOOD, LEDGER_GOOD.replacen("entries:\n", "", 1));
    let mut v: Vec<(String, String)> = vec![
        ("synthetic good".into(), LEDGER_GOOD.into()),
        ("negative_control empty".into(), g("\"red on old bug: https://x/run/1\"", "\"\"")),
        ("negative_control without link".into(), g("\"red on old bug: https://x/run/1\"", "seen red, trust me")),
        ("negative_control folded link".into(), g("\"red on old bug: https://x/run/1\"", ">-\n        see\n        https://x/run/1 (red)")),
        ("negative_control list".into(), g("\"red on old bug: https://x/run/1\"", "[\"https://x\"]")),
        ("merged false".into(), g("merged: true", "merged: false")),
        ("merged quoted".into(), g("merged: true", "merged: \"true\"")),
        ("merged 1".into(), g("merged: true", "merged: 1")),
        ("merged True".into(), g("merged: true", "merged: True")),
        ("merged missing".into(), g("      merged: true\n", "")),
        ("pr not a URL".into(), g("pr: https://github.com/pulseengine/r/pull/2", "pr: fix later")),
        ("pr other org".into(), g("pr: https://github.com/pulseengine/r/pull/2", "pr: https://github.com/acme/r/pull/2")),
        ("pr an issue".into(), g("pr: https://github.com/pulseengine/r/pull/2", "pr: https://github.com/pulseengine/r/issues/2")),
        ("pr int".into(), g("pr: https://github.com/pulseengine/r/pull/2", "pr: 2")),
        ("status open, no countermeasure".into(), g("status: closed", "status: open").replacen("      merged: true\n", "", 1)),
        ("status done".into(), g("status: closed", "status: done")),
        ("kind incident".into(), g("kind: escape", "kind: incident")),
        ("kind missing".into(), g("    kind: escape\n", "")),
        ("id missing".into(), g("  - id: I1\n    kind", "  - kind")),
        ("id int".into(), g("id: I1", "id: 7")),
        ("change repo empty".into(), g("repo: r", "repo: \"\"")),
        ("change model missing".into(), g("      model: human-only\n", "")),
        ("change no ref".into(), g("      pr: 1\n", "")),
        ("change commits".into(), g("      pr: 1\n", "      commits: [abc1234]\n")),
        ("change null".into(), g("    change:\n      repo: r\n      pr: 1\n      model: human-only\n", "    change: ~\n")),
        ("net class bad".into(), g("class: vacuous-gate", "class: bad luck")),
        ("net source bad".into(), g("      source: manual\n    why", "      source: guess\n    why")),
        ("why evidence empty".into(), g("      evidence:\n        - https://github.com/pulseengine/r/pull/1\n", "      evidence: []\n")),
        ("why source mechanical".into(), g("      source: manual\n      evidence", "      source: mechanical\n      evidence")),
        ("duplicate id".into(), two.clone()),
        ("two, second bad".into(), format!("{}{}", LEDGER_GOOD, LEDGER_GOOD.replacen("entries:\n", "", 1).replacen("id: I1", "id: I2", 1).replacen("merged: true", "merged: false", 1))),
        ("entries empty".into(), "entries: []\n".into()),
        ("no entries key".into(), "other: 1\n".into()),
        ("empty file".into(), String::new()),
        ("comments only".into(), "# nothing yet\n".into()),
        ("entries null".into(), "entries:\n".into()),
        ("top-level list".into(), "- a\n".into()),
        ("top-level scalar".into(), "just text\n".into()),
        ("entries a mapping".into(), "entries:\n  a: 1\n".into()),
        ("unicode classifier".into(), g("\"gate could not fail\"", "\"Prüfung – schlug nie fehl\"")),
        ("committed ledger".into(), real.to_string()),
    ];
    for (name, a, b) in [
        ("committed ledger, one merged false", "merged: true", "merged: false"),
        ("committed ledger, one status done", "status: closed", "status: done"),
        ("committed ledger, one class unknown", "class: no-test", "class: luck"),
        ("committed ledger, one source guessed", "source: manual", "source: guess"),
        ("committed ledger, one kind unknown", "kind: escape", "kind: incident"),
        ("committed ledger, one duplicate id", "id: INC-2026-10-002", "id: INC-2026-10-001"),
    ] {
        assert!(real.contains(a), "variant site gone: {}", a);
        v.push((name.into(), real.replacen(a, b, 1)));
    }
    v
}

fn run_json_variants(run: &V) -> Vec<(String, String)> {
    let mut out = vec![];
    let with_month = |m: V| {
        let mut r = run.clone();
        let mut w = item(run, "window").unwrap().clone();
        w.set("month", m);
        r.set("window", w);
        r
    };
    let d = |v: &V| COMPACT.dumps(v).unwrap();
    out.push(("run.json as recorded (no month)".to_string(), d(run)));
    out.push(("run.json, month 2026-10".into(), d(&with_month(V::s("2026-10")))));
    out.push(("run.json, month 2026-09".into(), d(&with_month(V::s("2026-09")))));
    out.push(("run.json, month as an int".into(), d(&with_month(V::Int(202610)))));
    out.push(("run.json, month empty".into(), d(&with_month(V::s("")))));
    let mut zero = with_month(V::s("2026-10"));
    let mut h = item(&zero, "headline").unwrap().clone();
    h.set("merges", V::Int(0));
    zero.set("headline", h);
    out.push(("run.json, zero merges".into(), d(&zero)));
    let mut nw = run.clone();
    nw.set("window", V::None);
    out.push(("run.json, window null".into(), d(&nw)));
    let mut nh = with_month(V::s("2026-10"));
    if let V::Dict(items) = &mut nh {
        items.retain(|(k, _)| k.as_str() != Some("headline"));
    }
    out.push(("run.json, no headline".into(), d(&nh)));
    out
}

fn cli_cases(tmp: &Path) -> Vec<Cli> {
    let a = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut out = vec![
        Cli { name: "--self-test".into(), args: a(&["--self-test"]), mode: Mode::StdoutOnly, out_before: None },
        Cli { name: "no arguments".into(), args: vec![], mode: Mode::Usage, out_before: None },
        Cli { name: "-h".into(), args: a(&["-h"]), mode: Mode::FirstLine, out_before: None },
        Cli { name: "--help".into(), args: a(&["--help"]), mode: Mode::FirstLine, out_before: None },
        Cli { name: "check-ledger -h".into(), args: a(&["check-ledger", "-h"]), mode: Mode::FirstLine, out_before: None },
        Cli { name: "trend --help".into(), args: a(&["trend", "--help"]), mode: Mode::FirstLine, out_before: None },
        Cli { name: "bogus command".into(), args: a(&["bogus"]), mode: Mode::Usage, out_before: None },
        Cli { name: "check-ledger extra".into(), args: a(&["check-ledger", "x"]), mode: Mode::Usage, out_before: None },
        Cli { name: "check-ledger --bogus".into(), args: a(&["check-ledger", "--bogus"]), mode: Mode::Usage, out_before: None },
        Cli { name: "check-ledger --ledger no value".into(), args: a(&["check-ledger", "--ledger"]), mode: Mode::Usage, out_before: None },
        Cli { name: "trend without --run".into(), args: a(&["trend"]), mode: Mode::Usage, out_before: None },
        Cli { name: "trend --run no value".into(), args: a(&["trend", "--run"]), mode: Mode::Usage, out_before: None },
        Cli { name: "check-ledger, default path".into(), args: a(&["check-ledger"]), mode: Mode::Full, out_before: None },
        Cli {
            name: "check-ledger, missing file".into(),
            args: vec!["check-ledger".into(), "--ledger".into(), s(&tmp.join("nope.yaml"))],
            mode: Mode::Full,
            out_before: None,
        },
    ];
    let real = std::fs::read_to_string(root().join("docs/incidents/ledger.yaml")).unwrap();
    for (n, (name, text)) in ledger_variants(&real).into_iter().enumerate() {
        let f = tmp.join(format!("ledger{}.yaml", n));
        std::fs::write(&f, text).unwrap();
        out.push(Cli {
            name: format!("check-ledger: {}", name),
            args: vec!["check-ledger".into(), "--ledger".into(), s(&f)],
            mode: Mode::Full,
            out_before: None,
        });
        if n == 0 {
            for form in [vec!["--led".to_string(), s(&f)], vec![format!("--ledger={}", s(&f))], vec!["--ledger".into(), "x".into(), "--ledger".into(), s(&f)]] {
                let mut args = vec!["check-ledger".to_string()];
                args.extend(form);
                out.push(Cli { name: format!("check-ledger args {:?}", &args[1..]), args, mode: Mode::Full, out_before: None });
            }
        }
    }
    let run = incident_ledger::json::loads(&std::fs::read_to_string(root().join("docs/incidents/run.json")).unwrap()).unwrap();
    let befores: Vec<(&str, Option<String>)> = vec![
        ("no trend file", None),
        ("empty object", Some("{}".into())),
        ("an older month", Some(r#"{"note": "old", "months": {"2026-08": {"n": 3, "escape_k": 1, "escape_per100": 33.3333, "strict_k": 0, "strict_per100": 0.0, "catch_k": 0, "catch_share_per100": null, "by_model": {"hüman": {"n": 3, "x": [1, 2.5, true, 1e-05, 1e+16, "✓"]}}}}}"#.into())),
        ("a later month", Some(r#"{"months": {"2026-12": {"n": 1}}}"#.into())),
        ("the same month", Some(r#"{"months": {"2026-10": {"n": 1}}}"#.into())),
        ("months null", Some(r#"{"months": null}"#.into())),
        ("months as pairs", Some(r#"{"months": [["2026-07", {"n": 2}]]}"#.into())),
        ("not JSON", Some("{".into())),
        ("a list", Some("[]".into())),
    ];
    for (rn, (rname, rtext)) in run_json_variants(&run).into_iter().enumerate() {
        let f = tmp.join(format!("run{}.json", rn));
        std::fs::write(&f, rtext).unwrap();
        for (bname, before) in &befores {
            out.push(Cli {
                name: format!("trend: {} into {}", rname, bname),
                args: vec!["trend".into(), "--run".into(), s(&f), "--out".into(), "{out}".into()],
                mode: Mode::Full,
                out_before: Some(before.clone()),
            });
        }
        if rn == 1 {
            out.push(Cli {
                name: "trend: abbreviated --r/--o".into(),
                args: vec!["trend".into(), "--r".into(), s(&f), "--o".into(), "{out}".into()],
                mode: Mode::Full,
                out_before: Some(None),
            });
            out.push(Cli {
                name: "trend: --run= form".into(),
                args: vec!["trend".into(), format!("--run={}", s(&f)), "--out={out}".into()],
                mode: Mode::Full,
                out_before: Some(None),
            });
        }
    }
    out.push(Cli {
        name: "trend: run file missing".into(),
        args: vec!["trend".into(), "--run".into(), s(&tmp.join("nope.json")), "--out".into(), "{out}".into()],
        mode: Mode::Full,
        out_before: Some(None),
    });
    out
}

struct Ran {
    stdout: String,
    stderr: String,
    code: i32,
    file: Option<String>,
}

fn exec(prog: &str, pre: &[String], args: &[String], out_file: Option<&Path>, before: &Option<Option<String>>) -> Ran {
    if let (Some(p), Some(b)) = (out_file, before) {
        let _ = std::fs::remove_file(p);
        if let Some(text) = b {
            std::fs::write(p, text).unwrap();
        }
    }
    let args: Vec<String> = args
        .iter()
        .map(|a| match out_file {
            Some(p) => a.replace("{out}", &s(p)),
            None => a.clone(),
        })
        .collect();
    let o = Command::new(prog)
        .args(pre)
        .args(&args)
        .current_dir(root())
        .env("COLUMNS", "80")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env_remove("GITHUB_TOKEN")
        .env_remove("GH_TOKEN")
        .output()
        .expect("spawn");
    Ran {
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        code: o.status.code().unwrap_or(-1),
        file: out_file.and_then(|p| std::fs::read_to_string(p).ok()),
    }
}

#[derive(Default)]
struct Tally {
    total: usize,
    identical: usize,
    crash_normalised: usize,
    usage_normalised: usize,
    cli: usize,
    diffs: Vec<String>,
}

fn same(c: &Cli, p: &Ran, r: &Ran, t: &mut Tally) -> bool {
    let first = |x: &str| x.lines().next().unwrap_or("").to_string();
    match c.mode {
        Mode::FirstLine => p.code == r.code && first(&p.stdout) == first(&r.stdout),
        Mode::StdoutOnly => p.code == r.code && p.stdout == r.stdout,
        Mode::Usage => {
            let ok = p.code == r.code && p.stdout == r.stdout && first(&p.stderr) == first(&r.stderr);
            if ok && p.stderr != r.stderr {
                t.usage_normalised += 1;
            }
            ok
        }
        Mode::Full => {
            if p.stderr.contains("Traceback (most recent call last)") {
                let ok = r.code == 1
                    && p.code == 1
                    && p.stdout == r.stdout
                    && p.file == r.file
                    && r.stderr.starts_with("incident-ledger: internal error:");
                if ok {
                    t.crash_normalised += 1;
                }
                ok
            } else {
                p.code == r.code && p.stdout == r.stdout && p.stderr == r.stderr && p.file == r.file
            }
        }
    }
}

fn compare(py: &str, script: &Path, tmp: &Path) -> Tally {
    let bin = env!("CARGO_BIN_EXE_incident-ledger");
    let mut t = Tally::default();
    for (n, c) in cli_cases(tmp).into_iter().enumerate() {
        let (pf, rf) = (tmp.join(format!("py-out{}.json", n)), tmp.join(format!("rs-out{}.json", n)));
        let (pf, rf) = if c.out_before.is_some() { (Some(pf.as_path()), Some(rf.as_path())) } else { (None, None) };
        let p = exec(py, &[s(script)], &c.args, pf, &c.out_before);
        let r = exec(bin, &[], &c.args, rf, &c.out_before);
        t.total += 1;
        t.cli += 1;
        if same(&c, &p, &r, &mut t) {
            t.identical += 1;
        } else {
            t.diffs.push(format!(
                "--- CLI {}\nargs: {:?}\npython exit {}:\n{}{}\n[file] {:?}\nrust exit {}:\n{}{}\n[file] {:?}",
                c.name, c.args, p.code, p.stdout, p.stderr, p.file, r.code, r.stdout, r.stderr, r.file
            ));
        }
    }
    let cases = lib_cases(tmp);
    let lines = python_lines(py, script, &cases);
    for ((name, c), pl) in cases.iter().zip(lines.iter()) {
        let rl = rust_line(c);
        t.total += 1;
        if *pl == rl {
            t.identical += 1;
        } else {
            let at = pl.bytes().zip(rl.bytes()).position(|(a, b)| a != b).unwrap_or(pl.len().min(rl.len()));
            let lo = at.saturating_sub(120);
            let cut = |x: &str| x.get(lo..(at + 120).min(x.len())).unwrap_or("").to_string();
            t.diffs.push(format!("--- lib {}\npython: …{}…\nrust:   …{}…", name, cut(pl), cut(&rl)));
        }
    }
    t
}

fn prepare_reference(dir: &Path, text: &str) -> PathBuf {
    // a copy of the script whose ROOT holds the committed ledger, so the
    // default --ledger resolves as it does in the checkout
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::create_dir_all(dir.join("docs/incidents")).unwrap();
    std::fs::copy(root().join("docs/incidents/ledger.yaml"), dir.join("docs/incidents/ledger.yaml")).unwrap();
    let p = dir.join("scripts/incident-ledger.py");
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn rust_matches_python_on_every_case() {
    let py = python();
    let tmp = Scratch::new("equiv");
    println!("source fingerprint: {}", fingerprint());
    println!("reference: {}", script().file_name().unwrap().to_string_lossy());
    let t = compare(&py, &script(), &tmp.0);
    for d in &t.diffs {
        eprintln!("{}", d);
    }
    println!(
        "equivalence: {}/{} cases identical ({} CLI, {} library); {} needed the traceback normalisation, {} the argparse-wording one",
        t.identical,
        t.total,
        t.cli,
        t.total - t.cli,
        t.crash_normalised,
        t.usage_normalised
    );
    assert!(t.total >= 5000, "the case list shrank to {}", t.total);
    assert_eq!(t.identical, t.total, "{} case(s) differ", t.diffs.len());
}

#[test]
fn planted_mutants_break_equivalence() {
    let py = python();
    let src = std::fs::read_to_string(root().join("scripts/incident-ledger.py")).expect("script");
    let mutants = [
        ("rule: an inventory line is 4+ PRs, not 3+", "if len(found) < 3:", "if len(found) < 4:"),
        ("message: the evidence error loses words", "why.evidence needs at least one link", "why.evidence needs a link"),
        ("math: z rounded to 1.96", "Z95 = 1.959963984540054", "Z95 = 1.96"),
    ];
    for (name, old, new) in mutants {
        assert!(src.contains(old), "mutant site gone: {}", old);
        let tmp = Scratch::new("mutant");
        let m = prepare_reference(&tmp.0.join("ref"), &src.replacen(old, new, 1));
        let t = compare(&py, &m, &tmp.0);
        println!("negative control [{}]: {}/{} cases differ", name, t.diffs.len(), t.total);
        assert!(!t.diffs.is_empty(), "mutant '{}' was not caught: the harness compares nothing", name);
    }
}

/// What is NOT equivalent, by design. PyYAML reads YAML 1.1 and rivet-yaml
/// the YAML 1.2 core schema, so a few unquoted values type differently; and
/// Python's ints are unbounded where the port stops at 128 bits. Each input
/// below must still DIFFER, so this list stays the exact, current boundary:
/// if one starts to agree, it moves into the gate above.
#[test]
fn documented_divergences_still_differ() {
    let py = python();
    let tmp = Scratch::new("diverge");
    let bin = env!("CARGO_BIN_EXE_incident-ledger");
    // `merged: false` makes every entry print one error line carrying its id
    let base = LEDGER_GOOD.replacen("merged: true", "merged: false", 1);
    let known: Vec<(&str, String)> = vec![
        ("YAML 1.1 boolean yes (PyYAML: True, rivet-yaml: str)", LEDGER_GOOD.replacen("merged: true", "merged: yes", 1)),
        ("YAML 1.1 boolean on", LEDGER_GOOD.replacen("merged: true", "merged: on", 1)),
        ("YAML 1.1 octal id 012 (PyYAML: 10, rivet-yaml: 12)", base.replacen("id: I1", "id: 012", 1)),
        ("YAML 1.1 underscore id 1_000 (PyYAML: 1000, rivet-yaml: str)", base.replacen("id: I1", "id: 1_000", 1)),
        ("YAML 1.1 sexagesimal id 1:30 (PyYAML: 90, rivet-yaml: str)", base.replacen("id: I1", "id: 1:30", 1)),
        ("exponent without a dot, id 1e3 (PyYAML: str, rivet-yaml: 1000.0)", base.replacen("id: I1", "id: 1e3", 1)),
        ("YAML 1.2 octal id 0o17 (PyYAML: str, rivet-yaml: 15)", base.replacen("id: I1", "id: 0o17", 1)),
        ("a tag !!str (rivet-yaml: refused)", base.replacen("id: I1", "id: !!str I1", 1)),
        ("an int beyond 64 bits (rivet-yaml: refused)", base.replacen("id: I1", "id: 99999999999999999999", 1)),
    ];
    let mut same = vec![];
    for (n, (name, text)) in known.iter().enumerate() {
        let f = tmp.0.join(format!("k{}.yaml", n));
        std::fs::write(&f, text).unwrap();
        let args = vec!["check-ledger".to_string(), "--ledger".into(), s(&f)];
        let p = exec(&py, &[s(&script())], &args, None, &None);
        let r = exec(bin, &[], &args, None, &None);
        if (p.code, &p.stdout, &p.stderr) == (r.code, &r.stdout, &r.stderr) {
            same.push(*name);
        }
    }
    // a PR number past 128 bits in a subject: Python reads it, the port stops
    let huge = format!("fix: x (#{})", "9".repeat(40));
    let case = dict(vec![("op", V::s("text")), ("s", V::Str(huge)), ("authors", V::List(vec![]))]);
    let pl = python_lines(&py, &script(), &[("huge".into(), case.clone())]);
    let big_same = pl[0] == rust_line(&case);
    println!(
        "documented divergences: {} listed, {} still differ",
        known.len() + 1,
        known.len() + 1 - same.len() - big_same as usize
    );
    assert!(same.is_empty(), "now equivalent, move them into the gate: {:?}", same);
    assert!(!big_same, "a 40-digit PR number now agrees: move it into the gate");
}

/// One input value perturbed on the Rust side only: the outputs must differ.
#[test]
fn a_perturbed_input_breaks_equivalence() {
    let py = python();
    let tmp = Scratch::new("perturb");
    let real = root().join("docs/incidents/ledger.yaml");
    let text = std::fs::read_to_string(&real).unwrap();
    let bent = tmp.0.join("ledger.yaml");
    std::fs::write(&bent, text.replacen("merged: true", "merged: false", 1)).unwrap();
    let p = exec(&py, &[s(&script())], &["check-ledger".into(), "--ledger".into(), s(&real)], None, &None);
    let r = exec(env!("CARGO_BIN_EXE_incident-ledger"), &[], &["check-ledger".into(), "--ledger".into(), s(&bent)], None, &None);
    let differ = (p.code, &p.stdout, &p.stderr) != (r.code, &r.stdout, &r.stderr);
    println!("negative control [ledger merged: true -> false on one side]: python exit {}, rust exit {}", p.code, r.code);
    assert!(differ, "a perturbed ledger was not noticed");

    // and a rendered report: one unit's signals dropped on the Rust side
    let run = root().join("docs/incidents/run.json");
    let mut res = incident_ledger::json::loads(&std::fs::read_to_string(&run).unwrap()).unwrap();
    let case = dict(vec![
        ("op", V::s("run_json")),
        ("path", V::Str(s(&run))),
        ("ledger", V::Str(s(&real))),
        ("units", V::List(vec![])),
        ("causes", V::s("")),
    ]);
    let pl = python_lines(&py, &script(), &[("run".into(), case.clone())]);
    if let Some(V::List(inc)) = res.get_mut("incidents") {
        inc.remove(0);
    }
    let bent_run = tmp.0.join("run.json");
    std::fs::write(&bent_run, COMPACT.dumps(&res).unwrap()).unwrap();
    let mut c2 = case;
    c2.set("path", V::Str(s(&bent_run)));
    let differ = pl[0] != rust_line(&c2);
    println!("negative control [run.json minus one incident on one side]: rendered markdown differs = {}", differ);
    assert!(differ, "a perturbed run was not noticed");
}
