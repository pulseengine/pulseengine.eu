//! claim-check.py's `main()`: the same arguments, stdout, stderr lines and
//! exit codes.
//!
//!   claim-check [claims.yaml]     (default: ./claims.yaml)
//!   claim-check --self-test
//!   exit 0 = all claims hold, 1 = one or more drifted (or the run failed)

use crate::check::Ctx;
use crate::pypath::{read_text, PPath};
use crate::pyval::{py_str, Crash, V};
use crate::selftest::self_test;

pub struct Outcome {
    pub stdout: String,
    pub stderr: String,
    pub code: i32,
}

fn from_yaml(v: rivet_yaml::Value) -> Result<V, String> {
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
            let mut out = vec![];
            for (k, v) in m {
                out.push((from_yaml(k)?, from_yaml(v)?));
            }
            V::Dict(out)
        }
        Y::Tagged(_) => return Err("tags are not supported".into()),
    })
}

/// `yaml.safe_load(text)`, read with rivet-yaml (YAML 1.2; see the README of
/// the equivalence test for the values PyYAML's 1.1 reads differently).
pub fn from_yaml_text(text: &str) -> Result<V, Crash> {
    let parsed: Result<Option<rivet_yaml::Value>, _> = rivet_yaml::from_str(text);
    match parsed {
        Ok(Some(v)) => from_yaml(v).map_err(|e| Crash(format!("yaml: {}", e))),
        Ok(None) => Ok(V::None),
        Err(e) => Err(Crash(format!("yaml: {}", e))),
    }
}

fn check_file(arg: &str, out: &mut String) -> Result<Result<i32, String>, Crash> {
    let path = PPath::new(arg);
    if !path.exists() {
        return Ok(Err(format!("claim-check: {} not found", path)));
    }
    let root = path.parent();
    let data = from_yaml_text(&read_text(&path, false)?)?;
    let data = if data.truthy() { data } else { V::Dict(vec![]) };
    let claims = match &data {
        V::Dict(_) => data.get("claims").cloned().unwrap_or(V::List(vec![])),
        other => return Err(Crash(format!("AttributeError: '{}' object has no attribute 'get'", other.type_name()))),
    };
    if !claims.truthy() {
        out.push_str("claim-check: no claims declared — nothing to gate.\n");
        return Ok(Ok(0));
    }
    let items = match &claims {
        V::List(l) => l.clone(),
        V::Str(s) => s.chars().map(|c| V::Str(c.to_string())).collect(),
        V::Dict(d) => d.iter().map(|(k, _)| k.clone()).collect(),
        other => return Err(Crash(format!("TypeError: '{}' object is not iterable", other.type_name()))),
    };
    let mut ctx = Ctx::new(root);
    let mut bad = 0;
    for c in &items {
        let fails = ctx.check_claim(c);
        out.push_str(&std::mem::take(&mut ctx.out));
        let fails = fails?;
        let id = match c.get("id") {
            Some(id) => py_str(id),
            None => return Err(Crash("KeyError: 'id'".into())),
        };
        if fails.is_empty() {
            out.push_str(&format!("✓ {}\n", id));
        } else {
            bad += 1;
            out.push_str(&format!("✗ {}\n", id));
            for f in fails {
                out.push_str(&format!("    {}\n", f));
            }
        }
    }
    out.push_str(&format!("\n{}/{} claims hold.\n", items.len() - bad, items.len()));
    Ok(Ok(if bad > 0 { 1 } else { 0 }))
}

/// Run with `argv` (without the program name).
pub fn run(argv: &[String]) -> Outcome {
    let mut stdout = String::new();
    let result = if argv.iter().any(|a| a == "--self-test") {
        self_test(&mut stdout).map(Ok)
    } else {
        let arg = argv.first().map(String::as_str).unwrap_or("claims.yaml");
        check_file(arg, &mut stdout)
    };
    match result {
        Ok(Ok(code)) => Outcome { stdout, stderr: String::new(), code },
        // sys.exit("message"): the message on stderr, exit 1.
        Ok(Err(msg)) => Outcome { stdout, stderr: format!("{}\n", msg), code: 1 },
        // An uncaught exception in Python: a traceback, exit 1, and what was
        // printed before it stays printed.
        Err(Crash(msg)) => Outcome { stdout, stderr: format!("claim-check: internal error: {}\n", msg), code: 1 },
    }
}
