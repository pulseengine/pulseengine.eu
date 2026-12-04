// rivet: verifies REQ-LAYERS-FETCH-PAGINATED

//! Equivalence gate: scripts/fetch-layers.py (the oracle, while it exists)
//! and the fetch-layers binary run against the same registry and must agree
//! on stdout, exit code and the bytes of static/layers.json.
//!
//! The registry is a fixture server in this test (std TcpListener), which
//! answers the four ghcr endpoints the tools use: /token, tags/list (one page,
//! or pages with ghcr's `Link: <...?last=X&n=0>; rel="next"`), manifests
//! (with a Docker-Content-Digest header, right, wrong or absent) and blobs.
//! Inputs:
//!  * recorded: real manifests and DSSE blobs of 12 layers across the three
//!    realms, fetched from ghcr.io on 2026-12-04, stored as the exact text
//!    served (tests/fixtures/recorded.json;
//!    `cargo test -- --ignored record` refreshes it), served as one page and
//!    as pages of 4 tags;
//!  * 60 seeded random registries: back-patched lines, missing line-status,
//!    missing issued dates, compositions with resolvable and unresolvable
//!    includes, platform churn, non-ASCII tool names, non-layer tags; each
//!    served as one page and as pages of 3;
//!  * failure paths: registry unreachable with and without a committed file,
//!    a realm answering 500 after another succeeded, a wrong digest header, a
//!    manifest without an envelope, a realm with no layer tag.
//!
//! Normalisation: none on stdout, exit code or the written file. stderr is
//! not compared (Python's exception text differs from Rust's error text).
//!
//! Negative controls: a planted mutant of the script that stops after the
//! first tag page must agree on single-page registries and differ on every
//! paged one; a mutant that reverses `order` must differ; one perturbed input
//! (generated_utc) given to one side must differ. The reference needs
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
                    entries.push(json!({"digest": format!("sha256:{:064x}", rng.next()), "annotations": {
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
                let sd = blob(&mut repo, &st);
                layers.push(json!({"digest": sd, "annotations": {"eu.pulseengine.varve.role": "line-status"}}));
            }
            layers.push(json!({"digest": format!("sha256:{:064x}", rng.next()), "annotations": {"eu.pulseengine.varve.role": "payload"}}));
            layers.push(json!({"digest": format!("sha256:{:064x}", rng.next())}));
            let manifest = json!({"schemaVersion": 2, "mediaType": "application/vnd.oci.image.manifest.v1+json",
                                  "layers": layers});
            repo.manifests.insert(tag.clone(), serde_json::to_vec_pretty(&manifest).unwrap());
        }
        let mut tag_list: Vec<String> = tags.iter().map(|(_, t)| t.clone()).collect();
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
    assert_eq!(n_layers, 12, "all 12 recorded layers are read");

    // seeded random registries, one page and pages of 3
    for seed in 0..60 {
        let fx = Fixture::new(synthetic(seed));
        let a = check(&format!("seed{seed}-1page"), fx.clone());
        let b = check(&format!("seed{seed}-paged"), fx.paged(3));
        assert_eq!(a.code, 0, "seed {seed} must succeed:\n{}", a.stdout);
        assert_eq!(a.file, b.file, "seed {seed}: pagination changed the result");
    }

    // a wrong digest header and a missing header
    let mut wrong = Fixture::new(synthetic(7));
    wrong.digest_header = DigestHeader::Wrong;
    let w = check("digest-wrong", wrong.clone());
    assert_eq!((w.code, w.file.is_none()), (2, true), "a wrong digest stops the fetch");
    wrong.digest_header = DigestHeader::Absent;
    assert_eq!(check("digest-absent", wrong).code, 0);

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
    eprintln!("negative controls: 3 of 3 caught (one-page mutant on 11 paged registries)");
}

/// Refresh tests/fixtures/recorded.json from ghcr.io. Network; run by hand:
/// cargo test --manifest-path tools/fetch-layers/Cargo.toml -- --ignored record
#[test]
#[ignore]
fn record() {
    let pick: [(&str, &[&str]); 3] = [
        ("layers", &["2026.09.20", "2026.10.0", "2026.11.0", "2026.11.49", "2026.11.50", "2026.12.0", "2026.12.1"]),
        ("wasm-layers", &["2026.11.8", "2026.12.0"]),
        ("covalent-layers", &["2026.10.0", "2026.11.32", "2026.11.33"]),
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
        for t in tags {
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
