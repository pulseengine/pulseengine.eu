//! git log parsing (_parse_log, first_parent_log, commit_before), merge units
//! (build_units), the offline signals (revert, hotfix-ref, merge-guard) and
//! outcome / aggregate / public_unit / incident_rows.
//!
//! A unit is a [`V`] dict with the script's keys in the script's order, so
//! every output keeps CPython's key order.

use crate::classify::{
    change_type, model_class, pr_merge, pr_refs, pr_subj, rate, revert_subj, reverts, session_links, ts, ts_days,
    ts_lt,
};
use crate::pyval::{check_hashable, dget, dict, item, list_of_str, py_dict, py_iter, py_sorted, py_str, str_or_empty, Crash, V};
use crate::text::{self, first_line, int_of_digits, prefix};
use std::path::Path;
use std::process::Command;

pub const ESCAPES: [&str; 5] = ["main-red", "revert", "hotfix-ref", "merge-guard", "ledger"];
pub const STRICT: [&str; 4] = ["main-red", "revert", "merge-guard", "ledger"];
pub const CATCHES: [&str; 2] = ["pr-red", "mq-ejected"];
pub const HOTFIX_DAYS: i128 = 14;
pub const REDACT_TITLES: [&str; 1] = ["kiln"];

// ── git ─────────────────────────────────────────────────────────────────────

/// One first-parent commit as `_parse_log` and `first_parent_log` build it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub sha: String,
    pub parents: Vec<String>,
    pub date: String,
    pub an: String,
    pub ae: String,
    pub msg: String,
    /// (name, email, message) of the side branch of a true merge.
    pub extra: Vec<(String, String, String)>,
}

pub const FMT: &str = "%H%x1f%P%x1f%cI%x1f%an%x1f%ae%x1f%B%x1e";

/// `git -C repo args...` with `check=True, text=True`: a non-zero exit or
/// undecodable output is a crash; newlines are universal ("\r\n", "\r" -> "\n").
pub fn git(repo: &Path, args: &[&str]) -> Result<String, Crash> {
    let o = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| Crash(format!("FileNotFoundError: git: {}", e)))?;
    if !o.status.success() {
        return Err(Crash(format!(
            "CalledProcessError: git {} exited {}: {}",
            args.join(" "),
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stderr).trim()
        )));
    }
    let s = String::from_utf8(o.stdout).map_err(|_| Crash("UnicodeDecodeError: git output".into()))?;
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

pub fn parse_log(out: &str) -> Result<Vec<Row>, Crash> {
    let mut rows = vec![];
    for rec in out.split('\x1e') {
        let rec = rec.trim_start_matches('\n');
        if text::strip(rec).is_empty() {
            continue;
        }
        let parts: Vec<&str> = rec.splitn(6, '\x1f').collect();
        if parts.len() != 6 {
            return Err(Crash(format!("ValueError: not enough values to unpack (expected 6, got {})", parts.len())));
        }
        rows.push(Row {
            sha: parts[0].into(),
            parents: text::split_ws(parts[1]),
            date: parts[2].into(),
            an: parts[3].into(),
            ae: parts[4].into(),
            msg: text::strip(parts[5]).into(),
            extra: vec![],
        });
    }
    Ok(rows)
}

pub fn first_parent_log(repo: &Path, branch: &str, since: Option<&str>, until: Option<&str>) -> Result<Vec<Row>, Crash> {
    let fmt = format!("--format={}", FMT);
    let mut args: Vec<String> = vec!["log".into(), "--first-parent".into(), "--reverse".into(), fmt.clone(), branch.into()];
    if let Some(s) = since.filter(|s| !s.is_empty()) {
        args.push(format!("--since={}", s));
    }
    if let Some(u) = until.filter(|u| !u.is_empty()) {
        args.push(format!("--until={}", u));
    }
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut rows = parse_log(&git(repo, &a)?)?;
    for r in rows.iter_mut() {
        if r.parents.len() > 1 {
            // a true merge: trailers live on the branch
            let range = format!("{}..{}", r.parents[0], r.parents[1]);
            let side = parse_log(&git(repo, &["log", &fmt, &range])?)?;
            r.extra = side.into_iter().map(|s| (s.an, s.ae, s.msg)).collect();
        }
    }
    Ok(rows)
}

