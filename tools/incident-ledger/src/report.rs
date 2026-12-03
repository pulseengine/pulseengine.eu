//! summarise, render_md, month_window, trend_entry and append_trend.

use crate::classify::{civil_from_days, fmt_rate, month_days, rate};
use crate::pyval::{
    check_hashable, dget, dict, dict_has, dict_set, item, list_of_str, py_dict, py_iter, py_len, py_sorted, py_str,
    repr_str, Crash, V,
};
use crate::text::{self, is_digit};
use crate::units::{aggregate, copy_entry, incident_rows, match_ledger};

pub const METHOD: &str = "recorded per unit and never mixed silently:\n  escape (post-merge):\n    main-red    a push/merge_group GitHub Actions suite on the unit's sha concluded\n                FAILURE/TIMED_OUT/STARTUP_FAILURE and the previous run of the same\n                workflow on first-parent main was not red (a red streak is charged\n                to the commit that started it; path-filtered commits are skipped)\n    revert      a later unit says \"This reverts commit <sha>\" or is titled\n                Revert \"<this unit's subject>\"\n    hotfix-ref  a later fix:/revert unit, within 14 days, references this unit's\n                PR number (#N). Heuristic: a mention is not proof of causation\n    merge-guard a \"merge-guard: unchecked change on main (<sha12>)\" issue\n    ledger      a docs/incidents/ledger.yaml entry of kind escape names this merge\n                (a manually found escape, e.g. a harness defect fixed later)\n  catch (pre-merge):\n    pr-red      a PR commit before the head had a FAILURE/ERROR status rollup and\n                the head's rollup is SUCCESS (red that later went green). Rollup\n                level, so it includes non-required checks\n    mq-ejected  the PR was removed from the merge queue with reason failed_checks\n  flags (nets, not incidents):\n    merged-before-ci   a pull_request Actions suite on the head was still running\n                       at mergedAt\n    merged-red-head    the head's status rollup is FAILURE/ERROR yet it merged\n    no-pr              pushed to main without a PR";

// Instrument checks made by hand on the first run (2026-10-29). Re-measure and
// re-date these when the rules change; they are not re-derived on each run.
pub const CALIBRATION: &str = concat!(
    "Calibration, first run, 2026-10-29, by hand. hotfix-ref: of 15 randomly ",
    "sampled links, 9 named a real defect in the referenced merge and 6 were ",
    "mentions (a reference point, a fix credited to that PR, a list), so ",
    "precision is about 60% and the strict escape rate leaves it out. ",
    "merged-red-head: 4 sampled heads were red on an advisory check (2), a ",
    "failing audit on a dependabot bump (1) and failing clippy and tests on a ",
    "dependabot bump (1), so the flag mixes real overrides with advisory reds. ",
    "merged-before-ci: 4 of 4 sampled had pull_request checks still running at ",
    "mergedAt (required or not), all of which later passed or were cancelled."
);

fn s(v: &V) -> String {
    py_str(v)
}

fn md_table(title: &str, agg: &V, col: &str) -> Result<Vec<String>, Crash> {
    let mut lines = vec![
        format!("### {}", title),
        String::new(),
        format!(
            "| {} | merges | escape /100 [95% CI] | strict escape /100 | incident /100 (owner def.) | caught /100 | catch share % |",
            col
        ),
        "|---|---:|---|---|---|---|---|".to_string(),
    ];
    let V::Dict(items) = agg else {
        return Err(Crash(format!("AttributeError: '{}' object has no attribute 'items'", agg.type_name())));
    };
    for (g, a) in items {
        lines.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} |",
            s(g),
            s(item(a, "merges")?),
            fmt_rate(item(a, "escape")?)?,
            fmt_rate(item(a, "strict")?)?,
            fmt_rate(item(a, "incident")?)?,
            fmt_rate(item(a, "caught")?)?,
            fmt_rate(item(a, "catch_share")?)?
        ));
    }
    lines.push(String::new());
    Ok(lines)
}

fn kv_join(d: &V) -> Result<String, Crash> {
    let V::Dict(items) = d else {
        return Err(Crash("AttributeError: 'items'".into()));
    };
    Ok(items.iter().map(|(k, v)| format!("{} {}", s(k), s(v))).collect::<Vec<_>>().join(", "))
}

