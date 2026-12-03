//! `--self-test`: incident-ledger.py's self_test() for the offline half,
//! on the same fixtures, the git fixture repository included. Sections 4
//! (main-red attribution) and the pr_signals part of 5 belong to the network
//! half (port 2), as does the publish part of 9.

use crate::classify::{change_type, fmt_rate, model_class, rate, wilson};
use crate::ledger::check_entries;
use crate::pyval::{dict, item, Crash, V};
use crate::report::{append_trend, month_window, render_md, summarise};
use crate::units::{aggregate, apply_ledger, build_units, first_parent_log, hotfix_signals, outcome, revert_signals};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A scratch directory removed on drop.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(tag: &str) -> Scratch {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!("incident-ledger-{}-{}-{}", tag, std::process::id(), nanos));
        std::fs::create_dir_all(&p).expect("scratch dir");
        Scratch(p)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn g(r: &Path, args: &[&str], env: &[(&str, &str)]) -> Result<String, Crash> {
    let mut c = Command::new("git");
    c.arg("-C").arg(r).args(args);
    for (k, v) in [
        ("GIT_AUTHOR_NAME", "Ann"),
        ("GIT_AUTHOR_EMAIL", "ann@example.org"),
        ("GIT_COMMITTER_NAME", "Ann"),
        ("GIT_COMMITTER_EMAIL", "ann@example.org"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
    ] {
        c.env(k, v);
    }
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().map_err(|e| Crash(format!("git: {}", e)))?;
    if !o.status.success() {
        return Err(Crash(format!("git {:?}: {}", args, String::from_utf8_lossy(&o.stderr))));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn commit(r: &Path, msg: &str, date: &str, env: &[(&str, &str)]) -> Result<String, Crash> {
    std::fs::write(r.join("f"), format!("{}{}", msg, date)).map_err(|e| Crash(e.to_string()))?;
    g(r, &["add", "f"], &[])?;
    let mut e = vec![("GIT_AUTHOR_DATE", date), ("GIT_COMMITTER_DATE", date)];
    e.extend_from_slice(env);
    g(r, &["commit", "-q", "--no-gpg-sign", "-m", msg], &e)?;
    g(r, &["rev-parse", "HEAD"], &[])
}

/// `_fixture_repo(tmp)`: the same nine commits, authors and dates.
pub fn fixture_repo(tmp: &Path) -> Result<PathBuf, Crash> {
    let r = tmp.join("repo");
    std::fs::create_dir_all(&r).map_err(|e| Crash(e.to_string()))?;
    g(&r, &["init", "-q", "-b", "main"], &[])?;
    let c1 = commit(
        &r,
        "feat: add a (#1)\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_abc",
        "2026-10-01T10:00:00Z",
        &[],
    )?;
    let c2 = commit(
        &r,
        "fix: repair b (#2)\n\nRegression from #1.\n\nCo-Authored-By: Claude Opus 4.8 (1M context) <noreply@anthropic.com>",
        "2026-10-02T10:00:00Z",
        &[],
    )?;
    commit(&r, &format!("Revert \"feat: add a (#1)\" (#3)\n\nThis reverts commit {}.", c1), "2026-10-03T10:00:00Z", &[])?;
    g(&r, &["checkout", "-q", "-b", "topic"], &[])?;
    commit(&r, "work on topic\n\nCo-Authored-By: Claude Opus 4.8 <noreply@anthropic.com>", "2026-10-04T10:00:00Z", &[])?;
    g(&r, &["checkout", "-q", "main"], &[])?;
    g(
        &r,
        &["merge", "-q", "--no-ff", "--no-gpg-sign", "-m", "Merge pull request #4 from x/topic", "topic"],
        &[
            ("GIT_AUTHOR_DATE", "2026-10-05T10:00:00Z"),
            ("GIT_COMMITTER_DATE", "2026-10-05T10:00:00Z"),
            ("GIT_AUTHOR_NAME", "GitHub"),
            ("GIT_AUTHOR_EMAIL", "noreply@github.com"),
        ],
    )?;
    commit(&r, "fix: tidy (#5)\n\nDry run: #1 #2 #3 still green.", "2026-10-06T09:00:00Z", &[])?;
    commit(&r, "docs: typo", "2026-10-06T10:00:00Z", &[])?;
    commit(
        &r,
        "chore(deps): bump x (#6)",
        "2026-10-07T10:00:00Z",
        &[("GIT_AUTHOR_NAME", "dependabot[bot]"), ("GIT_AUTHOR_EMAIL", "49699333+dependabot[bot]@users.noreply.github.com")],
    )?;
    commit(&r, &format!("chore: back out b (#7)\n\nThis reverts commit {}.", &c2[..10]), "2026-10-08T10:00:00Z", &[])?;
    Ok(r)
}

fn kinds(u: &V) -> Vec<String> {
    match u.get("signals") {
        Some(V::List(l)) => l.iter().filter_map(|s| s.get("kind").and_then(V::as_str).map(str::to_string)).collect(),
        _ => vec![],
    }
}

fn sig(k: &str) -> V {
    dict(vec![("kind", V::s(k))])
}

fn bare(signals: Vec<V>, g: V) -> V {
    dict(vec![("signals", V::List(signals)), ("flags", V::List(vec![])), ("g", g)])
}

fn good_entry() -> V {
    dict(vec![
        ("id", V::s("I1")),
        ("kind", V::s("escape")),
        ("status", V::s("closed")),
        ("change", dict(vec![("repo", V::s("r")), ("pr", V::Int(1)), ("model", V::s("human-only"))])),
        ("net", dict(vec![("class", V::s("vacuous-gate")), ("source", V::s("manual"))])),
        (
            "why",
            dict(vec![
                ("classifier", V::s("gate could not fail")),
                ("source", V::s("manual")),
                ("evidence", V::List(vec![V::s("https://github.com/pulseengine/r/pull/1")])),
            ]),
        ),
        (
            "countermeasure",
            dict(vec![
                ("gate", V::s("g")),
                ("merged", V::Bool(true)),
                ("pr", V::s("https://github.com/pulseengine/r/pull/2")),
                ("negative_control", V::s("red on old bug: https://x/run/1")),
            ]),
        ),
    ])
}

fn with(mut e: V, path: &[&str], key: &str, val: V) -> V {
    let mut cur = &mut e;
    for p in path {
        cur = cur.get_mut(p).expect("path");
    }
    cur.set(key, val);
    e
}

fn run(fails: &mut Vec<String>) -> Result<(), Crash> {
    let mut check = |cond: bool, what: String| {
        if !cond {
            fails.push(what);
        }
    };

    // 1. Wilson against hand-computed values
    let (lo, hi) = wilson(0, 20)?.expect("n > 0");
    check(lo == 0.0 && (hi - 0.16113).abs() < 1e-4, format!("wilson 0/20 upper {:.5} != 0.16113", hi));
    let (lo, hi) = wilson(3, 100)?.expect("n > 0");
    check(
        (lo - 0.010256).abs() < 1e-4 && (hi - 0.084502).abs() < 1e-4,
        format!("wilson 3/100 = [{:.5}, {:.5}], want [0.01026, 0.08450]", lo, hi),
    );
    check(wilson(0, 0)?.is_none() && matches!(rate(0, 0)?.get("per100"), Some(V::None)), "n=0 must be n/a".into());
    let f = fmt_rate(&rate(3, 100)?)?;
    check(f == "3.0 [1.0, 8.5] (3/100)", format!("fmt_rate 3/100 gave {}", f));

    // 2. authoring class
    let co = |m: &str| format!("x\n\nCo-Authored-By: Claude {} <noreply@anthropic.com>", m);
    let hu = vec![("Ann".to_string(), "ann@example.org".to_string())];
    check(model_class(&[co("Opus 5.5")], &hu) == "claude-opus-5.5", "named model".into());
    check(model_class(&[co("Opus 4.8 (1M context)")], &hu) == "claude-opus-4.8", "model with parenthetical".into());
    check(model_class(&[co("Opus 5.5"), co("Sonnet 4.5")], &hu) == "mixed", "two models must be mixed".into());
    check(
        model_class(&["x\n\nCo-Authored-By: Claude <noreply@anthropic.com>".into()], &hu) == "claude-unnamed",
        "unnamed trailer".into(),
    );
    check(model_class(&["x\n\nhttps://claude.ai/code/session_X1".into()], &hu) == "claude-unnamed", "session link only".into());
    check(
        model_class(&["x".into()], &[("Claude".into(), "noreply@anthropic.com".into())]) == "claude-unnamed",
        "anthropic author".into(),
    );
    check(model_class(&["x".into()], &hu) == "human-only", "no marker is human-only".into());
    check(
        model_class(&["x".into()], &[("dependabot[bot]".into(), "1+dependabot[bot]@users.noreply.github.com".into())]) == "bot",
        "bot author".into(),
    );
    check(
        change_type("feat(x)!: y") == "feat" && change_type("Revert \"a\"") == "revert" && change_type("Update readme") == "non-conventional",
        "change type".into(),
    );

    // 3. git parsing, unit grouping, revert and hotfix linkage on a real repo
    let units = {
        let td = Scratch::new("selftest");
        let repo = fixture_repo(&td.0)?;
        let rows = first_parent_log(&repo, "main", None, None)?;
        let mut units = build_units("fx", &rows, &[])?;
        revert_signals(&mut units)?;
        hotfix_signals(&mut units)?;
        units
    };
    check(units.len() == 8, format!("want 8 units on first-parent main, got {}", units.len()));
    if units.len() == 8 {
        let prs: Vec<V> = units.iter().map(|u| u.get("pr").cloned().unwrap_or(V::None)).collect();
        let want: Vec<V> = [Some(1), Some(2), Some(3), Some(4), Some(5), None, Some(6), Some(7)]
            .iter()
            .map(|p| p.map_or(V::None, V::Int))
            .collect();
        check(prs == want, format!("PR numbers {}", crate::pyval::repr(&V::List(prs.clone()))));
        let models: Vec<String> = units.iter().map(|u| u.get("model").map(crate::pyval::py_str).unwrap_or_default()).collect();
        check(
            models
                == [
                    "claude-opus-5.5", "claude-opus-4.8", "human-only", "claude-opus-4.8", "human-only", "human-only", "bot",
                    "human-only",
                ],
            format!("models {:?}", models),
        );
        let mut k1 = kinds(&units[0]);
        k1.sort();
        check(k1 == ["hotfix-ref", "revert"], format!("#1 signals {:?}", k1));
        let k2 = kinds(&units[1]);
        check(k2 == ["revert"], format!("#2 reverted by sha only (no Revert subject): {:?}", k2));
        check(units[2..].iter().all(|u| kinds(u).is_empty()), "only #1 and #2 may carry signals".into());
        check(
            matches!(units[5].get("flags"), Some(V::List(l)) if l.len() == 1 && l[0] == V::s("no-pr")),
            "direct push flagged no-pr".into(),
        );
        let k1h: Vec<V> = match units[0].get("signals") {
            Some(V::List(l)) => l.iter().filter(|s| s.get("kind") == Some(&V::s("hotfix-ref"))).cloned().collect(),
            _ => vec![],
        };
        check(
            k1h.first().and_then(|s| s.get("by_pr")) == Some(&V::List(vec![V::Int(2)])),
            format!(
                "hotfix-ref on #1 must come from #2 only (not a revert, not an inventory line): {}",
                crate::pyval::repr(&V::List(k1h.clone()))
            ),
        );
        check(
            units[0].get("sessions") == Some(&V::List(vec![V::s("https://claude.ai/code/session_abc")])),
            "session".into(),
        );
    }

    // 5. outcome: an ejection is a catch and an owner-def incident, not an escape
    let u = bare(vec![sig("pr-red"), sig("mq-ejected")], V::None);
    let o = outcome(&u)?;
    check(
        !o.escape && !o.strict && o.caught && o.incident,
        "ejection must be a catch and an owner-def incident, not an escape".into(),
    );
    let twenty: Vec<V> = (0..20).map(|_| bare(vec![], V::s("x"))).collect();
    let agg = aggregate(&twenty, &|v| Ok(item(v, "g")?.clone()))?;
    let a = item(&agg, "x")?;
    let esc = item(a, "escape")?;
    let hi = match esc.get("hi") {
        Some(V::Float(f)) => *f,
        _ => f64::NAN,
    };
    check(
        esc.get("per100") == Some(&V::Float(0.0))
            && (hi - 16.11).abs() < 0.01
            && matches!(item(a, "catch_share")?.get("per100"), Some(V::None)),
        format!("aggregate 0/20 {}", crate::pyval::repr(esc)),
    );
    let mut mix = vec![bare(vec![sig("main-red"), sig("revert")], V::Int(1))];
    mix.extend((0..99).map(|_| bare(vec![], V::Int(1))));
    let a1 = aggregate(&mix, &|v| Ok(item(v, "g")?.clone()))?;
    check(item(item(first(&a1)?, "escape")?, "k")? == &V::Int(1), "a unit with two signals counts once".into());
    let hx = vec![bare(vec![sig("hotfix-ref")], V::Int(1))];
    let a2 = aggregate(&hx, &|v| Ok(item(v, "g")?.clone()))?;
    let a2 = first(&a2)?;
    check(
        item(item(a2, "escape")?, "k")? == &V::Int(1) && item(item(a2, "strict")?, "k")? == &V::Int(0),
        "strict escape must exclude hotfix-ref".into(),
    );

    // 6. ledger closure rule
    let good = good_entry();
    let errs = check_entries(std::slice::from_ref(&good))?;
    check(errs.is_empty(), format!("valid closed entry rejected: {:?}", errs));
    for (key, val, what) in [
        ("negative_control", V::s(""), "no negative control"),
        ("negative_control", V::s("seen red, trust me"), "control w/o link"),
        ("merged", V::Bool(false), "unmerged countermeasure"),
        ("pr", V::s("fix later"), "countermeasure not a PR URL"),
    ] {
        let e = with(good.clone(), &["countermeasure"], key, val);
        check(!check_entries(&[e])?.is_empty(), format!("closed entry with {} accepted", what));
    }
    let e = with(good.clone(), &["net"], "class", V::s("bad luck"));
    check(!check_entries(&[e])?.is_empty(), "unknown net class accepted".into());
    check(!check_entries(&[good.clone(), good.clone()])?.is_empty(), "duplicate id accepted".into());

    let unit = |pr: i128, sha: &str| {
        dict(vec![
            ("repo", V::s("r")),
            ("pr", V::Int(pr)),
            ("shas", V::List(vec![V::s(sha)])),
            ("signals", V::List(vec![])),
        ])
    };
    let mut lu = vec![unit(1, "abc1"), unit(2, "def2")];
    let e1 = with(with(good.clone(), &[], "id", V::s("E")), &[], "change", dict(vec![("repo", V::s("r")), ("pr", V::Int(1))]));
    let n1 = with(
        with(with(good.clone(), &[], "id", V::s("N")), &[], "kind", V::s("near-miss")),
        &[],
        "change",
        dict(vec![("repo", V::s("r")), ("pr", V::Int(2))]),
    );
    apply_ledger(&mut lu, &[e1, n1])?;
    check(
        kinds(&lu[0]).len() == 1 && kinds(&lu[1]).is_empty() && outcome(&lu[0])?.escape,
        "a ledger escape must count as an escape; a near-miss must not".into(),
    );

    // 7. rendering: kiln titles withheld, no local paths
    let ku = dict(vec![
        ("repo", V::s("kiln")),
        ("pr", V::Int(9)),
        ("sha", V::s(&"k".repeat(40))),
        ("shas", V::List(vec![V::s(&"k".repeat(40))])),
        ("date", V::s("2026-10-01T00:00:00Z")),
        ("month", V::s("2026-10")),
        ("type", V::s("fix")),
        ("model", V::s("human-only")),
        ("subject", V::s("fix: secret detail")),
        ("sessions", V::List(vec![])),
        ("flags", V::List(vec![])),
        ("signals", V::List(vec![sig("main-red")])),
    ]);
    let ab = dict(vec![("since", V::s("a")), ("until", V::s("b"))]);
    let md = render_md(&summarise(std::slice::from_ref(&ku), &[],&ab, &["kiln".into()], true, "2026-10-29T00:00Z")?, "")?;
    check(
        !md.contains("secret detail") && md.contains("(title withheld)"),
        "a withheld repo's title must stay withheld even with --titles".into(),
    );
    let mut ku2 = ku.clone();
    ku2.set("repo", V::s("other"));
    ku2.set("subject", V::s("fix: plain detail"));
    let md = render_md(&summarise(&[ku2], &[], &ab, &["other".into()], false, "2026-10-29T00:00Z")?, "")?;
    check(!md.contains("plain detail") && !md.contains("| title |"), "no titles in the default (committed) output".into());
    check(!md.contains("/Users/") && !md.contains(".cache"), "no local path in report".into());

    // 9. monthly run: window, trend append-only, loud failures
    let mw = |m: &str, t: Option<(i64, u32, u32)>| month_window(m, t);
    check(
        mw("2026-02", None) == Ok(("2026-02-01".into(), "2026-02-28".into(), "2026-02".into())),
        "month_window 2026-02".into(),
    );
    check(
        mw("previous", Some((2027, 1, 2))) == Ok(("2026-12-01".into(), "2026-12-31".into(), "2026-12".into())),
        "month_window previous across a year boundary".into(),
    );
    check(mw("2026-13", None).is_err(), "month_window must reject 2026-13".into());
    let mu: Vec<V> = (0..10)
        .map(|i| {
            let mut u = ku.clone();
            let sha = format!("{:040x}", i);
            u.set("sha", V::s(&sha));
            u.set("shas", V::List(vec![V::s(&sha)]));
            let sigs = if i < 2 {
                vec![dict(vec![("kind", V::s("revert")), ("by_sha", V::s("x")), ("by_pr", V::Int(9))])]
            } else {
                vec![]
            };
            u.set("signals", V::List(sigs));
            u
        })
        .collect();
    let win = dict(vec![("since", V::s("2026-02-01")), ("until", V::s("2026-02-28")), ("month", V::s("2026-02"))]);
    let mres = summarise(&mu, &[], &win, &["other".into()], false, "2026-03-01T00:00Z")?;
    let tr = append_trend(&V::Dict(vec![]), &mres)?.map_err(Crash)?;
    let e = item(item(&tr, "months")?, "2026-02")?.clone();
    check(
        e.get("n") == Some(&V::Int(10))
            && e.get("escape_k") == Some(&V::Int(2))
            && e.get("escape_per100") == Some(&V::Float(20.0))
            && e.get("strict_per100") == Some(&V::Float(20.0))
            && e.has("by_model"),
        format!("trend entry wrong: {}", crate::pyval::repr(&e)),
    );
    let mut m3 = mres.clone();
    m3.set("window", dict(vec![("month", V::s("2026-03"))]));
    let tr2 = append_trend(&tr, &m3)?.map_err(Crash)?;
    let ms = item(&tr2, "months")?;
    let keys: Vec<String> = match ms {
        V::Dict(d) => d.iter().map(|(k, _)| crate::pyval::py_str(k)).collect(),
        _ => vec![],
    };
    check(
        keys == ["2026-02", "2026-03"] && item(ms, "2026-02")? == &e,
        "a new month must be appended beside the old".into(),
    );
    let mut no_month = mres.clone();
    no_month.set("window", dict(vec![("since", V::s("a"))]));
    let mut empty = mres.clone();
    let mut h = item(&mres, "headline")?.clone();
    h.set("merges", V::Int(0));
    empty.set("headline", h);
    for (what, bad, base) in [
        ("a month already in the trend", &mres, &tr),
        ("a run without window.month", &no_month, &V::Dict(vec![])),
        ("an empty month", &empty, &V::Dict(vec![])),
    ] {
        check(append_trend(base, bad)?.is_err(), format!("{} must be refused", what));
    }
    Ok(())
}

fn first(d: &V) -> Result<&V, Crash> {
    match d {
        V::Dict(items) if !items.is_empty() => Ok(&items[0].1),
        _ => Err(Crash("empty aggregate".into())),
    }
}

/// Returns (stdout line, failure lines for stderr, exit code).
pub fn self_test() -> (String, Vec<String>, i32) {
    let mut fails = vec![];
    if let Err(c) = run(&mut fails) {
        fails.push(format!("crashed: {}", c.0));
    }
    let err: Vec<String> = fails.iter().map(|f| format!("self-test FAIL: {}", f)).collect();
    let out = format!(
        "incident-ledger self-test: {} ({} failure(s))",
        if fails.is_empty() { "ok" } else { "FAIL" },
        fails.len()
    );
    (out, err, if fails.is_empty() { 0 } else { 1 })
}
