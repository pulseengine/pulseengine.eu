// rivet: verifies REQ-LAYERS-FETCH-PAGINATED
// rivet: verifies REQ-LAYERS-KNOWN-PROBLEMS

//! Equivalence gate: scripts/fetch-layers.py (the oracle, while it exists)
//! and the fetch-layers binary run against the same registry and must agree
//! on stdout, exit code and the bytes of static/layers.json.
//!
//! The registry is a fixture server in this test (std TcpListener), which
//! answers the four ghcr endpoints the tools use: /token, tags/list (one page,
//! or pages with ghcr's `Link: <...?last=X&n=0>; rel="next"`), manifests
//! (with a Docker-Content-Digest header, right, wrong or absent) and blobs.
//! Inputs:
//!  * recorded: real manifests and DSSE blobs of 17 layers across the three
//!    realms and every line's status document, fetched from ghcr.io on
//!    2027-01-01, stored as the exact text
//!    served (tests/fixtures/recorded.json;
//!    `cargo test -- --ignored record` refreshes it), served as one page and
//!    as pages of 4 tags;
//!  * 60 seeded random registries: back-patched lines, missing line-status,
//!    missing issued dates, compositions with resolvable and unresolvable
//!    includes, platform churn, non-ASCII tool names, non-layer tags, status
//!    documents older and newer than their layers, for the wrong line, with
//!    withdrawn layers and with HTML in a title; each
//!    served as one page and as pages of 3;
//!  * failure paths: registry unreachable with and without a committed file,
//!    a realm answering 500 after another succeeded, a wrong digest header, a
//!    blob whose bytes do not match its digest, a
//!    manifest without an envelope, a realm with no layer tag.
//!
//! Normalisation: none on stdout, exit code or the written file. stderr is
//! not compared (Python's exception text differs from Rust's error text).
//!
//! Negative controls: a planted mutant of the script that stops after the
//! first tag page must agree on single-page registries and differ on every
//! paged one; a mutant that reverses `order` must differ; one perturbed input
//! (generated_utc) given to one side must differ. For the layers' states, a
//! mutant that drops a known problem and one that calls a layer clear although
//! its status document is not newer must fail both the comparison and the
//! table of expected states, and so must one that reads a document without a
//! list of problems as an empty list. The reference needs
//! python3: without it the test FAILS, never skips.

use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

const NOW: &str = "2026-12-04T00:00:00Z";
const REPOS: [&str; 3] = ["layers", "wasm-layers", "covalent-layers"];
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repo root")
}

fn script() -> PathBuf {
    root().join("scripts/fetch-layers.py")
}

fn fingerprint() -> String {
    // FNV-1a over the sources this test binary was built from, so the build
    // that was compared is visibly the build that was checked in.
    let srcs = [include_str!("../src/main.rs"), include_str!("../src/pyjson.rs")];
    let mut h: u64 = 0xcbf29ce484222325;
    for s in srcs {
        for b in s.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

// ---------------------------------------------------------------- registry

#[derive(Clone, Default)]
struct Repo {
    tags: Vec<String>,
    manifests: HashMap<String, Vec<u8>>,
    blobs: HashMap<String, Vec<u8>>,
}

#[derive(Clone, Copy, PartialEq)]
enum DigestHeader {
    Right,
    Wrong,
    Absent,
}

#[derive(Clone)]
struct Fixture {
    repos: HashMap<String, Repo>,
    page: Option<usize>,
    digest_header: DigestHeader,
    /// (repo, path fragment) answered with 500.
    fail: Option<(String, String)>,
}

impl Fixture {
    fn new(repos: HashMap<String, Repo>) -> Self {
        Fixture { repos, page: None, digest_header: DigestHeader::Right, fail: None }
    }
    fn paged(&self, n: usize) -> Self {
        Fixture { page: Some(n), ..self.clone() }
    }
}

fn respond(s: &mut TcpStream, code: u16, headers: &[(String, String)], body: &[u8]) {
    let mut head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: application/json\r\n",
        if code == 200 { "OK" } else { "Error" },
        body.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}

fn handle(mut s: TcpStream, fx: Arc<Fixture>) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let req = String::from_utf8_lossy(&buf);
    let target = req.split_whitespace().nth(1).unwrap_or("/").to_string();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    if path == "/token" {
        return respond(&mut s, 200, &[], br#"{"token":"fixture"}"#);
    }
    let Some(rest) = path.strip_prefix("/v2/pulseengine/") else {
        return respond(&mut s, 404, &[], b"{}");
    };
    let (repo, what) = rest.split_once('/').unwrap_or((rest, ""));
    if let Some((r, frag)) = &fx.fail {
        if r == repo && what.contains(frag.as_str()) {
            return respond(&mut s, 500, &[], b"{}");
        }
    }
    let Some(r) = fx.repos.get(repo) else {
        return respond(&mut s, 404, &[], b"{}");
    };
    if what == "tags/list" {
        let last = query.split('&').find_map(|kv| kv.strip_prefix("last=")).map(String::from);
        let start = match &last {
            Some(l) => r.tags.iter().position(|t| t == l).map(|i| i + 1).unwrap_or(r.tags.len()),
            None => 0,
        };
        let end = match fx.page {
            Some(n) => (start + n).min(r.tags.len()),
            None => r.tags.len(),
        };
        let page = &r.tags[start..end];
        let mut headers = vec![];
        if end < r.tags.len() {
            headers.push((
                "Link".to_string(),
                format!("</v2/pulseengine/{repo}/tags/list?last={}&n=0>; rel=\"next\"", page.last().unwrap()),
            ));
        }
        let body = serde_json::to_vec(&json!({"name": format!("pulseengine/{repo}"), "tags": page})).unwrap();
        return respond(&mut s, 200, &headers, &body);
    }
    if let Some(tag) = what.strip_prefix("manifests/") {
        let Some(raw) = r.manifests.get(tag) else { return respond(&mut s, 404, &[], b"{}") };
        let digest = format!("sha256:{:x}", Sha256::digest(raw));
        let headers = match fx.digest_header {
            DigestHeader::Right => vec![("Docker-Content-Digest".to_string(), digest)],
            DigestHeader::Wrong => vec![("Docker-Content-Digest".to_string(), format!("sha256:{}", "0".repeat(64)))],
            DigestHeader::Absent => vec![],
        };
        return respond(&mut s, 200, &headers, raw);
    }
    if let Some(d) = what.strip_prefix("blobs/") {
        if let Some(b) = r.blobs.get(d) {
            return respond(&mut s, 200, &[], b);
        }
    }
    respond(&mut s, 404, &[], b"{}")
}

/// Start a fixture registry; its base URL.
fn serve(fx: Fixture) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let fx = Arc::new(fx);
    std::thread::spawn(move || {
        for s in listener.incoming().flatten() {
            let fx = fx.clone();
            std::thread::spawn(move || handle(s, fx));
        }
    });
    base
}

/// A base URL nothing listens on.
fn dead_registry() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    drop(l);
    base
}