fn join_strs(v: &V, sep: &str) -> Result<String, Crash> {
    let mut parts = vec![];
    for x in py_iter(v)? {
        match x {
            V::Str(t) => parts.push(t),
            other => {
                return Err(Crash(format!("TypeError: sequence item: expected str instance, {} found", other.type_name())))
            }
        }
    }
    Ok(parts.join(sep))
}

pub fn render_md(res: &V, causes_md: &str) -> Result<String, Crash> {
    let h = item(res, "headline")?;
    let w = item(res, "window")?;
    let mut l: Vec<String> = vec![
        "# Incident ledger: run report".into(),
        String::new(),
        format!(
            "Generated {} by `scripts/incident-ledger.py run`. Window {} to {}, {} non-fork, non-archived repos. Snapshot: these numbers are from this run and drift on the next one.",
            s(item(res, "generated")?),
            s(item(w, "since")?),
            s(item(w, "until")?),
            py_len(item(res, "repos")?)?
        ),
        String::new(),
        "Unit: a merge to the default branch. Rates are merges with at least one signal per 100 merges, Wilson 95% interval, (k/n). Never read a bare count as a trend.".into(),
        String::new(),
        "## Headline".into(),
        String::new(),
        format!(
            "- Escape rate (post-merge: main-red, revert, hotfix-ref, merge-guard, or a ledger entry of kind escape): **{}** per 100 merges",
            fmt_rate(item(h, "escape")?)?
        ),
        format!(
            "- Strict escape rate, the same without hotfix-ref (a heuristic; see Method): **{}**",
            fmt_rate(item(h, "strict")?)?
        ),
        format!(
            "- Incident rate, owner definition (escape or merge-queue ejection): **{}**",
            fmt_rate(item(h, "incident")?)?
        ),
        format!(
            "- Caught before merge (red PR commit later fixed, or queue ejection on failed checks): **{}**",
            fmt_rate(item(h, "caught")?)?
        ),
        format!("- Catch share, caught / (caught + escaped): **{}** percent", fmt_rate(item(h, "catch_share")?)?),
        String::new(),
        format!("Signal counts (a unit can carry several): {}.", kv_join(item(res, "signal_counts")?)?),
        format!("Net flags: {}.", kv_join(item(res, "flag_counts")?)?),
        String::new(),
    ];
    l.extend(md_table("By authoring class", item(res, "by_model")?, "class")?);
    l.push("`human-only` means no agent marker, not proven human: agents commit under the owner's account. The classes are confounded by repo and month (one model dominates each period and each repo mix), so this table is not a model comparison; overlapping intervals mean no detectable difference.".into());
    l.push(String::new());
    l.extend(md_table("By change type", item(res, "by_type")?, "type")?);
    l.extend(md_table("By month", item(res, "by_month")?, "month")?);
    l.extend(md_table("By repo", item(res, "by_repo")?, "repo")?);
    if let Some(b) = res.get("baseline").filter(|b| b.truthy()) {
        l.extend(["## Baseline (weak)".into(), String::new(), s(item(b, "note")?), String::new()]);
        l.extend(md_table("Pre-agent window vs agent era, same repos, same signals", item(b, "table")?, "era")?);
        l.extend([format!("Excluded from the baseline: {}", join_strs(item(b, "excluded")?, "; ")?), String::new()]);
    }
    l.extend([
        "## Seeded and triaged entries".into(),
        String::new(),
        "| id | kind | status | change | net | why | countermeasure |".into(),
        "|---|---|---|---|---|---|---|".into(),
    ]);
    for e in py_iter(item(res, "ledger")?)? {
        let ch = item(&e, "change")?;
        let r = if dget(ch, "pr")?.is_some_and(V::truthy) {
            format!("{}#{}", s(item(ch, "repo")?), s(item(ch, "pr")?))
        } else {
            s(item(ch, "repo")?)
        };
        let cm = item(&e, "countermeasure")?;
        let mech = match dget(&e, "_found")? {
            None | Some(V::None) => "",
            Some(f) if f.truthy() => " (sweep found it)",
            Some(_) => " (sweep missed it)",
        };
        let net = item(&e, "net")?;
        let why = item(&e, "why")?;
        let gate = match dget(cm, "gate")? {
            Some(g) if g.truthy() => s(g),
            _ => "none yet".into(),
        };
        l.push(format!(
            "| {} | {} | {} | {}, {}{} | {} ({}) | {} ({}) | {} |",
            s(item(&e, "id")?),
            s(item(&e, "kind")?),
            s(item(&e, "status")?),
            r,
            s(item(ch, "model")?),
            mech,
            s(item(net, "class")?),
            s(item(net, "source")?),
            s(item(why, "classifier")?),
            s(item(why, "source")?),
            gate
        ));
    }
    l.extend([
        String::new(),
        format!(
            "Seed recall (mechanically detectable seeds found by the sweep): {}",
            s(item(res, "seed_recall")?)
        ),
        String::new(),
    ]);
    l.extend([
        "## Net-failure classes".into(),
        String::new(),
        "Ledger entries of every kind (escape, near-miss, catch) by `net.class`, plus every untriaged mechanical escape as `unclassified (manual)` until someone fills fields 2 to 4. With this few triaged entries, the order among the triaged classes says nothing yet.".into(),
        String::new(),
    ]);
    for kv in py_iter(item(res, "net_classes")?)? {
        let p = py_iter(&kv)?;
        if p.len() != 2 {
            return Err(Crash("ValueError: too many values to unpack".into()));
        }
        l.push(format!("- {}: {}", s(&p[0]), s(&p[1])));
    }
    if !causes_md.is_empty() {
        l.extend([String::new(), causes_md.trim_end_matches('\n').to_string()]);
    }
    let titles = res.get("titles").is_some_and(V::truthy);
    l.extend([
        String::new(),
        "## Mechanical incidents".into(),
        String::new(),
        "Fields 2 to 4 (net, why, countermeasure) are manual for every row without a ledger id. PR titles are not published here; follow the repo and PR number.".into(),
        String::new(),
        format!(
            "| repo | PR | sha | date | class | type | signals | ledger |{}",
            if titles { " title |" } else { "" }
        ),
        format!("|---|---|---|---|---|---|---|---|{}", if titles { "---|" } else { "" }),
    ]);
    for r in py_iter(item(res, "incidents")?)? {
        let mut sig = vec![];
        for x in py_iter(item(&r, "signals")?)? {
            match item(&x, "kind")? {
                V::Str(k) => sig.push(k.clone()),
                other => return Err(Crash(format!("TypeError: expected str, {} found", other.type_name()))),
            }
        }
        let pr = item(&r, "pr")?;
        let pr = if pr.truthy() { format!("#{}", s(pr)) } else { "-".into() };
        let title = if r.has("title") {
            match item(&r, "title")? {
                V::Str(t) => format!(" {} |", text::prefix(&t.replace('|', "/"), 90)),
                other => return Err(Crash(format!("AttributeError: '{}' object has no attribute 'replace'", other.type_name()))),
            }
        } else {
            String::new()
        };
        let led = join_strs(item(&r, "ledger")?, ", ")?;
        l.push(format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |{}",
            s(item(&r, "repo")?),
            pr,
            s(item(&r, "sha")?),
            s(item(&r, "date")?),
            s(item(&r, "model")?),
            s(item(&r, "type")?),
            sig.join(", "),
            if led.is_empty() { "untriaged".to_string() } else { led },
            title
        ));
    }
    l.extend([
        String::new(),
        "## Method and blind spots".into(),
        String::new(),
        s(item(res, "method")?),
        String::new(),
        CALIBRATION.into(),
        String::new(),
    ]);
    Ok(l.join("\n"))
}

