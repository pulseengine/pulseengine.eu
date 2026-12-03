//! The curated ledger file: load_ledger (rivet-yaml) and check_entries (shape
//! and the closure rule).

use crate::classify::{gh_pr_url, has_url};
use crate::pyval::{check_hashable, dget, item, py_str, str_or_empty, Crash, V};

pub const NET_CLASSES: [&str; 8] = [
    "no-test",
    "vacuous-gate",
    "skipped-or-non-required-check",
    "merged-without-ci",
    "human-override",
    "wrong-system",
    "wrong-object",
    "unclassified",
];

fn from_yaml(v: rivet_yaml::Value) -> Result<V, Crash> {
    use rivet_yaml::Value as Y;
    Ok(match v {
        Y::Null => V::None,
        Y::Bool(b) => V::Bool(b),
        Y::Number(n) => {
            if let Some(u) = n.as_u64() {
                V::Int(u as i128)
            } else if let Some(i) = n.as_i64() {
                V::Int(i as i128)
            } else {
                V::Float(n.as_f64().unwrap_or(f64::NAN))
            }
        }
        Y::String(s) => V::Str(s),
        Y::Sequence(seq) => V::List(seq.into_iter().map(from_yaml).collect::<Result<_, _>>()?),
        Y::Mapping(m) => {
            let mut out = V::Dict(vec![]);
            for (k, v) in m {
                let k = from_yaml(k)?;
                check_hashable(&k)?;
                crate::pyval::dict_set(&mut out, k, from_yaml(v)?);
            }
            out
        }
        Y::Tagged(_) => return Err(Crash("yaml: tags are not supported".into())),
    })
}

/// `yaml.safe_load(text) or {}`
pub fn parse_ledger(text: &str) -> Result<V, Crash> {
    let parsed: Result<Option<rivet_yaml::Value>, _> = rivet_yaml::from_str(text);
    let v = match parsed {
        Ok(Some(v)) => from_yaml(v)?,
        Ok(None) => V::None,
        Err(e) => return Err(Crash(format!("yaml: {}", e.to_string().replace('\n', " ")))),
    };
    Ok(if v.truthy() { v } else { V::Dict(vec![]) })
}

pub fn load_ledger(path: &std::path::Path) -> Result<V, Crash> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Crash(format!("cannot read {}: {}", path.display(), e)))?;
    parse_ledger(&text)
}

/// `load_ledger(path).get("entries", [])`, iterated as `for e in entries`.
pub fn entries_of(ledger: &V) -> Result<Vec<V>, Crash> {
    match dget(ledger, "entries")? {
        None => Ok(vec![]),
        Some(v) => crate::pyval::py_iter(v),
    }
}

fn one_of(v: &V, set: &[&str]) -> bool {
    set.iter().any(|x| *v == V::s(x))
}

/// Shape and closure rule. Returns the error strings.
pub fn check_entries(entries: &[V]) -> Result<Vec<String>, Crash> {
    let mut errs: Vec<String> = vec![];
    let mut ids: Vec<V> = vec![];
    for e in entries {
        let i = dget(e, "id")?.cloned().unwrap_or(V::s("?"));
        check_hashable(&i)?;
        let is = py_str(&i);
        if ids.contains(&i) {
            errs.push(format!("{}: duplicate id", is));
        }
        if !ids.contains(&i) {
            ids.push(i.clone());
        }
        for k in ["id", "kind", "status", "change", "net", "why", "countermeasure"] {
            if !e.has(k) {
                errs.push(format!("{}: missing {}", is, k));
            }
        }
        if errs.last().is_some_and(|x| x.starts_with(&format!("{}: missing", is))) {
            continue;
        }
        if !one_of(item(e, "kind")?, &["escape", "near-miss", "catch"]) {
            errs.push(format!("{}: kind must be escape|near-miss|catch", is));
        }
        if !one_of(item(e, "status")?, &["open", "closed"]) {
            errs.push(format!("{}: status must be open|closed", is));
        }
        let ch = item(e, "change")?;
        for k in ["repo", "model"] {
            if !dget(ch, k)?.is_some_and(V::truthy) {
                errs.push(format!("{}: change.{} missing", is, k));
            }
        }
        let any_ref = ["pr", "merge_sha", "commits"]
            .iter()
            .map(|k| dget(ch, k))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .any(|v| v.is_some_and(V::truthy));
        if !any_ref {
            errs.push(format!("{}: change needs pr, merge_sha or commits", is));
        }
        let class = dget(item(e, "net")?, "class")?.cloned().unwrap_or(V::None);
        if !one_of(&class, &NET_CLASSES) {
            errs.push(format!("{}: net.class must be one of {}", is, NET_CLASSES.join(", ")));
        }
        for f in ["net", "why"] {
            let src = dget(item(e, f)?, "source")?.cloned().unwrap_or(V::None);
            if !one_of(&src, &["manual", "mechanical"]) {
                errs.push(format!("{}: {}.source must be manual|mechanical", is, f));
            }
        }
        if !dget(item(e, "why")?, "evidence")?.is_some_and(V::truthy) {
            errs.push(format!("{}: why.evidence needs at least one link", is));
        }
        let cm = item(e, "countermeasure")?;
        if *item(e, "status")? == V::s("closed") {
            if !gh_pr_url(&str_or_empty(dget(cm, "pr")?)) {
                errs.push(format!("{}: closed needs countermeasure.pr (a PR URL)", is));
            }
            if !matches!(dget(cm, "merged")?, Some(V::Bool(true))) {
                errs.push(format!("{}: closed needs countermeasure.merged: true", is));
            }
            if !has_url(&str_or_empty(dget(cm, "negative_control")?)) {
                errs.push(format!(
                    "{}: closed needs countermeasure.negative_control with a link showing red-on-old-bug",
                    is
                ));
            }
        }
    }
    Ok(errs)
}