// ------------------------------------------------------------------ runner

#[derive(Debug, PartialEq)]
struct Outcome {
    code: i32,
    stdout: String,
    file: Option<Vec<u8>>,
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fetch-layers-eq-{}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(cmd: &mut Command, registry: &str, root: &Path, now: &str) -> Outcome {
    let out = cmd
        .env("PULSEENGINE_LAYERS_REGISTRY", registry)
        .env("PULSEENGINE_LAYERS_ROOT", root)
        .env("PULSEENGINE_LAYERS_NOW", now)
        .output()
        .expect("spawn");
    Outcome {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        file: std::fs::read(root.join("static/layers.json")).ok(),
    }
}

fn python(script: &Path, registry: &str, root: &Path) -> Outcome {
    let ok = Command::new("python3").arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
    assert!(ok, "the reference needs python3; refusing to pass without it");
    run(Command::new("python3").arg(script), registry, root, NOW)
}

fn rust(registry: &str, root: &Path, now: &str) -> Outcome {
    run(&mut Command::new(env!("CARGO_BIN_EXE_fetch-layers")), registry, root, now)
}

/// Run both on fresh roots (optionally seeded with a committed file); both outcomes.
fn both_with(script: &Path, name: &str, registry: &str, committed: Option<&[u8]>) -> (Outcome, Outcome) {
    let (p, r) = (scratch(&format!("{name}-py")), scratch(&format!("{name}-rs")));
    if let Some(c) = committed {
        for d in [&p, &r] {
            std::fs::create_dir_all(d.join("static")).unwrap();
            std::fs::write(d.join("static/layers.json"), c).unwrap();
        }
    }
    (python(script, registry, &p), rust(registry, &r, NOW))
}

fn both(name: &str, registry: &str) -> (Outcome, Outcome) {
    both_with(&script(), name, registry, None)
}

fn diff_report(a: &Outcome, b: &Outcome) -> String {
    let fa = a.file.as_deref().map(String::from_utf8_lossy).unwrap_or_default();
    let fb = b.file.as_deref().map(String::from_utf8_lossy).unwrap_or_default();
    let at = fa.bytes().zip(fb.bytes()).position(|(x, y)| x != y).unwrap_or(fa.len().min(fb.len()));
    let lo = at.saturating_sub(120);
    format!(
        "py exit {} / rs exit {}\npy stdout:\n{}\nrs stdout:\n{}\nfile differs at byte {at}:\npy …{}\nrs …{}",
        a.code,
        b.code,
        a.stdout,
        b.stdout,
        &fa[lo.min(fa.len())..(at + 120).min(fa.len())],
        &fb[lo.min(fb.len())..(at + 120).min(fb.len())]
    )
}

// ---------------------------------------------------------------- fixtures

fn load_recorded() -> HashMap<String, Repo> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/recorded.json");
    let v: Value = serde_json::from_slice(&std::fs::read(&p).expect("tests/fixtures/recorded.json")).unwrap();
    let mut repos = HashMap::new();
    for (name, r) in v.as_object().unwrap() {
        let dec = |m: &Value| -> HashMap<String, Vec<u8>> {
            m.as_object()
                .unwrap()
                .iter()
                .map(|(k, b)| (k.clone(), b.as_str().unwrap().as_bytes().to_vec()))
                .collect()
        };
        repos.insert(
            name.clone(),
            Repo {
                tags: r["tags"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect(),
                manifests: dec(&r["manifests"]),
                blobs: dec(&r["blobs"]),
            },
        );
    }
    repos
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

fn blob(repo: &mut Repo, payload: &Value) -> String {
    let body = serde_json::to_vec(&json!({
        "payloadType": "application/vnd.in-toto+json",
        "payload": B64.encode(serde_json::to_vec(payload).unwrap()),
        "signatures": [],
    }))
    .unwrap();
    let d = format!("sha256:{:x}", Sha256::digest(&body));
    repo.blobs.insert(d.clone(), body);
    d
}

/// One layer per realm, 2026.12.0 of 1 December. It carries a first document;
/// a second one, of 5 December, is on the line's tag. `change` edits both.
fn one_layer_each(change: impl Fn(&str, &mut Value, &mut Value)) -> HashMap<String, Repo> {
    let doc = |counter: u64, day: u64| {
        json!({"line": "2026.12", "counter": counter, "issued-at": format!("2026-12-{day:02}T00:00:00Z"),
               "support-until": "2027-01-01"})
    };
    let mut repos = HashMap::new();
    for name in REPOS {
        let mut repo = Repo { tags: vec!["2026.12.0".into()], ..Repo::default() };
        let env = blob(&mut repo, &json!({"manifests": [], "annotations": {
            "eu.pulseengine.varve.line": "2026.12", "org.opencontainers.image.created": "2026-12-01T00:00:00Z"}}));
        let (mut first, mut last) = (doc(1, 1), doc(2, 5));
        change(name, &mut first, &mut last);
        let first = blob(&mut repo, &first);
        let manifest = json!({"layers": [
            {"digest": env, "annotations": {"eu.pulseengine.varve.role": "envelope"}},
            {"digest": first, "annotations": {"eu.pulseengine.varve.role": "line-status"}}]});
        repo.manifests.insert("2026.12.0".into(), serde_json::to_vec(&manifest).unwrap());
        push_status(&mut repo, "line-status-2026.12", &last);
        repos.insert(name.to_string(), repo);
    }
    repos
}

/// One document without the field `known-problems`, one with an empty list, and
/// one without the field on top of an older one that names the layer.
fn list_or_no_list() -> HashMap<String, Repo> {
    one_layer_each(|name, first, last| match name {
        "layers" => {}
        "wasm-layers" => last["known-problems"] = json!([]),
        _ => {
            first["known-problems"] =
                json!([{"id": "T-1", "title": "a fault", "severity": "critical", "affected": ["2026.12.0"]}]);
            last["yanked"] = json!({"2026.12.0": "withdrawn for a test"});
        }
    })
}

/// Withdrawn in the first document, and the second one does not speak of
/// withdrawals; withdrawn without a reason; withdrawn, then taken back.
fn withdrawals() -> HashMap<String, Repo> {
    one_layer_each(|name, first, last| {
        last["known-problems"] = json!([]);
        match name {
            "layers" => first["yanked"] = json!({"2026.12.0": "wrong code"}),
            "wasm-layers" => last["yanked"] = json!({"2026.12.0": " "}),
            _ => {
                first["yanked"] = json!({"2026.12.0": "wrong code"});
                last["yanked"] = json!({});
            }
        }
    })
}

/// What varve calls a layer's manifest digest: that of the signed JSON inside
/// the envelope, not that of the registry's manifest around it.
fn signed_digest(repo: &Repo, tag: &str) -> Option<String> {
    let m: Value = serde_json::from_slice(repo.manifests.get(tag)?).unwrap();
    let env = m["layers"].as_array()?.iter().find(|l| l["annotations"]["eu.pulseengine.varve.role"] == "envelope")?;
    let env: Value = serde_json::from_slice(&repo.blobs[env["digest"].as_str()?]).unwrap();
    Some(format!("sha256:{:x}", Sha256::digest(B64.decode(env["payload"].as_str()?).unwrap())))
}

/// Fields that are empty, unknown or left out. pulseengine: a problem without
/// affected layers, one that names something that is no layer, and one with an
/// unknown severity next to a critical one. wasm: the second document leaves out
/// the support end of the first, which only 2026.12.0 carries. covalent: made of
/// both, and of a layer that is not there.
fn gaps() -> HashMap<String, Repo> {
    let mut repos = one_layer_each(|name, first, last| {
        last["known-problems"] = json!([]);
        match name {
            "layers" => {
                last["known-problems"] = json!([
                    {"id": "T-1", "title": "", "severity": "critical", "affected": []},
                    {"id": "T-2", "title": "a fault", "severity": "grave", "affected": ["2026.12.x"]},
                    {"id": "T-3", "title": "a fault", "severity": " HIGH ", "affected": ["2026.12.0"]}]);
                last["support-until"] = json!("2026-12-20");
            }
            "wasm-layers" => {
                first["support-until"] = json!("2026-12-24");
                last.as_object_mut().unwrap().remove("support-until");
            }
            _ => {}
        }
    });
    let digest = |repo: &str| signed_digest(&repos[repo], "2026.12.0").unwrap();
    let parts: Vec<Value> = [("pulseengine", digest("layers")), ("pulseengine-wasm", digest("wasm-layers"))]
        .iter()
        .map(|(realm, digest)| json!({"digest": digest, "annotations": {
            "eu.pulseengine.varve.kind": "layer",
            "eu.pulseengine.varve.include.realm": realm,
            "eu.pulseengine.varve.include.layer": "2026.12.0"}}))
        .collect();
    for (repo, tag, entries) in [
        ("covalent-layers", "2026.12.1", parts),
        ("covalent-layers", "2026.12.2", vec![missing_part()]),
        ("wasm-layers", "2026.12.1", vec![]),
    ] {
        let repo = repos.get_mut(repo).unwrap();
        let env = blob(repo, &json!({"manifests": entries, "annotations": {"eu.pulseengine.varve.line": "2026.12"}}));
        let manifest = json!({"layers": [{"digest": env, "annotations": {"eu.pulseengine.varve.role": "envelope"}}]});
        repo.manifests.insert(tag.into(), serde_json::to_vec(&manifest).unwrap());
        repo.tags.push(tag.into());
    }
    repos
}

fn missing_part() -> Value {
    json!({"digest": "sha256:00", "annotations": {
        "eu.pulseengine.varve.kind": "layer",
        "eu.pulseengine.varve.include.realm": "pulseengine",
        "eu.pulseengine.varve.include.layer": "2026.12.9"}})
}

fn gaps_as() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("pulseengine 2026.12.0", "status.count", json!(3)),
        ("pulseengine 2026.12.0", "status.worst", json!("grave")),
        ("pulseengine 2026.12.0", "status.problems", json!([1, 0, 2])),
        ("pulseengine 2026.12.0", "supported_until", json!("2026-12-20")),
        ("pulseengine-wasm 2026.12.0", "supported_until", json!("2026-12-24")),
        ("pulseengine-wasm 2026.12.1", "supported_until", json!("2026-12-24")),
        ("covalent 2026.12.1", "supported_until", json!("2026-12-20")),
        // a part nobody can read has an end nobody knows
        ("covalent 2026.12.2", "supported_until", Value::Null),
        // no issue date of its own, so no document can be shown to be newer
        ("covalent 2026.12.1", "status.state", json!("not_covered")),
    ]
}