/// collections.Counter in first-seen order, with `+=` semantics.
struct Counter(Vec<(V, i128)>);

impl Counter {
    fn add(&mut self, k: V, n: i128) -> Result<(), Crash> {
        check_hashable(&k)?;
        match self.0.iter_mut().find(|(x, _)| *x == k) {
            Some(slot) => slot.1 += n,
            None => self.0.push((k, n)),
        }
        Ok(())
    }

    fn sorted_dict(&self) -> Result<V, Crash> {
        let keys = py_sorted(self.0.iter().map(|(k, _)| k.clone()).collect())?;
        let mut out = V::Dict(vec![]);
        for k in keys {
            let n = self.0.iter().find(|(x, _)| *x == k).map(|(_, n)| *n).unwrap_or(0);
            dict_set(&mut out, k, V::Int(n));
        }
        Ok(out)
    }

    /// `most_common()`: by count, descending, ties in insertion order.
    fn most_common(&self) -> V {
        let mut v = self.0.clone();
        v.sort_by_key(|x| std::cmp::Reverse(x.1)); // stable, as sorted(reverse=True)
        V::List(v.into_iter().map(|(k, n)| V::List(vec![k, V::Int(n)])).collect())
    }
}

/// `summarise(units, entries, window, repos, titles)`; `generated` is the
/// timestamp the script takes from the clock ("%Y-%m-%dT%H:%MZ", UTC).
pub fn summarise(units: &[V], entries: &[V], window: &V, repos: &[String], titles: bool, generated: &str) -> Result<V, Crash> {
    let mut sc = Counter(vec![]);
    let mut fc = Counter(vec![]);
    for u in units {
        for sg in py_iter(item(u, "signals")?)? {
            sc.add(item(&sg, "kind")?.clone(), 1)?;
        }
    }
    for u in units {
        for f in py_iter(item(u, "flags")?)? {
            fc.add(f, 1)?;
        }
    }
    let allagg = if units.is_empty() {
        let mut d = vec![];
        for k in ["escape", "strict", "incident", "caught", "catch_share"] {
            d.push((k, rate(0, 0)?));
        }
        dict(d)
    } else {
        item(&aggregate(units, &|_| Ok(V::s("all")))?, "all")?.clone()
    };
    let inc = incident_rows(units, entries, titles)?;
    let mut led = vec![];
    for e in entries {
        let mut e2 = copy_entry(e)?;
        if dget(e, "expect_mechanical")?.is_some_and(V::truthy) {
            let mut found = false;
            for u in units {
                if !match_ledger(e, u)? {
                    continue;
                }
                let want = py_iter(item(e, "expect_mechanical")?)?;
                let mut have = vec![];
                for sg in py_iter(item(u, "signals")?)? {
                    have.push(item(&sg, "kind")?.clone());
                }
                let mut ok = true;
                for x in &want {
                    check_hashable(x)?;
                    if !have.contains(x) {
                        ok = false;
                    }
                }
                if ok {
                    found = true;
                    break;
                }
            }
            e2.set("_found", V::Bool(found));
        }
        led.push(e2);
    }
    let detectable: Vec<&V> = led.iter().filter(|e| e.has("_found")).collect();
    let recall = if detectable.is_empty() {
        "n/a".to_string()
    } else {
        let mut k: i128 = 0;
        for e in &detectable {
            k += match item(e, "_found")? {
                V::Bool(b) => *b as i128,
                V::Int(i) => *i,
                other => return Err(Crash(format!("TypeError: unsupported operand type(s) for +: 'int' and '{}'", other.type_name()))),
            };
        }
        format!("{}/{}", k, detectable.len())
    };
    let mut nets = Counter(vec![]);
    for e in entries {
        nets.add(item(item(e, "net")?, "class")?.clone(), 1)?;
    }
    let untriaged = inc
        .iter()
        .filter(|r| r.get("escape").is_some_and(V::truthy) && !r.get("ledger").is_some_and(V::truthy))
        .count() as i128;
    nets.add(V::s("unclassified (manual)"), untriaged)?;
    let mut open = vec![];
    for e in entries {
        if *item(e, "status")? == V::s("open") {
            open.push(item(e, "id")?.clone());
        }
    }
    let key = |k: &'static str| move |u: &V| Ok(item(u, k)?.clone());
    Ok(dict(vec![
        ("generated", V::s(generated)),
        ("window", window.clone()),
        ("repos", list_of_str(repos)),
        ("headline", allagg),
        ("signal_counts", sc.sorted_dict()?),
        ("flag_counts", fc.sorted_dict()?),
        ("by_model", aggregate(units, &key("model"))?),
        ("by_type", aggregate(units, &key("type"))?),
        ("by_month", aggregate(units, &key("month"))?),
        ("by_repo", aggregate(units, &key("repo"))?),
        ("incidents", V::List(inc)),
        ("titles", V::Bool(titles)),
        ("ledger", V::List(led)),
        ("seed_recall", V::Str(recall)),
        ("net_classes", nets.most_common()),
        ("open_entries", V::List(open)),
        ("method", V::s(METHOD)),
    ]))
}