pub fn commit_before(repo: &Path, branch: &str, since: &str) -> Result<Option<String>, Crash> {
    let until = format!("--until={}", since);
    let out = git(repo, &["log", "--first-parent", "-1", &until, "--format=%H", branch])?;
    let out = text::strip(&out);
    Ok(if out.is_empty() { None } else { Some(out.to_string()) })
}

// ── units ───────────────────────────────────────────────────────────────────

fn strs(v: &V) -> Vec<String> {
    match v {
        V::List(l) => l.iter().map(py_str).collect(),
        _ => vec![],
    }
}

fn author_pairs(v: &V) -> Vec<(String, String)> {
    match v {
        V::List(l) => l
            .iter()
            .filter_map(|p| match p {
                V::List(x) if x.len() == 2 => Some((py_str(&x[0]), py_str(&x[1]))),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

fn push(list: &mut V, x: V) {
    if let V::List(l) = list {
        l.push(x);
    }
}

fn field<'a>(u: &'a mut V, k: &str) -> &'a mut V {
    u.get_mut(k).expect("unit field")
}

/// Group first-parent commits into merge units (one per PR, else per sha).
/// pr_of_sha: sha -> PR number, from the API (empty offline).
pub fn build_units(repo_name: &str, rows: &[Row], pr_of_sha: &[(String, V)]) -> Result<Vec<V>, Crash> {
    let mut units: Vec<V> = vec![];
    let mut by_pr: Vec<(V, usize)> = vec![];
    for r in rows {
        let subject = if r.msg.is_empty() { "" } else { first_line(&r.msg) };
        let m = pr_subj(subject).or_else(|| pr_merge(subject));
        let pr = match m {
            Some(d) => V::Int(int_of_digits(&d)?),
            None => pr_of_sha.iter().find(|(s, _)| *s == r.sha).map(|(_, p)| p.clone()).unwrap_or(V::None),
        };
        let mut msgs = vec![V::Str(r.msg.clone())];
        msgs.extend(r.extra.iter().map(|x| V::Str(x.2.clone())));
        let mut authors = vec![V::List(vec![V::Str(r.an.clone()), V::Str(r.ae.clone())])];
        authors.extend(r.extra.iter().map(|x| V::List(vec![V::Str(x.0.clone()), V::Str(x.1.clone())])));
        if r.parents.len() > 1 && authors.len() > 1 {
            // GitHub is the merge's author; skip it
            authors.remove(0);
        }
        if !matches!(pr, V::None) {
            check_hashable(&pr)?;
            if let Some((_, idx)) = by_pr.iter().find(|(p, _)| *p == pr) {
                let u = &mut units[*idx];
                push(field(u, "shas"), V::Str(r.sha.clone()));
                u.set("sha", V::Str(r.sha.clone()));
                u.set("date", V::Str(r.date.clone()));
                for x in msgs {
                    push(field(u, "_msgs"), x);
                }
                for x in authors {
                    push(field(u, "_authors"), x);
                }
                continue;
            }
        }
        let mut u = dict(vec![
            ("repo", V::s(repo_name)),
            ("pr", pr.clone()),
            ("sha", V::Str(r.sha.clone())),
            ("shas", V::List(vec![V::Str(r.sha.clone())])),
            ("date", V::Str(r.date.clone())),
            ("subject", V::s(subject)),
            ("type", V::Str(change_type(subject))),
            ("_msgs", V::List(msgs)),
            ("_authors", V::List(authors)),
            ("signals", V::List(vec![])),
            ("flags", V::List(vec![])),
        ]);
        if matches!(pr, V::None) {
            push(field(&mut u, "flags"), V::s("no-pr"));
        }
        units.push(u);
        if !matches!(pr, V::None) {
            by_pr.push((pr, units.len() - 1));
        }
    }
    for u in units.iter_mut() {
        let date = py_str(item(u, "date")?);
        let msgs = strs(item(u, "_msgs")?);
        let authors = author_pairs(item(u, "_authors")?);
        u.set("month", V::s(prefix(&date, 7)));
        u.set("model", V::Str(model_class(&msgs, &authors)));
        u.set("sessions", list_of_str(&session_links(&msgs)));
    }
    Ok(units)
}

fn kinds(u: &V) -> Result<Vec<V>, Crash> {
    let mut out = vec![];
    for s in py_iter(item(u, "signals")?)? {
        out.push(item(&s, "kind")?.clone());
    }
    Ok(out)
}

fn has_kind(u: &V, k: &str) -> Result<bool, Crash> {
    Ok(kinds(u)?.iter().any(|x| x.as_str() == Some(k)))
}

fn shas(u: &V) -> Result<Vec<String>, Crash> {
    Ok(py_iter(item(u, "shas")?)?.iter().map(py_str).collect())
}

pub fn revert_signals(units: &mut [V]) -> Result<(), Crash> {
    for i in 0..units.len() {
        let msgs = py_iter(item(&units[i], "_msgs")?)?;
        let by_sha = item(&units[i], "sha")?.clone();
        let by_pr = item(&units[i], "pr")?.clone();
        for msg in msgs {
            let msg = py_str(&msg);
            let targets = reverts(&msg);
            let m = revert_subj(if msg.is_empty() { "" } else { first_line(&msg) });
            for t in units[..i].iter_mut() {
                let ts_ = shas(t)?;
                let mut hit = targets.iter().any(|x| ts_.iter().any(|s| s.starts_with(x.as_str())));
                if !hit {
                    if let Some(g) = &m {
                        if *item(t, "subject")? == V::Str(g.clone()) {
                            hit = true;
                        }
                    }
                }
                if hit && !has_kind(t, "revert")? {
                    push(
                        field(t, "signals"),
                        dict(vec![("kind", V::s("revert")), ("by_sha", by_sha.clone()), ("by_pr", by_pr.clone())]),
                    );
                }
            }
        }
    }
    Ok(())
}

pub fn hotfix_signals(units: &mut [V]) -> Result<(), Crash> {
    // by_pr = {u["pr"]: u for u in units if u["pr"] is not None}: the last wins
    let mut by_pr: Vec<(V, usize)> = vec![];
    for (i, u) in units.iter().enumerate() {
        let pr = item(u, "pr")?;
        if matches!(pr, V::None) {
            continue;
        }
        check_hashable(pr)?;
        match by_pr.iter_mut().find(|(p, _)| p == pr) {
            Some(slot) => slot.1 = i,
            None => by_pr.push((pr.clone(), i)),
        }
    }
    for i in 0..units.len() {
        let ty = item(&units[i], "type")?.clone();
        if !(ty == V::s("fix") || ty == V::s("revert")) {
            continue;
        }
        let mut refs: Vec<i128> = vec![];
        for msg in py_iter(item(&units[i], "_msgs")?)? {
            let msg = py_str(&msg);
            for line in text::splitlines(&msg) {
                let mut found = pr_refs(line)?;
                found.sort();
                found.dedup();
                if found.len() < 3 {
                    // a line listing 3+ PRs is an inventory
                    refs.extend(found);
                }
            }
        }
        refs.sort();
        refs.dedup();
        let upr = item(&units[i], "pr")?.clone();
        refs.retain(|n| V::Int(*n) != upr);
        let usha = item(&units[i], "sha")?.clone();
        let ud = ts(&py_str(item(&units[i], "date")?))?;
        for n in refs {
            let Some(&(_, t)) = by_pr.iter().find(|(p, _)| *p == V::Int(n)) else {
                continue;
            };
            if t == i {
                continue;
            }
            let mut charged = false;
            for s in py_iter(item(&units[t], "signals")?)? {
                if item(&s, "kind")? == &V::s("revert") && dget(&s, "by_sha")?.cloned().unwrap_or(V::None) == usha {
                    charged = true;
                    break;
                }
            }
            if charged {
                continue; // already charged as a revert by this unit
            }
            let td = ts(&py_str(item(&units[t], "date")?))?;
            if ts_lt(td, ud)? && ts_days(ud, td)? <= HOTFIX_DAYS {
                let sigs = field(&mut units[t], "signals");
                let V::List(sl) = sigs else { continue };
                let mut old = None;
                for (k, s) in sl.iter().enumerate() {
                    if item(s, "kind")? == &V::s("hotfix-ref") {
                        old = Some(k);
                        break;
                    }
                }
                match old {
                    Some(k) => {
                        let mut set: Vec<V> = vec![];
                        for x in py_iter(item(&sl[k], "by_pr")?)?.into_iter().chain(std::iter::once(upr.clone())) {
                            check_hashable(&x)?;
                            if !set.contains(&x) {
                                set.push(x);
                            }
                        }
                        sl[k].set("by_pr", V::List(py_sorted(set)?));
                    }
                    None => sl.push(dict(vec![("kind", V::s("hotfix-ref")), ("by_pr", V::List(vec![upr.clone()]))])),
                }
            }
        }
    }
    Ok(())
}

/// guards: (sha prefix, issue url) for this repo.
pub fn guard_signals(units: &mut [V], guards: &[(String, String)]) -> Result<(), Crash> {
    for (sha, url) in guards {
        for u in units.iter_mut() {
            if shas(u)?.iter().any(|s| s.starts_with(sha.as_str())) {
                push(field(u, "signals"), dict(vec![("kind", V::s("merge-guard")), ("evidence", V::s(url))]));
            }
        }
    }
    Ok(())
}

// ── outcome and aggregates ──────────────────────────────────────────────────

pub struct Outcome {
    pub escape: bool,
    pub strict: bool,
    pub caught: bool,
    pub incident: bool,
}

pub fn outcome(u: &V) -> Result<Outcome, Crash> {
    let ks = kinds(u)?;
    for k in &ks {
        check_hashable(k)?;
    }
    let any = |set: &[&str]| ks.iter().any(|k| set.iter().any(|x| k.as_str() == Some(x)));
    let esc = any(&ESCAPES);
    Ok(Outcome { escape: esc, strict: any(&STRICT), caught: any(&CATCHES), incident: esc || any(&["mq-ejected"]) })
}

pub fn outcome_v(o: &Outcome) -> Vec<(&'static str, V)> {
    vec![
        ("escape", V::Bool(o.escape)),
        ("strict", V::Bool(o.strict)),
        ("caught", V::Bool(o.caught)),
        ("incident", V::Bool(o.incident)),
    ]
}

/// `aggregate(units, key)`: groups in sorted key order.
pub fn aggregate(units: &[V], key: &dyn Fn(&V) -> Result<V, Crash>) -> Result<V, Crash> {
    let mut groups: Vec<(V, Vec<&V>)> = vec![];
    for u in units {
        let g = key(u)?;
        check_hashable(&g)?;
        match groups.iter_mut().find(|(k, _)| *k == g) {
            Some((_, us)) => us.push(u),
            None => groups.push((g, vec![u])),
        }
    }
    let order = py_sorted(groups.iter().map(|(k, _)| k.clone()).collect())?;
    let mut out = V::Dict(vec![]);
    for g in order {
        let us = &groups.iter().find(|(k, _)| *k == g).expect("group").1;
        let n = us.len() as i128;
        let mut esc = 0;
        let mut strict = 0;
        let mut inc = 0;
        let mut cau = 0;
        for u in us {
            let o = outcome(u)?;
            esc += o.escape as i128;
            strict += o.strict as i128;
            inc += o.incident as i128;
            cau += o.caught as i128;
        }
        crate::pyval::dict_set(
            &mut out,
            g,
            dict(vec![
                ("merges", V::Int(n)),
                ("escape", rate(esc, n)?),
                ("strict", rate(strict, n)?),
                ("incident", rate(inc, n)?),
                ("caught", rate(cau, n)?),
                ("catch_share", rate(cau, cau + esc)?),
            ]),
        );
    }
    Ok(out)
}

pub fn public_unit(u: &V) -> Result<V, Crash> {
    let mut o = vec![];
    for k in ["repo", "pr", "sha", "date", "month", "type", "model", "signals", "flags"] {
        o.push((k, item(u, k)?.clone()));
    }
    o.extend(outcome_v(&outcome(u)?));
    Ok(dict(o))
}

// ── ledger matching ─────────────────────────────────────────────────────────

pub fn match_ledger(entry: &V, u: &V) -> Result<bool, Crash> {
    let empty = V::Dict(vec![]);
    let ch = dget(entry, "change")?.unwrap_or(&empty);
    let repo = dget(ch, "repo")?.cloned().unwrap_or(V::None);
    if repo != *item(u, "repo")? {
        return Ok(false);
    }
    if let Some(pr) = dget(ch, "pr")? {
        if !matches!(pr, V::None) && pr == item(u, "pr")? {
            return Ok(true);
        }
    }
    let sha = str_or_empty(dget(ch, "merge_sha")?);
    if sha.is_empty() {
        return Ok(false);
    }
    Ok(shas(u)?.iter().any(|s| s.starts_with(sha.as_str())))
}

/// A manually found escape counts: it adds a `ledger` signal to its merge.
pub fn apply_ledger(units: &mut [V], entries: &[V]) -> Result<(), Crash> {
    for e in entries {
        if dget(e, "kind")?.cloned().unwrap_or(V::None) != V::s("escape") {
            continue;
        }
        for u in units.iter_mut() {
            if !match_ledger(e, u)? {
                continue;
            }
            let mut dup = false;
            for s in py_iter(item(u, "signals")?)? {
                if item(&s, "kind")? == &V::s("ledger") && dget(&s, "id")?.cloned().unwrap_or(V::None) == *item(e, "id")? {
                    dup = true;
                    break;
                }
            }
            if !dup {
                let id = item(e, "id")?.clone();
                push(field(u, "signals"), dict(vec![("kind", V::s("ledger")), ("id", id)]));
            }
        }
    }
    Ok(())
}

pub fn incident_rows(units: &[V], entries: &[V], titles: bool) -> Result<Vec<V>, Crash> {
    let mut rows = vec![];
    for u in units {
        if !item(u, "signals")?.truthy() {
            continue;
        }
        let mut led = vec![];
        for e in entries {
            if match_ledger(e, u)? {
                led.push(item(e, "id")?.clone());
            }
        }
        let o = outcome(u)?;
        let mut row = vec![
            ("repo", item(u, "repo")?.clone()),
            ("pr", item(u, "pr")?.clone()),
            ("sha", V::s(prefix(&py_str(item(u, "sha")?), 12))),
            ("date", V::s(prefix(&py_str(item(u, "date")?), 10))),
            ("model", item(u, "model")?.clone()),
            ("type", item(u, "type")?.clone()),
            ("sessions", item(u, "sessions")?.clone()),
            ("signals", item(u, "signals")?.clone()),
            ("escape", V::Bool(o.escape)),
            ("caught", V::Bool(o.caught)),
            ("ledger", V::List(led)),
        ];
        if titles {
            // local triage only; never in committed output
            let repo = item(u, "repo")?;
            let t = if REDACT_TITLES.iter().any(|r| repo.as_str() == Some(r)) {
                V::s("(title withheld)")
            } else {
                item(u, "subject")?.clone()
            };
            row.push(("title", t));
        }
        rows.push(dict(row));
    }
    Ok(rows)
}

/// `dict(e)` for each ledger entry (used by summarise).
pub fn copy_entry(e: &V) -> Result<V, Crash> {
    py_dict(e)
}