/// Three covalent layers made of pulseengine 2026.12.0, all listed as free of
/// problems: one names the digest the registry serves, one names another, and
/// one names a layer the registry does not have.
fn compositions() -> HashMap<String, Repo> {
    let mut repos = one_layer_each(|_, _, last| last["known-problems"] = json!([]));
    let served = signed_digest(&repos["layers"], "2026.12.0").unwrap();
    let other = format!("sha256:{:064x}", 1);
    let repo = repos.get_mut("covalent-layers").unwrap();
    for (tag, part, digest) in
        [("2026.12.1", "2026.12.0", &served), ("2026.12.2", "2026.12.0", &other), ("2026.12.3", "2026.12.9", &served)]
    {
        let env = blob(repo, &json!({
            "manifests": [{"digest": digest, "annotations": {
                "eu.pulseengine.varve.kind": "layer",
                "eu.pulseengine.varve.include.realm": "pulseengine",
                "eu.pulseengine.varve.include.layer": part}}],
            "annotations": {"eu.pulseengine.varve.line": "2026.12",
                            "org.opencontainers.image.created": "2026-12-02T00:00:00Z"}}));
        let manifest = json!({"layers": [{"digest": env, "annotations": {"eu.pulseengine.varve.role": "envelope"}}]});
        repo.manifests.insert(tag.into(), serde_json::to_vec(&manifest).unwrap());
        repo.tags.push(tag.into());
    }
    repos
}