/// Today's UTC date.
pub fn utc_today() -> (i64, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_days(secs.div_euclid(86_400))
}

/// `month_window(month, today)`: (since, until, "YYYY-MM"), or the
/// `sys.exit` message for a malformed month.
pub fn month_window(month: &str, today: Option<(i64, u32, u32)>) -> Result<(String, String, String), String> {
    let (y, m): (i64, u32) = if month == "previous" {
        let t = today.unwrap_or_else(utc_today);
        if t.1 == 1 {
            (t.0 - 1, 12)
        } else {
            (t.0, t.1 - 1)
        }
    } else {
        let c: Vec<char> = month.chars().collect();
        let ok = c.len() == 7
            && c[..4].iter().all(|x| is_digit(*x))
            && c[4] == '-'
            && ((c[5] == '0' && ('1'..='9').contains(&c[6])) || (c[5] == '1' && ('0'..='2').contains(&c[6])));
        if !ok {
            return Err(format!("incident-ledger: --month wants YYYY-MM or 'previous', got {}", repr_str(month)));
        }
        let year: String = c[..4].iter().collect();
        let y = text::int_of_digits(&year).map_err(|e| e.0)? as i64;
        let mo = (c[5] as u32 - '0' as u32) * 10 + (c[6] as u32 - '0' as u32);
        (y, mo)
    };
    let last = month_days(y, m);
    Ok((format!("{:04}-{:02}-01", y, m), format!("{:04}-{:02}-{:02}", y, m, last), format!("{:04}-{:02}", y, m)))
}