fn recorded_parts() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("covalent 2026.12.13", "includes.0.resolved", json!(true)),
        ("covalent 2026.12.13", "includes.1.resolved", json!(true)),
        // the recording leaves pulseengine 2026.10.4 out
        ("covalent 2026.10.0", "includes.0.why", json!("missing")),
    ]
}

fn composed_as() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("covalent 2026.12.1", "status.state", json!("none_listed")),
        ("covalent 2026.12.1", "status.parts_clear", json!(true)),
        ("covalent 2026.12.1", "includes.0.resolved", json!(true)),
        ("covalent 2026.12.2", "status.state", json!("part_changed")),
        ("covalent 2026.12.2", "status.parts_clear", json!(false)),
        ("covalent 2026.12.2", "includes.0.resolved", json!(false)),
        ("covalent 2026.12.2", "includes.0.why", json!("changed")),
        ("covalent 2026.12.3", "status.state", json!("part_missing")),
        ("covalent 2026.12.3", "includes.0.why", json!("missing")),
    ]
}

/// (layer, field of its entry, value), typed by hand.
type Fields<'a> = &'a [(&'a str, &'a str, Value)];

fn fields(out: &Outcome, want: Fields) -> Result<(), String> {
    let doc: Value = serde_json::from_slice(out.file.as_deref().ok_or("no layers.json")?).unwrap();
    for (layer, field, value) in want {
        let (realm, tag) = layer.split_once(' ').unwrap();
        let got = &doc["realms"][realm]["layers"][tag];
        let got = field.split('.').fold(got, |v, k| match k.parse::<usize>() {
            Ok(i) => &v[i],
            Err(_) => &v[k],
        });
        if got != value {
            return Err(format!("{layer}: {field} must be {value}, is {got}"));
        }
    }
    Ok(())
}

fn withdrawn_as() -> Vec<(&'static str, &'static str, Value)> {
    vec![
        ("pulseengine 2026.12.0", "status.withdrawn", json!(true)),
        ("pulseengine 2026.12.0", "status.yanked", json!("wrong code")),
        ("pulseengine-wasm 2026.12.0", "status.withdrawn", json!(true)),
        ("pulseengine-wasm 2026.12.0", "status.yanked", Value::Null),
        ("covalent 2026.12.0", "status.withdrawn", json!(false)),
    ]
}

const LISTS: [(&str, &str); 3] = [
    ("pulseengine 2026.12.0", "no_list 0 -"),
    ("pulseengine-wasm 2026.12.0", "none_listed 0 -"),
    ("covalent 2026.12.0", "problems 1 critical"),
];

/// Tag a status document the way `varve docs attach-status` pushes one.
fn push_status(repo: &mut Repo, tag: &str, doc: &Value) {
    let d = blob(repo, doc);
    let manifest = json!({"schemaVersion": 2, "artifactType": "application/vnd.pulseengine.varve.line-status.v1+json",
        "layers": [{"mediaType": "application/json", "digest": d,
                    "annotations": {"eu.pulseengine.varve.role": "line-status"}}]});
    repo.manifests.insert(tag.into(), serde_json::to_vec(&manifest).unwrap());
    repo.tags.push(tag.into());
}

const HTML_TITLE: &str = "<img src=x onerror=alert(1)> & \"quoted\"";

/// Known problems over random layers of one line.
fn problems(rng: &mut Rng, line: &str, n_layers: u64) -> Vec<Value> {
    (0..rng.below(4))
        .map(|i| {
            let mut affected: Vec<String> =
                (0..n_layers).filter(|_| rng.chance(50)).map(|p| format!("{line}.{p}")).collect();
            if rng.chance(20) {
                affected.push(format!("{line}.99")); // no longer in the registry
            }
            if rng.chance(5) {
                affected = [vec![], vec![line.to_string()]][rng.below(2) as usize].clone(); // names no layer
            }
            let severity = ["critical", "High", "medium", "low", "unrated"][rng.below(5) as usize];
            let title = [HTML_TITLE, "a fault in meld", "meld 0.1.0: a fault", "loom a fault"][rng.below(4) as usize];
            let mut p = json!({"id": format!("T-{i}"), "affected": affected, "severity": severity,
                "title": title});
            if rng.chance(60) {
                p["workaround"] = json!("use 1.2.3");
            }
            if rng.chance(60) {
                p["detection"] = json!("in 1.2.2: https://example.org/a/GHSA-1. http://plain.example javascript:alert(1)\n(https://example.org/b)");
            }
            p
        })
        .collect()
}

/// One random registry: three realms, the third holding compositions.
fn synthetic(seed: u64) -> HashMap<String, Repo> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let tools = ["meld", "loom", "synth", "kiln", "rivet", "sigil", "witness", "spar", "naïve-tool", "工具"];
    let platforms = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "wasm32-wasip2"];
    let mut repos: HashMap<String, Repo> = HashMap::new();
    let mut made: Vec<(String, Vec<String>)> = Vec::new();
    for (ri, repo_name) in REPOS.iter().enumerate() {
        let mut repo = Repo::default();
        let mut tags = Vec::new();
        let months = 1 + rng.below(3);
        for m in 0..months {
            let line = format!("2026.{:02}", 9 + m);
            for p in 0..(1 + rng.below(6)) {
                tags.push((line.clone(), format!("{line}.{p}")));
            }
        }
        // a back-patch to an older line, cut after the newer line opened
        if months > 1 && rng.chance(50) {
            let n = tags.iter().filter(|(l, _)| l == "2026.09").count();
            tags.push(("2026.09".into(), format!("2026.09.{n}")));
        }
        let mut versions: HashMap<&str, (u32, u32)> = HashMap::new();
        for (k, (line, tag)) in tags.iter().enumerate() {
            let mut entries = Vec::new();
            if ri == 2 {
                for (inc_realm, inc_repo) in [("pulseengine", 0usize), ("pulseengine-wasm", 1usize)] {
                    let target = made
                        .get(inc_repo)
                        .and_then(|(_, t)| t.get(rng.below(t.len() as u64 + 1) as usize).cloned())
                        .unwrap_or_else(|| "2025.01.0".into());
                    let digest = signed_digest(&repos[REPOS[inc_repo]], &target)
                        .filter(|_| rng.chance(80))
                        .unwrap_or_else(|| format!("sha256:{:064x}", rng.next()));
                    entries.push(json!({"digest": digest, "annotations": {
                        "eu.pulseengine.varve.kind": "layer",
                        "eu.pulseengine.varve.include.realm": inc_realm,
                        "eu.pulseengine.varve.include.layer": target}}));
                }
            }
            for t in tools.iter() {
                if !rng.chance(70) {
                    continue;
                }
                let v = versions.entry(t).or_insert((0, rng.below(5) as u32));
                if rng.chance(30) {
                    v.1 += 1;
                }
                let proof = ["verified", "unverified", "attested"][rng.below(3) as usize];
                for pl in platforms.iter() {
                    if !rng.chance(60) {
                        continue;
                    }
                    let mut a = json!({
                        "eu.pulseengine.tool": t,
                        "eu.pulseengine.tool.version": format!("{}.{}.0", v.0, v.1),
                        "eu.pulseengine.source.proof": proof,
                        "eu.pulseengine.source.repo": format!("pulseengine/{t}"),
                        "eu.pulseengine.source.release": format!("v{}.{}.0", v.0, v.1),
                        "eu.pulseengine.platform": pl});
                    if rng.chance(20) {
                        a["eu.pulseengine.varve.kind"] = json!("component");
                    }
                    if rng.chance(20) {
                        a["eu.pulseengine.source.proof-asserts"] = json!("signed-by-release-workflow");
                    }
                    entries.push(json!({"digest": format!("sha256:{:064x}", rng.next()), "annotations": a}));
                }
            }
            // an entry with no tool name is skipped
            if rng.chance(20) {
                entries.push(json!({"digest": "sha256:00", "annotations": {"eu.pulseengine.varve.kind": "doc"}}));
            }
            let day = 1 + (k as u64 * 3 + rng.below(3)) % 28;
            let month = &line[5..7];
            let mut ann = json!({
                "eu.pulseengine.varve.counter": (k + 1).to_string(),
                "eu.pulseengine.varve.channel": "stable",
                "org.opencontainers.image.created": format!("2026-{month}-{day:02}T10:00:00Z")});
            if rng.chance(85) {
                ann["eu.pulseengine.varve.layer"] = json!(tag);
            }
            if rng.chance(85) {
                ann["eu.pulseengine.varve.line"] = json!(line);
            }
            let env = blob(&mut repo, &json!({"annotations": ann, "manifests": entries}));
            let mut layers = vec![json!({"digest": env, "annotations": {"eu.pulseengine.varve.role": "envelope"}})];
            if rng.chance(80) {
                let mut st = json!({"support-until": format!("2027-{:02}-{:02}", 1 + rng.below(12), 1 + rng.below(28))});
                if rng.chance(85) {
                    st["issued-at"] = json!(format!("2026-{month}-{day:02}T{:02}:00:00Z", rng.below(24)));
                }
                if rng.chance(70) {
                    // a baseline varve would accept; the rest lack line and counter
                    st["line"] = json!(line);
                    st["counter"] = json!(k + 1);
                    if rng.chance(60) {
                        st["known-problems"] = json!(problems(&mut rng, line, 6));
                    }
                }
                let sd = blob(&mut repo, &st);
                layers.push(json!({"digest": sd, "annotations": {"eu.pulseengine.varve.role": "line-status"}}));
            }
            layers.push(json!({"digest": format!("sha256:{:064x}", rng.next()), "annotations": {"eu.pulseengine.varve.role": "payload"}}));
            layers.push(json!({"digest": format!("sha256:{:064x}", rng.next())}));
            let manifest = json!({"schemaVersion": 2, "mediaType": "application/vnd.oci.image.manifest.v1+json",
                                  "layers": layers});
            repo.manifests.insert(tag.clone(), serde_json::to_vec_pretty(&manifest).unwrap());
        }
        for m in 0..months {
            if rng.chance(30) {
                continue; // a line without a status tag
            }
            let line = format!("2026.{:02}", 9 + m);
            let mut doc = json!({
                "line": if rng.chance(90) { line.clone() } else { "2020.01".into() },
                "counter": rng.below(20),
                "issued-at": format!("2026-{:02}-{:02}T12:00:00Z", 9 + m, 1 + rng.below(28)),
                "support-until": format!("2027-{:02}-01", 1 + rng.below(12))});
            if rng.chance(80) {
                doc["known-problems"] = json!(problems(&mut rng, &line, 6));
            }
            if rng.chance(30) {
                let reason = if rng.chance(70) { "wrong code; use a later layer" } else { "" };
                doc["yanked"] = json!({(format!("{line}.0")): reason});
            }
            push_status(&mut repo, &format!("line-status-{line}"), &doc);
        }
        let mut tag_list: Vec<String> = tags.iter().map(|(_, t)| t.clone()).collect();
        tag_list.append(&mut repo.tags);
        tag_list.push("realm-bootstrap".into());
        if rng.chance(50) {
            tag_list.push("line-index-2026.10".into());
        }
        tag_list.sort(); // registries list lexically, so 2026.09.10 precedes 2026.09.2
        made.push((repo_name.to_string(), tags.iter().map(|(_, t)| t.clone()).collect()));
        repo.tags = tag_list;
        repos.insert(repo_name.to_string(), repo);
    }
    repos
}

/// "realm layer" -> "state count worst", as the page will say it.
fn states(out: &Outcome) -> HashMap<String, String> {
    let doc: Value = serde_json::from_slice(out.file.as_deref().expect("layers.json")).unwrap();
    let mut got = HashMap::new();
    for (realm, r) in doc["realms"].as_object().unwrap() {
        for (tag, l) in r["layers"].as_object().unwrap() {
            let s = &l["status"];
            got.insert(
                format!("{realm} {tag}"),
                format!("{} {} {}", s["state"].as_str().unwrap(), s["count"], s["worst"].as_str().unwrap_or("-")),
            );
        }
    }
    got
}