/// One month of a run, reduced to the numbers a trend line needs.
pub fn trend_entry(res: &V) -> Result<V, Crash> {
    fn pick(n: &V, g: &V) -> Result<V, Crash> {
        Ok(dict(vec![
            ("n", n.clone()),
            ("escape_k", item(item(g, "escape")?, "k")?.clone()),
            ("escape_per100", item(item(g, "escape")?, "per100")?.clone()),
            ("strict_k", item(item(g, "strict")?, "k")?.clone()),
            ("strict_per100", item(item(g, "strict")?, "per100")?.clone()),
            ("catch_k", item(item(g, "caught")?, "k")?.clone()),
            ("catch_share_per100", item(item(g, "catch_share")?, "per100")?.clone()),
        ]))
    }
    let h = item(res, "headline")?;
    let mut top = pick(item(h, "merges")?, h)?;
    let bm = item(res, "by_model")?;
    let V::Dict(items) = bm else {
        return Err(Crash(format!("AttributeError: '{}' object has no attribute 'items'", bm.type_name())));
    };
    let keys = py_sorted(items.iter().map(|(k, _)| k.clone()).collect())?;
    let mut by = V::Dict(vec![]);
    for k in keys {
        let a = &items.iter().find(|(x, _)| *x == k).expect("key").1;
        dict_set(&mut by, k, pick(item(a, "merges")?, a)?);
    }
    top.set("by_model", by);
    Ok(top)
}

pub const TREND_NOTE: &str = "Per calendar month (UTC): n merges, escape and strict escape per 100 merges (k = merges with a signal), catch share (caught / (caught + escaped)) in percent, and the same per authoring class. Appended by incident-ledger.py trend: one run's snapshot per month, never recomputed.";

/// Return trend with res's month added. Never replaces an existing month.
/// Outer Err: a crash; inner Err: the ValueError message.
pub fn append_trend(trend: &V, res: &V) -> Result<Result<V, String>, Crash> {
    let window = match dget(res, "window")? {
        Some(w) if w.truthy() => w.clone(),
        _ => V::Dict(vec![]),
    };
    let month = dget(&window, "month")?.cloned().unwrap_or(V::None);
    if !month.truthy() {
        return Ok(Err("the run has no window.month; it was not made with --month".into()));
    }
    if !item(item(res, "headline")?, "merges")?.truthy() {
        return Ok(Err(format!("{}: zero merges; not recording an empty month", py_str(&month))));
    }
    let mut months = match dget(trend, "months")? {
        Some(m) if m.truthy() => py_dict(m)?,
        _ => V::Dict(vec![]),
    };
    check_hashable(&month)?;
    if dict_has(&months, &month) {
        return Ok(Err(format!(
            "{} is already in the trend; months are appended, never overwritten",
            py_str(&month)
        )));
    }
    dict_set(&mut months, month, trend_entry(res)?);
    let V::Dict(items) = &months else { unreachable!() };
    let keys = py_sorted(items.iter().map(|(k, _)| k.clone()).collect())?;
    let mut sorted = V::Dict(vec![]);
    for k in keys {
        let v = items.iter().find(|(x, _)| *x == k).expect("key").1.clone();
        dict_set(&mut sorted, k, v);
    }
    Ok(Ok(dict(vec![("note", V::s(TREND_NOTE)), ("months", sorted)])))
}