/// The states of recorded real layers, read off the documents by hand, so
/// that the two programs agreeing on a wrong state does not pass.
const RECORDED: [(&str, &str); 6] = [
    ("pulseengine 2026.12.24", "problems 4 high"),
    ("pulseengine 2026.12.25", "problems 3 high"),
    // named by the document of 2027-01-01, which is newer than the layer
    ("pulseengine 2026.12.26", "problems 1 high"),
    ("pulseengine 2026.12.1", "problems 6 critical"),
    ("pulseengine-wasm 2026.12.9", "none_listed 0 -"),
    ("covalent 2026.12.13", "problems 3 high"),
];

/// The recorded registry as it stood before that document: the newest one for
/// line 2026.12 is then the copy deposited together with 2026.12.26. It lists
/// nothing for that layer, and 2026.12.26 did have a fault.
fn before_the_correction() -> HashMap<String, Repo> {
    let mut repos = load_recorded();
    repos.get_mut("layers").unwrap().tags.retain(|t| t != "line-status-2026.12");
    repos
}

fn expected(got: &HashMap<String, String>, want: &[(&str, &str)]) -> Result<(), String> {
    for (layer, state) in want {
        if got.get(*layer).map(String::as_str) != Some(*state) {
            return Err(format!("{layer}: expected {state:?}, got {:?}", got.get(*layer)));
        }
    }
    Ok(())
}

const NOT_COVERED: (&str, &str) = ("pulseengine 2026.12.26", "not_covered 0 -");

// ------------------------------------------------------------------- tests

#[test]
fn equivalence_with_fetch_layers_py() {
    eprintln!("source fingerprint {}", fingerprint());
    let mut compared = 0;
    let mut check = |name: &str, fx: Fixture| -> Outcome {
        let (p, r) = both(name, &serve(fx));
        assert_eq!(p, r, "{name}: outputs differ\n{}", diff_report(&p, &r));
        compared += 1;
        p
    };

    // recorded, one page and pages of 4
    let rec = Fixture::new(load_recorded());
    let one = check("recorded-1page", rec.clone());
    let paged = check("recorded-paged", rec.paged(4));
    assert_eq!(one.code, 0, "recorded run must succeed:\n{}", one.stdout);
    assert_eq!(one.file, paged.file, "pagination must not change the result");
    let n_layers: usize = one.stdout.lines().last().unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert_eq!(n_layers, 17, "all 17 recorded layers are read");
    expected(&states(&one), &RECORDED).unwrap();
    // covalent's parts are the recorded layers, by the digests it names
    fields(&one, &recorded_parts()).unwrap();
    // sieve 0.4.6 is in that layer and the one problem is about it
    let doc: Value = serde_json::from_slice(one.file.as_deref().unwrap()).unwrap();
    let st = &doc["realms"]["pulseengine"]["layers"]["2026.12.26"]["status"];
    assert_eq!((st["tools"]["sieve"]["count"].as_u64(), st["tools"].as_object().unwrap().len()), (Some(1), 1), "{st}");
    // the payload was called kilnd until 2026.10.31, and the title says kiln: not matched
    let st = &doc["realms"]["pulseengine"]["layers"]["2026.10.0"]["status"];
    assert_eq!((st["unmatched"].as_u64(), st["tools"].get("kiln"), st["tools"].get("kilnd")), (Some(4), None, None), "{st}");
    let earlier = check("recorded-not-covered", Fixture::new(before_the_correction()));
    expected(&states(&earlier), &[NOT_COVERED]).unwrap();

    // a document without a list, one with an empty list
    let lists = check("list-or-no-list", Fixture::new(list_or_no_list()));
    expected(&states(&lists), &LISTS).unwrap();
    let doc: Value = serde_json::from_slice(lists.file.as_deref().unwrap()).unwrap();
    assert_eq!(doc["realms"]["covalent"]["layers"]["2026.12.0"]["status"]["yanked"], "withdrawn for a test");

    // a withdrawal stays until a document speaks of withdrawals again
    let w = check("withdrawals", Fixture::new(withdrawals()));
    fields(&w, &withdrawn_as()).unwrap();

    // a part is the layer whose digest the composition names, not its name
    let c = check("compositions", Fixture::new(compositions()));
    fields(&c, &composed_as()).unwrap();

    // what is empty, unknown or left out never reads as fine
    let g = check("gaps", Fixture::new(gaps()));
    fields(&g, &gaps_as()).unwrap();

    // seeded random registries, one page and pages of 3
    let (mut seen, mut yanked, mut html) = (HashMap::<String, usize>::new(), 0, 0);
    for seed in 0..60 {
        let fx = Fixture::new(synthetic(seed));
        let a = check(&format!("seed{seed}-1page"), fx.clone());
        let b = check(&format!("seed{seed}-paged"), fx.paged(3));
        assert_eq!(a.code, 0, "seed {seed} must succeed:\n{}", a.stdout);
        assert_eq!(a.file, b.file, "seed {seed}: pagination changed the result");
        for s in states(&a).values() {
            *seen.entry(s.split(' ').next().unwrap().to_string()).or_default() += 1;
        }
        let doc: Value = serde_json::from_slice(a.file.as_deref().unwrap()).unwrap();
        for r in doc["realms"].as_object().unwrap().values() {
            yanked += r["layers"].as_object().unwrap().values().filter(|l| l["status"]["withdrawn"] == json!(true)).count();
            for p in r["status"].as_object().unwrap().values().flat_map(|d| d["problems"].as_array().unwrap()) {
                html += (p["title"] == HTML_TITLE) as usize;
                for l in p["links"].as_array().unwrap() {
                    assert!(["https://example.org/a/GHSA-1", "https://example.org/b"].contains(&l.as_str().unwrap()), "{l}");
                }
            }
        }
    }
    eprintln!("states over the random registries: {seen:?}, {yanked} withdrawn, {html} HTML titles kept as text");
    for s in ["problems", "none_listed", "not_covered", "no_list", "no_document", "part_changed", "part_missing"] {
        assert!(seen.get(s).is_some_and(|n| *n > 10), "the random registries hardly exercise {s}: {seen:?}");
    }
    assert!(yanked > 0 && html > 0);

    // a wrong digest header and a missing header
    let mut wrong = Fixture::new(synthetic(7));
    wrong.digest_header = DigestHeader::Wrong;
    let w = check("digest-wrong", wrong.clone());
    assert_eq!((w.code, w.file.is_none()), (2, true), "a wrong digest stops the fetch");
    wrong.digest_header = DigestHeader::Absent;
    assert_eq!(check("digest-absent", wrong).code, 0);

    // a blob whose bytes do not hash to the digest that names it
    let mut forged = synthetic(7);
    for b in forged.get_mut("layers").unwrap().blobs.values_mut() {
        b.push(b' ');
    }
    let f = check("blob-digest-wrong", Fixture::new(forged));
    assert_eq!((f.code, f.file.is_none()), (2, true), "a blob that is not what its digest says stops the fetch");

    // the second realm answers 500 after the first succeeded
    let mut half = Fixture::new(synthetic(8));
    half.fail = Some(("wasm-layers".into(), "tags/list".into()));
    let h = check("realm-500", half);
    assert_eq!(h.code, 2);
    assert_eq!(h.stdout.lines().count(), 1, "the first realm's line is printed");

    // a manifest without an envelope
    let mut noenv = synthetic(9);
    let repo = noenv.get_mut("covalent-layers").unwrap();
    let tag = repo.manifests.keys().next().unwrap().clone();
    repo.manifests.insert(tag, br#"{"layers":[{"digest":"sha256:00","annotations":{"eu.pulseengine.varve.role":"payload"}}]}"#.to_vec());
    assert_eq!(check("no-envelope", Fixture::new(noenv)).code, 2);

    // a realm that answers with no layer tag at all
    let mut empty = synthetic(10);
    empty.get_mut("wasm-layers").unwrap().tags = vec!["realm-bootstrap".into()];
    let e = check("empty-realm", Fixture::new(empty));
    assert_eq!((e.code, e.file.is_none()), (1, true));

    // registry unreachable: keep the committed file (exit 0), or exit 2 without one
    let dead = dead_registry();
    let (p, r) = both_with(&script(), "dead-committed", &dead, Some(b"{\"committed\":true}"));
    assert_eq!(p, r, "{}", diff_report(&p, &r));
    assert_eq!((p.code, p.file.as_deref()), (0, Some(&b"{\"committed\":true}"[..])));
    let (p, r) = both("dead-none", &dead);
    assert_eq!(p, r, "{}", diff_report(&p, &r));
    assert_eq!((p.code, p.file.is_none()), (2, true));
    compared += 2;

    eprintln!("{compared} of {compared} cases identical (stdout, exit code, layers.json bytes)");
}

/// The harness must be able to fail.
#[test]
fn negative_controls() {
    let src = std::fs::read_to_string(script()).unwrap();
    let dir = scratch("mutants");

    // 1. Drop the pagination: agrees on one page, differs on every paged registry.
    let one_page = src.replace("        m = NEXT_LINK.search(link or \"\")\n", "        m = None\n");
    assert_ne!(one_page, src, "mutant 1 did not apply");
    let m1 = dir.join("one-page.py");
    std::fs::write(&m1, one_page).unwrap();
    let rec = Fixture::new(load_recorded());
    let (p, r) = both_with(&m1, "m1-1page", &serve(rec.clone()), None);
    assert_eq!(p, r, "single-page registries do not exercise pagination");
    let (p, r) = both_with(&m1, "m1-paged", &serve(rec.paged(4)), None);
    assert_ne!(p, r, "the harness missed a script that reads only the first tag page");
    let mut caught = 0;
    for seed in 0..10 {
        let (p, r) = both_with(&m1, &format!("m1-seed{seed}"), &serve(Fixture::new(synthetic(seed)).paged(3)), None);
        if p != r {
            caught += 1;
        }
    }
    assert_eq!(caught, 10, "every paged random registry must expose the one-page mutant");

    // 2. Reverse `order` (oldest first).
    let reversed = src.replace("\"order\": tags[::-1]", "\"order\": tags");
    assert_ne!(reversed, src, "mutant 2 did not apply");
    let m2 = dir.join("reversed.py");
    std::fs::write(&m2, reversed).unwrap();
    let (p, r) = both_with(&m2, "m2", &serve(rec.clone()), None);
    assert_ne!(p, r, "the harness missed a reversed order");

    // 3. One perturbed input on one side only.
    let reg = serve(rec);
    let p = python(&script(), &reg, &scratch("m3-py"));
    let r = rust(&reg, &scratch("m3-rs"), "2026-12-05T00:00:00Z");
    assert_ne!(p, r, "a different generated_utc must show");

    // 4. Drop the first known problem of every document.
    // 5. Count a document issued together with the layer as covering it, so a
    //    layer nobody has looked at since reads as clear.
    // 6. Read a document without the field `known-problems` as an empty list.
    let now = Fixture::new(load_recorded());
    let earlier = Fixture::new(before_the_correction());
    let lists = Fixture::new(list_or_no_list());
    for (n, from, to, fx, want) in [
        (4, "in doc.get(\"known-problems\") or []]", "in (doc.get(\"known-problems\") or [])[1:]]", now, &RECORDED[..]),
        (5, "issued > made)", "issued >= made)", earlier, &[NOT_COVERED][..]),
        (6, "return isinstance(doc.get(\"known-problems\"), list)", "return True", lists, &LISTS[..]),
    ] {
        let mutant = src.replace(from, to);
        assert_ne!(mutant, src, "mutant {n} did not apply");
        let m = dir.join(format!("state-{n}.py"));
        std::fs::write(&m, mutant).unwrap();
        let (p, r) = both_with(&m, &format!("m{n}"), &serve(fx), None);
        assert_ne!(p, r, "the comparison missed mutant {n}");
        let red = expected(&states(&p), want).expect_err("the expected states missed a mutant");
        expected(&states(&r), want).unwrap();
        eprintln!("mutant {n} red: {red}");
    }

    // 7. Guess: take any word of the title for the tool, not only the first.
    let guess = src.replace("word = (p[\"title\"].split() or [\"\"])[0]",
        "word = next((w for w in p[\"title\"].split() if w in names), \"\")");
    assert_ne!(guess, src, "mutant 7 did not apply");
    let m7 = dir.join("guess.py");
    std::fs::write(&m7, guess).unwrap();
    let caught = (0..10)
        .filter(|seed| {
            let (p, r) = both_with(&m7, &format!("m7-{seed}"), &serve(Fixture::new(synthetic(*seed))), None);
            p != r
        })
        .count();
    assert!(caught > 0, "the harness missed a generator that guesses the tool");
    eprintln!("mutant 7 red on {caught} of 10 registries");
    // 8. Take the withdrawals from the newest document only.
    // 9. Take a layer as withdrawn only when a reason is given.
    // 12. A problem that names no layer concerns none.
    // 13. An unknown severity is the mildest one.
    // 14. Take the support end from the newest document only.
    // 15. Ignore the support end of a composition's parts.
    // 10. Take a part by its name, whatever its digest is.
    // 11. Compare with the registry's digest, which is never the one named.
    for (n, from, to, fx, want) in [
        (8, "slots.append(\"yanks\")", "pass", withdrawals(), withdrawn_as()),
        (9, "\"withdrawn\": tag in yanked", "\"withdrawn\": bool(reason)", withdrawals(), withdrawn_as()),
        (11, "elif src[\"manifest_digest\"] !=", "elif src[\"digest\"] !=", load_recorded(), recorded_parts()),
        (10, "elif src[\"manifest_digest\"] != inc[\"digest\"]:", "elif False:", compositions(), composed_as()),
        (12, "if not _names_layers(affected):", "if False:", gaps(), gaps_as()),
        (13, "else 0,", "else 9,", gaps(), gaps_as()),
        (14, "slots.append(\"support\")", "pass", gaps(), gaps_as()),
        (15, "ends += [end(realms[", "ends += [] and [end(realms[", gaps(), gaps_as()),
    ] {
        let mutant = src.replace(from, to);
        assert_ne!(mutant, src, "mutant {n} did not apply");
        let m = dir.join(format!("field-{n}.py"));
        std::fs::write(&m, mutant).unwrap();
        let (p, r) = both_with(&m, &format!("m{n}"), &serve(Fixture::new(fx)), None);
        assert_ne!(p, r, "the comparison missed mutant {n}");
        let red = fields(&p, &want).expect_err("the expected fields missed a mutant");
        fields(&r, &want).unwrap();
        eprintln!("mutant {n} red: {red}");
    }
    eprintln!("negative controls: 15 of 15 caught (one-page mutant on 11 paged registries)");
}

/// Refresh tests/fixtures/recorded.json from ghcr.io. Network; run by hand:
/// cargo test --manifest-path tools/fetch-layers/Cargo.toml -- --ignored record
#[test]
#[ignore]
fn record() {
    let pick: [(&str, &[&str]); 3] = [
        ("layers", &["2026.09.20", "2026.10.0", "2026.11.0", "2026.11.49", "2026.11.50", "2026.12.0", "2026.12.1", "2026.12.24", "2026.12.25", "2026.12.26"]),
        ("wasm-layers", &["2026.11.8", "2026.12.0", "2026.12.9"]),
        ("covalent-layers", &["2026.10.0", "2026.11.32", "2026.11.33", "2026.12.13"]),
    ];
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(true).build().into();
    let get = |url: &str, tok: Option<&str>, accept: Option<&str>| -> (Vec<u8>, Option<String>) {
        let mut req = agent.get(url);
        if let Some(t) = tok {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
        if let Some(a) = accept {
            req = req.header("Accept", a);
        }
        let mut resp = req.call().unwrap();
        let link = resp.headers().get("link").and_then(|v| v.to_str().ok()).map(String::from);
        (resp.body_mut().with_config().limit(64 << 20).read_to_vec().unwrap(), link)
    };
    let mut out = serde_json::Map::new();
    for (repo, tags) in pick {
        let tok: Value = serde_json::from_slice(
            &get(&format!("https://ghcr.io/token?scope=repository:pulseengine/{repo}:pull&service=ghcr.io"), None, None).0,
        )
        .unwrap();
        let tok = tok["token"].as_str().unwrap().to_string();
        // every tag, then keep the picked layers and every non-layer tag, in registry order
        let mut all = Vec::new();
        let mut url = format!("https://ghcr.io/v2/pulseengine/{repo}/tags/list");
        loop {
            let (b, link) = get(&url, Some(&tok), None);
            let v: Value = serde_json::from_slice(&b).unwrap();
            all.extend(v["tags"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()));
            match link.as_deref().and_then(|l| l.split_once('<')).and_then(|(_, r)| r.split_once('>')) {
                Some((next, _)) => url = format!("https://ghcr.io{next}"),
                None => break,
            }
        }
        let layer_tag = |t: &str| t.split('.').count() == 3 && t.split('.').all(|p| p.bytes().all(|c| c.is_ascii_digit()));
        let kept: Vec<String> = all.into_iter().filter(|t| tags.contains(&t.as_str()) || !layer_tag(t)).collect();
        let (mut manifests, mut blobs) = (serde_json::Map::new(), serde_json::Map::new());
        let statuses = kept.iter().map(String::as_str).filter(|t| t.starts_with("line-status-"));
        for t in tags.iter().copied().chain(statuses) {
            let (raw, _) = get(
                &format!("https://ghcr.io/v2/pulseengine/{repo}/manifests/{t}"),
                Some(&tok),
                Some("application/vnd.oci.image.manifest.v1+json"),
            );
            let m: Value = serde_json::from_slice(&raw).unwrap();
            for l in m["layers"].as_array().unwrap() {
                let role = l["annotations"]["eu.pulseengine.varve.role"].as_str().unwrap_or("");
                if role == "envelope" || role == "line-status" {
                    let d = l["digest"].as_str().unwrap();
                    let (b, _) = get(&format!("https://ghcr.io/v2/pulseengine/{repo}/blobs/{d}"), Some(&tok), None);
                    blobs.insert(d.to_string(), json!(String::from_utf8(b).unwrap()));
                }
            }
            manifests.insert(t.to_string(), json!(String::from_utf8(raw).unwrap()));
        }
        out.insert(repo.into(), json!({"tags": kept, "manifests": manifests, "blobs": blobs}));
    }
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/recorded.json");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, serde_json::to_vec_pretty(&Value::Object(out)).unwrap()).unwrap();
}
