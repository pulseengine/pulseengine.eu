// rivet: implements REQ-LAYERS-FETCH-PAGINATED
// rivet: implements REQ-LAYERS-KNOWN-PROBLEMS
//! Fetch every published varve layer's signed metadata from ghcr.io into
//! static/layers.json. A port of scripts/fetch-layers.py: same output bytes,
//! same stdout, same exit codes (tests/equivalence.rs holds it to that).
//!
//! A varve layer is an OCI artifact whose signed metadata sits in its own
//! blobs, each tagged by an `eu.pulseengine.varve.role` annotation
//! (`envelope`, `payload`, `line-status`). GHCR issues an anonymous pull token
//! for a public package, so none of this needs varve itself.
//!
//! The tag list is paginated: ghcr answers 100 tags per page and points at the
//! next one with `Link: <...>; rel="next"`. Every page is followed.
//!
//! Known problems: a layer's state comes from its line's status document
//! (tag `line-status-YYYY.MM`, or a baseline copy in a layer's own blobs;
//! the highest counter is used, as varve does). A document without the field
//! `known-problems` holds no list, which is not an empty one. See the Python
//! script's docstring for the states.
//!
//! Checked here: every manifest and every blob hashes to the digest that
//! names it. NOT checked here: the DSSE signatures.
//!
//! Exit: 0 wrote the file (or kept the committed one after a registry
//! hiccup) · 1 a realm answered but held no usable layer · 2 cannot reach
//! ghcr and no committed file to keep.
//!
//! Environment: PULSEENGINE_LAYERS_REGISTRY (default https://ghcr.io),
//! PULSEENGINE_LAYERS_ROOT (default the repository root; the output is
//! <root>/static/layers.json), PULSEENGINE_LAYERS_NOW (default the current UTC
//! time, written as generated_utc).

mod pyjson;

use base64::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

const REALMS: [(&str, &str); 3] = [
    ("pulseengine", "layers"),
    ("pulseengine-wasm", "wasm-layers"),
    ("covalent", "covalent-layers"),
];
const MANIFEST_ACCEPT: &str = "application/vnd.oci.image.manifest.v1+json";
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_PAGES: usize = 100;
const SEVERITIES: [&str; 4] = ["critical", "high", "medium", "low"];

/// How a step failed, in the Python script's terms. `Fetch` is what it
/// catches (URLError, TimeoutError, KeyError): a registry hiccup that keeps
/// the committed file. `Crash` is everything it does not catch: exit 1.
#[derive(Debug)]
enum Fail {
    Fetch(String),
    Crash(String),
}

type R<T> = Result<T, Fail>;

fn key_error(what: &str) -> Fail {
    Fail::Fetch(format!("KeyError: {what}"))
}

fn crash(what: impl Into<String>) -> Fail {
    Fail::Crash(what.into())
}

struct Registry {
    base: String,
    agent: ureq::Agent,
}

impl Registry {
    fn new() -> Self {
        let base = std::env::var("PULSEENGINE_LAYERS_REGISTRY")
            .unwrap_or_else(|_| "https://ghcr.io".into())
            .trim_end_matches('/')
            .to_string();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(true)
            .build()
            .into();
        Registry { base, agent }
    }

    /// GET `url`; the body and the named response headers.
    fn get(&self, url: &str, headers: &[(&str, &str)], want: &[&str]) -> R<(Vec<u8>, Vec<Option<String>>)> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut resp = req.call().map_err(|e| Fail::Fetch(format!("{url}: {e}")))?;
        let got = want
            .iter()
            .map(|h| resp.headers().get(*h).and_then(|v| v.to_str().ok()).map(String::from))
            .collect();
        let body = resp
            .body_mut()
            .with_config()
            .limit(256 * 1024 * 1024)
            .read_to_vec()
            .map_err(|e| Fail::Fetch(format!("{url}: {e}")))?;
        Ok((body, got))
    }

    fn token(&self, repo: &str) -> R<String> {
        let url = format!("{}/token?scope=repository:pulseengine/{repo}:pull&service=ghcr.io", self.base);
        let (body, _) = self.get(&url, &[], &[])?;
        match parse(&body)?.get("token") {
            Some(Value::String(t)) => Ok(t.clone()),
            Some(_) => Err(crash("token is not a string")),
            None => Err(key_error("'token'")),
        }
    }

    /// A blob's JSON, after its bytes hashed to the digest that names it.
    fn blob(&self, repo: &str, digest: &str) -> R<Value> {
        let url = format!("{}/v2/pulseengine/{repo}/blobs/{digest}", self.base);
        let auth = format!("Bearer {}", self.token(repo)?);
        let (raw, _) = self.get(&url, &[("Authorization", &auth)], &[])?;
        let computed = format!("sha256:{}", hex(&Sha256::digest(&raw)));
        if computed != digest {
            return Err(key_error(&format!("{repo}: blob {digest} hashes to {computed}")));
        }
        parse(&raw)
    }

    /// Every tag of the repository, following the registry's pagination.
    fn tags(&self, repo: &str) -> R<Vec<Value>> {
        let mut url = format!("{}/v2/pulseengine/{repo}/tags/list", self.base);
        let mut tags = Vec::new();
        for _ in 0..MAX_PAGES {
            let auth = format!("Bearer {}", self.token(repo)?);
            let (body, hdr) = self.get(&url, &[("Authorization", &auth)], &["link"])?;
            match parse(&body)?.get("tags") {
                Some(Value::Array(a)) => tags.extend(a.iter().cloned()),
                Some(_) => return Err(crash("'tags' is not a list")),
                None => return Err(key_error("'tags'")),
            }
            match next_link(hdr[0].as_deref().unwrap_or("")) {
                Some(next) => url = urljoin(&url, &next),
                None => return Ok(tags),
            }
        }
        Err(key_error(&format!("{repo}: tag list still paginating after {MAX_PAGES} pages")))
    }

    /// The manifest and its OCI digest: sha256 over the exact bytes served.
    /// Where the registry also sends Docker-Content-Digest the two must agree.
    fn manifest(&self, repo: &str, tag: &str) -> R<(Value, String)> {
        let url = format!("{}/v2/pulseengine/{repo}/manifests/{tag}", self.base);
        let auth = format!("Bearer {}", self.token(repo)?);
        let (raw, hdr) = self.get(
            &url,
            &[("Authorization", &auth), ("Accept", MANIFEST_ACCEPT)],
            &["docker-content-digest"],
        )?;
        let digest = format!("sha256:{}", hex(&Sha256::digest(&raw)));
        if let Some(sent) = &hdr[0] {
            if !sent.is_empty() && *sent != digest {
                return Err(key_error(&format!("{repo}:{tag} digest header {sent} != computed {digest}")));
            }
        }
        Ok((parse(&raw)?, digest))
    }

    /// A DSSE envelope's payload is base64 of the JSON it signs.
    fn signed(&self, repo: &str, digest: &str) -> R<Vec<u8>> {
        let blob = self.blob(repo, digest)?;
        let payload = match blob.get("payload") {
            Some(Value::String(p)) => p.clone(),
            Some(_) => return Err(crash("payload is not a string")),
            None => return Err(key_error("'payload'")),
        };
        // b64decode without validate=True discards characters outside the alphabet.
        let clean: String = payload
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
            .collect();
        base64::engine::general_purpose::STANDARD
            .decode(clean.as_bytes())
            .map_err(|e| crash(format!("base64: {e}")))
    }

    fn dsse(&self, repo: &str, digest: &str) -> R<Value> {
        parse(&self.signed(repo, digest)?)
    }
}

fn parse(bytes: &[u8]) -> R<Value> {
    serde_json::from_slice(bytes).map_err(|e| crash(format!("json: {e}")))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The regex `<([^>]+)>\s*;\s*rel="?next"?`, leftmost match.
fn next_link(link: &str) -> Option<String> {
    let b = link.as_bytes();
    for (i, _) in link.match_indices('<') {
        let rest = &link[i + 1..];
        let Some(end) = rest.find('>') else { continue };
        if end == 0 {
            continue;
        }
        let mut j = i + 1 + end + 1;
        let ws = |j: &mut usize| {
            while *j < b.len() && matches!(b[*j], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
                *j += 1;
            }
        };
        ws(&mut j);
        if j >= b.len() || b[j] != b';' {
            continue;
        }
        j += 1;
        ws(&mut j);
        let tail = &link[j..];
        let Some(tail) = tail.strip_prefix("rel=") else { continue };
        let tail = tail.strip_prefix('"').unwrap_or(tail);
        if tail.starts_with("next") {
            return Some(rest[..end].to_string());
        }
    }
    None
}

/// urllib.parse.urljoin for the forms a registry sends: absolute,
/// scheme-relative, root-relative, query-only and path-relative.
fn urljoin(base: &str, rel: &str) -> String {
    if rel.starts_with("http://") || rel.starts_with("https://") {
        return rel.to_string();
    }
    let (scheme, after) = base.split_once("://").unwrap_or(("https", base));
    let host_end = after.find('/').unwrap_or(after.len());
    let origin = format!("{scheme}://{}", &after[..host_end]);
    if let Some(r) = rel.strip_prefix("//") {
        return format!("{scheme}://{r}");
    }
    if rel.starts_with('/') {
        return format!("{origin}{rel}");
    }
    let path_q = &after[host_end..];
    let path = path_q.split(['?', '#']).next().unwrap_or("");
    if rel.starts_with('?') {
        return format!("{origin}{path}{rel}");
    }
    let dir = match path.rfind('/') {
        Some(k) => &path[..=k],
        None => "/",
    };
    format!("{origin}{dir}{rel}")
}

/// Python truthiness of a JSON value.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(true),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

fn get_or_null(m: &Map<String, Value>, k: &str) -> Value {
    m.get(k).cloned().unwrap_or(Value::Null)
}

fn as_obj<'a>(v: &'a Value, what: &str) -> R<&'a Map<String, Value>> {
    v.as_object().ok_or_else(|| crash(format!("{what} is not an object")))
}

fn idx<'a>(m: &'a Map<String, Value>, k: &str) -> R<&'a Value> {
    m.get(k).ok_or_else(|| key_error(&format!("'{k}'")))
}

fn as_list<'a>(v: &'a Value, what: &str) -> R<&'a Vec<Value>> {
    v.as_array().ok_or_else(|| crash(format!("{what} is not a list")))
}

fn as_str<'a>(v: &'a Value, what: &str) -> R<&'a str> {
    v.as_str().ok_or_else(|| crash(format!("{what} is not a string")))
}

/// `tuple(int(p) for p in tag.split("."))`
fn sort_key(tag: &str) -> R<Vec<i64>> {
    tag.split('.').map(py_int_str).collect()
}

fn py_int_str(s: &str) -> R<i64> {
    let t = s.trim();
    let t = t.strip_prefix('+').unwrap_or(t);
    let digits = t.strip_prefix('-').unwrap_or(t);
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit() || c == b'_') || digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
        return Err(crash(format!("int({s:?})")));
    }
    t.replace('_', "").parse::<i64>().map_err(|_| crash(format!("int({s:?})")))
}

/// `int(value)` for an annotation that may be a string or a number.
fn py_int(v: &Value) -> R<i64> {
    match v {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f.trunc() as i64))
            .ok_or_else(|| crash("int of a number")),
        Value::String(s) => py_int_str(s),
        Value::Bool(b) => Ok(*b as i64),
        _ => Err(crash("int() of a non-number")),
    }
}

/// A stable sort by a fallible key, the way `list.sort(key=...)` is stable.
fn sorted_by_key(items: &[String], key: impl Fn(&str) -> R<Vec<i64>>) -> R<Vec<String>> {
    let mut keyed = items.iter().map(|t| Ok((key(t)?, t.clone()))).collect::<R<Vec<_>>>()?;
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(keyed.into_iter().map(|(_, t)| t).collect())
}

fn is_layer_tag(t: &str) -> bool {
    // ^\d{4}\.\d{2}\.\d+$
    let p: Vec<&str> = t.split('.').collect();
    p.len() == 3
        && p[0].len() == 4
        && p[1].len() == 2
        && !p[2].is_empty()
        && p.iter().all(|s| s.bytes().all(|c| c.is_ascii_digit()))
}

/// The line of a `line-status-YYYY.MM` tag.
fn status_tag_line(t: &str) -> Option<&str> {
    let line = t.strip_prefix("line-status-")?;
    let b = line.as_bytes();
    let ok = b.len() == 7 && b[4] == b'.' && b.iter().enumerate().all(|(i, c)| i == 4 || c.is_ascii_digit());
    ok.then_some(line)
}

fn line_of(tag: &str, layer: &Value) -> R<String> {
    if truthy(layer.get("line")) {
        return Ok(as_str(&layer["line"], "line")?.to_string());
    }
    Ok(tag.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or_else(|| tag.to_string()))
}

/// The manifest's blobs by their `eu.pulseengine.varve.role` annotation.
fn roles(manifest: &Value) -> R<HashMap<Option<String>, String>> {
    let manifest = as_obj(manifest, "manifest")?;
    let mut roles = HashMap::new();
    for l in as_list(idx(manifest, "layers")?, "layers")? {
        let l = as_obj(l, "layer")?;
        let role = match l.get("annotations") {
            Some(a) => as_obj(a, "annotations")?.get("eu.pulseengine.varve.role").cloned(),
            None => None,
        };
        let role = match role {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s),
            Some(_) => return Err(crash("role is not a string")),
        };
        roles.insert(role, as_str(idx(l, "digest")?, "digest")?.to_string());
    }
    Ok(roles)
}

/// A line's status document, and where it was read.
struct StatusDoc {
    counter: i64,
    source: String,
    digest: String,
    doc: Map<String, Value>,
}

/// A line's newest status document, and its newest one with a list of problems,
/// with withdrawn layers and with a support end: a deposit can make one
/// without, and what is already published must not vanish with it.
#[derive(Default)]
struct LineDocs {
    newest: Option<StatusDoc>,
    listed: Option<StatusDoc>,
    yanks: Option<StatusDoc>,
    support: Option<StatusDoc>,
}

/// An empty list says "none listed"; a missing one says nothing.
fn has_list(doc: &Map<String, Value>) -> bool {
    doc.get("known-problems").is_some_and(Value::is_array)
}

/// Keep `doc` unless the line has one with a higher counter, in each of the
/// places it belongs to. One for another line, or without a counter or
/// an issue date, is not used.
fn keep_newest(docs: &mut Docs, line: &str, source: String, digest: &str, doc: &Map<String, Value>) -> R<()> {
    let counter = match (doc.get("line"), doc.get("counter").and_then(Value::as_i64), doc.get("issued-at")) {
        (Some(Value::String(l)), Some(c), Some(Value::String(_))) if l == line => c,
        _ => {
            eprintln!("warning: {source}: not a usable status document for line {line}");
            return Ok(());
        }
    };
    let kept = docs.entry(line.to_string()).or_default();
    let keep = |slot: &mut Option<StatusDoc>| {
        if slot.as_ref().is_none_or(|d| counter >= d.counter) {
            *slot = Some(StatusDoc { counter, source: source.clone(), digest: digest.to_string(), doc: doc.clone() });
        }
    };
    keep(&mut kept.newest);
    if has_list(doc) {
        keep(&mut kept.listed);
    }
    match doc.get("yanked") {
        None | Some(Value::Null) => {}
        Some(Value::Object(_)) => keep(&mut kept.yanks),
        Some(_) => return Err(key_error(&format!("{source}: yanked is not a map"))),
    }
    if doc.get("support-until").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
        keep(&mut kept.support);
    }
    Ok(())
}

type Docs = HashMap<String, LineDocs>;

fn fetch_realm(reg: &Registry, repo: &str) -> R<(Map<String, Value>, Docs)> {
    let every = reg.tags(repo)?;
    let mut docs = Docs::new();
    let mut tags = Vec::new();
    for t in &every {
        let s = as_str(t, "tag")?;
        if is_layer_tag(s) {
            tags.push(s.to_string());
        }
    }
    let tags = sorted_by_key(&tags, sort_key)?;
    let mut layers = Map::new();
    for tag in &tags {
        let (manifest, digest) = reg.manifest(repo, tag)?;
        let roles = roles(&manifest)?;
        let env_digest = roles.get(&Some("envelope".into())).ok_or_else(|| key_error("'envelope'"))?;
        let signed = reg.signed(repo, env_digest)?;
        let env = parse(&signed)?;
        let status = match roles.get(&Some("line-status".into())) {
            Some(d) => reg.dsse(repo, d)?,
            None => json!({}),
        };
        let env = as_obj(&env, "envelope")?;
        let status = as_obj(&status, "line-status")?;
        let ann = as_obj(idx(env, "annotations")?, "annotations")?;

        let mut tools = Map::new();
        let mut includes = Vec::new();
        let manifests = as_list(idx(env, "manifests")?, "manifests")?;
        for entry in manifests {
            let entry = as_obj(entry, "entry")?;
            let a = as_obj(idx(entry, "annotations")?, "annotations")?;
            if a.get("eu.pulseengine.varve.kind") == Some(&Value::String("layer".into())) {
                let mut inc = Map::new();
                inc.insert("realm".into(), get_or_null(a, "eu.pulseengine.varve.include.realm"));
                inc.insert("layer".into(), get_or_null(a, "eu.pulseengine.varve.include.layer"));
                inc.insert("digest".into(), idx(entry, "digest")?.clone());
                includes.push(Value::Object(inc));
                continue;
            }
            if !truthy(a.get("eu.pulseengine.tool")) {
                continue;
            }
            let name = as_str(&a["eu.pulseengine.tool"], "tool name")?.to_string();
            if !tools.contains_key(&name) {
                let kind = if truthy(a.get("eu.pulseengine.varve.kind")) {
                    a["eu.pulseengine.varve.kind"].clone()
                } else {
                    Value::String("tool".into())
                };
                let mut t = Map::new();
                t.insert("name".into(), Value::String(name.clone()));
                t.insert("version".into(), get_or_null(a, "eu.pulseengine.tool.version"));
                t.insert("kind".into(), kind);
                t.insert("proof".into(), get_or_null(a, "eu.pulseengine.source.proof"));
                t.insert("asserts".into(), get_or_null(a, "eu.pulseengine.source.proof-asserts"));
                t.insert("repo".into(), get_or_null(a, "eu.pulseengine.source.repo"));
                t.insert("release".into(), get_or_null(a, "eu.pulseengine.source.release"));
                t.insert("platforms".into(), Value::Array(vec![]));
                tools.insert(name.clone(), Value::Object(t));
            }
            if truthy(a.get("eu.pulseengine.platform")) {
                if let Some(Value::Array(p)) = tools.get_mut(&name).and_then(|t| t.get_mut("platforms")) {
                    p.push(a["eu.pulseengine.platform"].clone());
                }
            }
        }

        let mut l = Map::new();
        l.insert("layer".into(), ann.get("eu.pulseengine.varve.layer").cloned().unwrap_or(Value::String(tag.clone())));
        l.insert("digest".into(), Value::String(digest));
        // What a composition names: the signed layer manifest itself, not the
        // registry's wrapper around it.
        l.insert("manifest_digest".into(), Value::String(format!("sha256:{}", hex(&Sha256::digest(&signed)))));
        l.insert("counter".into(), json!(py_int(ann.get("eu.pulseengine.varve.counter").unwrap_or(&json!(0)))?));
        l.insert("channel".into(), get_or_null(ann, "eu.pulseengine.varve.channel"));
        l.insert("line".into(), get_or_null(ann, "eu.pulseengine.varve.line"));
        l.insert("created".into(), get_or_null(ann, "org.opencontainers.image.created"));
        l.insert("issued".into(), get_or_null(status, "issued-at"));
        l.insert("support_until".into(), get_or_null(status, "support-until"));
        l.insert("payloads".into(), json!(manifests.len()));
        l.insert("tools".into(), Value::Object(tools));
        l.insert("includes".into(), Value::Array(includes));
        let l = Value::Object(l);
        if let Some(d) = roles.get(&Some("line-status".into())) {
            keep_newest(&mut docs, &line_of(tag, &l)?, format!("layer {tag}"), d, status)?;
        }
        layers.insert(tag.clone(), l);
    }

    // The line's own tag comes last, so it wins over a baseline copy with the
    // same counter.
    let lines = layers.iter().map(|(t, l)| line_of(t, l)).collect::<R<Vec<_>>>()?;
    for tag in &every {
        let tag = as_str(tag, "tag")?;
        let Some(line) = status_tag_line(tag).filter(|l| lines.iter().any(|x| x == l)) else { continue };
        let (manifest, _) = reg.manifest(repo, tag)?;
        let roles = roles(&manifest)?;
        let digest = roles.get(&Some("line-status".into())).ok_or_else(|| key_error("'line-status'"))?;
        let doc = reg.dsse(repo, digest)?;
        keep_newest(&mut docs, line, tag.to_string(), digest, as_obj(&doc, "line-status")?)?;
    }
    let mut realm = Map::new();
    realm.insert("registry".into(), Value::String(format!("oci://ghcr.io/pulseengine/{repo}")));
    realm.insert("order".into(), Value::Array(tags.iter().rev().map(|t| Value::String(t.clone())).collect()));
    realm.insert("layers".into(), Value::Object(layers));
    // Filled by add_status; placed here to keep the key order of the script.
    realm.insert("status".into(), json!({}));
    Ok((realm, docs))
}

fn tool_names(tools: &Value) -> Vec<String> {
    let mut n: Vec<String> = tools.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    n.sort();
    n
}

/// A string-valued `issued`, or "" for a falsy one (`issued or ""`).
fn issued_or_empty(v: &Value) -> R<String> {
    if !truthy(Some(v)) {
        return Ok(String::new());
    }
    Ok(as_str(v, "issued")?.to_string())
}

fn platform_set(v: &Value) -> R<Vec<String>> {
    let mut s = Vec::new();
    for p in as_list(v, "platforms")? {
        s.push(as_str(p, "platform")?.to_string());
    }
    s.sort();
    s.dedup();
    Ok(s)
}

/// Diff each layer against its predecessor IN ITS OWN LINE; see the Python
/// script's add_diffs for why lines are diffed separately and why the first
/// layer of a line resolves its branch point by issue time.
fn add_diffs(realm: &mut Map<String, Value>) -> R<()> {
    let layer_tags: Vec<String> = realm["layers"].as_object().unwrap().keys().cloned().collect();
    let mut by_line: Vec<(String, Vec<String>)> = Vec::new();
    for tag in &layer_tags {
        let line = line_of(tag, &realm["layers"][tag])?;
        match by_line.iter_mut().find(|(l, _)| *l == line) {
            Some((_, v)) => v.push(tag.clone()),
            None => by_line.push((line, vec![tag.clone()])),
        }
    }

    for (line, tags) in by_line.iter_mut() {
        *tags = sorted_by_key(tags, sort_key)?;
        let n = tags.len();
        for i in 0..n {
            let mut diff = Map::new();
            let mut versions = Vec::new();
            let mut added = Vec::new();
            let mut removed = Vec::new();
            let mut platforms = Vec::new();
            if i > 0 {
                let prev = realm["layers"][&tags[i - 1]]["tools"].clone();
                let now = realm["layers"][&tags[i]]["tools"].clone();
                for name in tool_names(&now) {
                    if let Some(p) = prev.get(&name) {
                        let c = &now[&name];
                        if p["version"] != c["version"] {
                            versions.push(json!({"tool": name, "from": p["version"], "to": c["version"]}));
                        }
                        let was = platform_set(&p["platforms"])?;
                        let is = platform_set(&c["platforms"])?;
                        if was != is {
                            let lost: Vec<&String> = was.iter().filter(|x| !is.contains(x)).collect();
                            let gained: Vec<&String> = is.iter().filter(|x| !was.contains(x)).collect();
                            platforms.push(json!({"tool": name, "lost": lost, "gained": gained}));
                        }
                    }
                }
                for name in tool_names(&now) {
                    if prev.get(&name).is_none() {
                        added.push(json!({"tool": name, "version": now[&name]["version"]}));
                    }
                }
                for name in tool_names(&prev) {
                    if now.get(&name).is_none() {
                        removed.push(Value::String(name));
                    }
                }
            }
            diff.insert("versions".into(), Value::Array(versions));
            diff.insert("added".into(), Value::Array(added));
            diff.insert("removed".into(), Value::Array(removed));
            diff.insert("platforms".into(), Value::Array(platforms));
            let cur = realm["layers"][&tags[i]].as_object_mut().unwrap();
            cur.insert("prev".into(), if i > 0 { Value::String(tags[i - 1].clone()) } else { Value::Null });
            cur.insert("line_position".into(), json!({"line": line, "index": i, "of": n}));
            cur.insert("diff".into(), Value::Object(diff));
        }
    }

    // branched_from: the layer newest in the realm (by issue time) when a
    // line's first layer was issued.
    let mut by_issued: Vec<(String, String)> = Vec::new();
    for tag in &layer_tags {
        by_issued.push((tag.clone(), issued_or_empty(&realm["layers"][tag]["issued"])?));
    }
    by_issued.sort_by(|a, b| a.1.cmp(&b.1));
    for tag in &layer_tags {
        let layer = realm["layers"][tag].clone();
        let mut bf = Value::Null;
        if !(truthy(layer.get("prev")) || !truthy(layer.get("issued"))) {
            let mine = as_str(&layer["issued"], "issued")?.to_string();
            let earlier: Vec<&String> = by_issued
                .iter()
                .filter(|(_, iss)| !iss.is_empty() && *iss < mine)
                .map(|(t, _)| t)
                .collect();
            if let Some(parent) = earlier.last() {
                let p = &realm["layers"][*parent];
                let src = &p["tools"];
                let now = &layer["tools"];
                let versions: Vec<Value> = tool_names(now)
                    .into_iter()
                    .filter(|n| src.get(n).is_some() && src[n]["version"] != now[n]["version"])
                    .map(|n| json!({"tool": n, "from": src[&n]["version"], "to": now[&n]["version"]}))
                    .collect();
                let added: Vec<String> = tool_names(now).into_iter().filter(|n| src.get(n).is_none()).collect();
                let removed: Vec<String> = tool_names(src).into_iter().filter(|n| now.get(n).is_none()).collect();
                let mut m = Map::new();
                m.insert("layer".into(), Value::String((*parent).clone()));
                m.insert("line".into(), p.get("line").cloned().unwrap_or(Value::Null));
                m.insert("versions".into(), Value::Array(versions));
                m.insert("added".into(), json!(added));
                m.insert("removed".into(), json!(removed));
                bf = Value::Object(m);
            }
        }
        realm["layers"][tag].as_object_mut().unwrap().insert("branched_from".into(), bf);
    }

    // Lines newest-first by line identity, not by recent activity.
    let mut lines = Vec::new();
    for (line, tags) in &by_line {
        let mut newest = String::new();
        let mut first = true;
        for t in tags {
            let iss = issued_or_empty(&realm["layers"][t]["issued"])?;
            if first || iss > newest {
                newest = iss;
                first = false;
            }
        }
        let desc: Vec<Value> = tags.iter().rev().map(|t| Value::String(t.clone())).collect();
        lines.push((sort_key(line)?, json!({"line": line, "layers": desc, "newest_issued": newest})));
    }
    // sorted(..., reverse=True) keeps equal keys in their original order.
    lines.sort_by(|a, b| b.0.cmp(&a.0));
    realm.insert("lines".into(), Value::Array(lines.into_iter().map(|(_, v)| v).collect()));
    Ok(())
}

/// A UTC time in the one form that compares as text, or None.
fn instant(v: &Value) -> Option<&str> {
    let s = v.as_str()?;
    let ok = s.len() == 20
        && s.bytes().zip(b"dddd-dd-ddTdd:dd:ddZ").all(|(c, p)| if *p == b'd' { c.is_ascii_digit() } else { c == *p });
    ok.then_some(s)
}

/// Was the status document issued after the layer? Unknown counts as no.
fn newer(doc: &Map<String, Value>, layer: &Value) -> bool {
    let made = if truthy(layer.get("created")) { &layer["created"] } else { &layer["issued"] };
    matches!((instant(&doc["issued-at"]), instant(made)), (Some(i), Some(m)) if i > m)
}

/// The https:// links in a problem's `detection` text, each once.
fn https_links(text: &str) -> Vec<String> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "._~:/?#@!$&*+=%-".contains(c);
    let mut links: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find("https://") {
        let tail = &rest[i..];
        let end = tail.find(|c| !allowed(c)).unwrap_or(tail.len());
        rest = &tail[end..];
        if end == "https://".len() {
            continue;
        }
        let link = tail[..end].trim_end_matches(['.', ':', '!', '?']).to_string();
        if !links.contains(&link) {
            links.push(link);
        }
    }
    links
}

/// One known problem, with its affected layers as ranges over the line.
fn problem(p: &Value, tags: &[String], covered: &[bool]) -> R<Value> {
    let p = as_obj(p, "known problem")?;
    // Names no layer: nobody can say which layers are free of it.
    let none = vec![];
    let affected = match idx(p, "affected")? {
        Value::Array(a) if a.iter().all(|t| t.as_str().is_some_and(is_layer_tag)) => a,
        _ => &none,
    };
    let listed = |t: &String| affected.iter().any(|a| a.as_str() == Some(t));
    let hit: Vec<usize> = (0..tags.len()).filter(|i| listed(&tags[*i])).collect();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &i in &hit {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == i => r.1 = i,
            _ => runs.push((i, i)),
        }
    }
    let mut ranges: Vec<Value> = runs.iter().map(|(a, b)| json!([tags[*a], tags[*b]])).collect();
    ranges.extend(affected.iter().filter(|a| !tags.iter().any(|t| a.as_str() == Some(t))).map(|a| json!([a, a])));
    let next = hit.last().map(|i| i + 1).filter(|i| *i < tags.len());
    let severity = as_str(idx(p, "severity")?, "severity")?.trim();
    let title = as_str(idx(p, "title")?, "title")?.trim();
    let detection = match p.get("detection") {
        d if !truthy(d) => "",
        d => as_str(d.unwrap(), "detection")?,
    };
    Ok(json!({
        "id": idx(p, "id")?,
        "title": if title.is_empty() { "No title given" } else { title },
        "severity": severity,
        // 0: a word varve does not know comes before critical, as in varve
        "rank": SEVERITIES.iter().position(|s| *s == severity.to_lowercase()).map_or(0, |i| i + 1),
        "affected": affected,
        "ranges": ranges,
        "next": next.map(|i| json!({"layer": tags[i], "covered": covered[i]})),
        "workaround": get_or_null(p, "workaround"),
        "detection": get_or_null(p, "detection"),
        "mitigation": get_or_null(p, "mitigation"),
        "links": https_links(detection),
    }))
}

/// Give every layer its state, from its line's newest list of problems. The
/// withdrawn layers and the support end come from the newest document that has
/// them.
fn add_status(realm: &mut Map<String, Value>, docs: &Docs) -> R<()> {
    let mut out = Map::new();
    for entry in realm["lines"].as_array().unwrap().clone() {
        let line = entry["line"].as_str().unwrap();
        let tags: Vec<String> =
            entry["layers"].as_array().unwrap().iter().rev().map(|t| t.as_str().unwrap().to_string()).collect();
        let newest = docs.get(line).and_then(|d| d.newest.as_ref());
        let found = docs.get(line).and_then(|d| d.listed.as_ref()).or(newest);
        let covered: Vec<bool> =
            tags.iter().map(|t| found.is_some_and(|d| newer(&d.doc, &realm["layers"][t]))).collect();
        let mut problems = Vec::new();
        let yanked = docs.get(line).and_then(|d| d.yanks.as_ref()).map_or(json!({}), |d| d.doc["yanked"].clone());
        if let Some(d) = found {
            if has_list(&d.doc) {
                for p in as_list(&d.doc["known-problems"], "known-problems")? {
                    problems.push(problem(p, &tags, &covered)?);
                }
            }
        }
        let support = docs.get(line).and_then(|d| d.support.as_ref()).map(|d| d.doc["support-until"].clone());
        let yanks = as_obj(&yanked, "yanked")?;
        let issued = found.map(|d| d.doc["issued-at"].clone()).unwrap_or(Value::Null);
        for (tag, covered) in tags.iter().zip(&covered) {
            let listed = |p: &Value| {
                let affected = p["affected"].as_array().unwrap();
                affected.is_empty() || affected.iter().any(|a| a.as_str() == Some(tag))
            };
            let mut hits: Vec<usize> = (0..problems.len()).filter(|i| listed(&problems[*i])).collect();
            hits.sort_by_key(|i| problems[*i]["rank"].as_u64());
            let state = match (found, hits.is_empty(), covered) {
                (None, _, _) => "no_document",
                (Some(d), _, _) if !has_list(&d.doc) => "no_list",
                (_, false, _) => "problems",
                (_, _, true) => "none_listed",
                _ => "not_covered",
            };
            realm["layers"][tag].as_object_mut().unwrap().insert(
                "status".into(),
                json!({
                    "state": state,
                    "issued": issued,
                    "covered": covered,
                    "count": hits.len(),
                    "worst": hits.first().map(|i| problems[*i]["severity"].clone()),
                    "problems": hits,
                    "withdrawn": yanks.contains_key(tag),
                    "yanked": yanks.get(tag).and_then(Value::as_str).map(str::trim).filter(|r| !r.is_empty()),
                }),
            );
        }
        if let Some(d) = found {
            out.insert(
                line.to_string(),
                json!({
                    "counter": d.counter,
                    "issued": issued,
                    "support_until": support,
                    "source": d.source,
                    "digest": d.digest,
                    "has_list": has_list(&d.doc),
                    "yanked": yanked,
                    "problems": problems,
                }),
            );
        }
    }
    realm.insert("status".into(), Value::Object(out));
    Ok(())
}

/// Which tool of the layer each listed problem is about: the one whose name is
/// exactly the title's first word. Anything else is counted, not guessed.
fn add_tools_concerned(realms: &mut Map<String, Value>) -> R<()> {
    let snapshot = realms.clone();
    for (_, realm) in realms.iter_mut() {
        let status = realm["status"].clone();
        for (tag, layer) in realm["layers"].as_object_mut().unwrap().iter_mut() {
            let line = line_of(tag, layer)?;
            let has = |name: &str| {
                layer["tools"].get(name).is_some()
                    || layer["includes"].as_array().unwrap().iter().any(|i| {
                        i["resolved"] == json!(true)
                            && snapshot[i["realm"].as_str().unwrap()]["layers"][i["layer"].as_str().unwrap()]["tools"]
                                .get(name)
                                .is_some()
                    })
            };
            let mut tools = Map::new();
            let mut unmatched = 0;
            for n in layer["status"]["problems"].as_array().unwrap() {
                let p = &status[&line]["problems"][n.as_u64().unwrap() as usize];
                let word = as_str(&p["title"], "title")?.split_whitespace().next().unwrap_or("");
                if !has(word) {
                    unmatched += 1;
                    continue;
                }
                let t = tools
                    .entry(word)
                    .or_insert_with(|| json!({"count": 0, "worst": p["severity"], "rank": p["rank"], "first": n}));
                t["count"] = json!(t["count"].as_u64().unwrap() + 1);
            }
            layer["status"]["tools"] = Value::Object(tools);
            layer["status"]["unmatched"] = json!(unmatched);
        }
    }
    Ok(())
}

/// The earliest end anyone signed: the layer's own, the line's, its parts'.
/// None where nobody states one, and for a composition also where a part
/// states none or could not be read.
fn end(realms: &Map<String, Value>, realm: &str, tag: &str) -> R<Option<String>> {
    let realm = &realms[realm];
    let layer = &realm["layers"][tag];
    let line = &realm["status"][&line_of(tag, layer)?];
    let stated = [layer["support_until"].as_str(), line["support_until"].as_str()];
    let mut ends: Vec<String> =
        stated.into_iter().flatten().filter(|e| !e.is_empty()).min().map(String::from).into_iter().collect();
    for i in layer["includes"].as_array().unwrap() {
        if i["resolved"] != json!(true) {
            return Ok(None);
        }
        match end(realms, as_str(&i["realm"], "realm")?, as_str(&i["layer"], "layer")?)? {
            Some(e) => ends.push(e),
            None => return Ok(None),
        }
    }
    Ok(ends.into_iter().min())
}

fn add_supported_until(realms: &mut Map<String, Value>) -> R<()> {
    let snapshot = realms.clone();
    for (name, realm) in realms.iter_mut() {
        for (tag, layer) in realm["layers"].as_object_mut().unwrap().iter_mut() {
            layer.as_object_mut().unwrap().insert("supported_until".into(), json!(end(&snapshot, name, tag)?));
        }
    }
    Ok(())
}

/// Days since 1970-01-01 for a strict YYYY-MM-DD date (date.fromisoformat).
fn iso_days(s: &str) -> R<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(crash(format!("Invalid isoformat string: {s:?}")));
    }
    let num = |r: std::ops::Range<usize>| -> R<i64> {
        let p = &s[r];
        if !p.bytes().all(|c| c.is_ascii_digit()) {
            return Err(crash(format!("Invalid isoformat string: {s:?}")));
        }
        Ok(p.parse().unwrap())
    };
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let mdays = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if y < 1 || !(1..=12).contains(&m) || d < 1 || d > mdays[(m - 1) as usize] {
        return Err(crash(format!("Invalid isoformat string: {s:?}")));
    }
    // days_from_civil (Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Ok(era * 146097 + doe - 719468)
}

fn show(v: &Value) -> &str {
    v.as_str().unwrap_or("?")
}

fn sorted_layer_tags(realm: &Value) -> R<Vec<String>> {
    let keys: Vec<String> = realm["layers"].as_object().unwrap().keys().cloned().collect();
    sorted_by_key(&keys, sort_key)
}

/// Resolve a composition's includes, and derive the horizon it does not
/// state (the minimum over the closure). varve#226.
fn resolve_compositions(realms: &mut Map<String, Value>) -> R<()> {
    let snapshot = realms.clone();
    for (_, realm) in realms.iter_mut() {
        let tags: Vec<String> = realm["layers"].as_object().unwrap().keys().cloned().collect();
        for tag in tags {
            let layer = realm["layers"][&tag].as_object_mut().unwrap();
            if !truthy(layer.get("includes")) {
                continue;
            }
            let own = layer["support_until"].clone();
            let mut windows: Vec<String> = Vec::new();
            if truthy(Some(&own)) {
                windows.push(as_str(&own, "support_until")?.to_string());
            }
            let (mut tools, mut unverified) = (0i64, 0i64);
            let includes = layer.get_mut("includes").unwrap().as_array_mut().unwrap();
            for inc in includes.iter_mut() {
                let inc = inc.as_object_mut().unwrap();
                let src = match (&inc["realm"], &inc["layer"]) {
                    (Value::String(r), Value::String(l)) => snapshot.get(r).and_then(|x| x["layers"].get(l)),
                    _ => None,
                };
                // A part is the layer whose digest the composition names; the
                // name alone says nothing about what is under it now.
                let why = match src {
                    None => Some("missing"),
                    Some(s) if s["manifest_digest"] != inc["digest"] => Some("changed"),
                    Some(_) => None,
                };
                inc.insert("why".into(), json!(why));
                inc.insert("resolved".into(), json!(why.is_none()));
                let (Some(src), None) = (src, why) else {
                    eprintln!("warning: {tag}: its part {} {} is {}", show(&inc["realm"]), show(&inc["layer"]), why.unwrap_or(""));
                    continue;
                };
                let r = inc["realm"].as_str().unwrap().to_string();
                let l = inc["layer"].as_str().unwrap().to_string();
                let n_tools = src["tools"].as_object().map(|m| m.len()).unwrap_or(0) as i64;
                let n_unv = src["tools"]
                    .as_object()
                    .map(|m| m.values().filter(|t| t["proof"] == Value::String("unverified".into())).count())
                    .unwrap_or(0) as i64;
                inc.insert("support_until".into(), src["support_until"].clone());
                inc.insert("tools".into(), json!(n_tools));
                inc.insert("unverified".into(), json!(n_unv));
                inc.insert("issued".into(), src["issued"].clone());
                let st = &src["status"];
                inc.insert(
                    "status".into(),
                    json!({"state": st["state"], "count": st["count"], "worst": st["worst"],
                           "withdrawn": st["withdrawn"], "yanked": st["yanked"]}),
                );
                let newest = snapshot[&r]["order"][0].as_str().unwrap().to_string();
                inc.insert("newest_in_realm".into(), Value::String(newest.clone()));
                let order = sorted_layer_tags(&snapshot[&r])?;
                let pos = |t: &str| order.iter().position(|x| x == t).unwrap() as i64;
                inc.insert("behind".into(), json!(pos(&newest) - pos(&l)));
                tools += n_tools;
                unverified += n_unv;
                if truthy(Some(&src["support_until"])) {
                    windows.push(as_str(&src["support_until"], "support_until")?.to_string());
                }
            }
            // A composition's own document can list nothing while a layer inside
            // it has problems, so the page needs both.
            let parts_clear = includes.iter().all(|i| {
                i["resolved"] == json!(true) && i["status"]["state"] == "none_listed" && i["status"]["withdrawn"] == json!(false)
            });
            let any = |why: &str| includes.iter().any(|i| i["why"] == why);
            let part = if any("changed") { Some("part_changed") } else { any("missing").then_some("part_missing") };
            let min = windows.iter().min().cloned();
            let constrained: Vec<Value> = match &min {
                Some(m) => includes
                    .iter()
                    .filter(|i| i.get("support_until") == Some(&Value::String(m.clone())))
                    .map(|i| {
                        Ok(Value::String(format!(
                            "{} {}",
                            as_str(&i["realm"], "realm")?,
                            as_str(&i["layer"], "layer")?
                        )))
                    })
                    .collect::<R<Vec<_>>>()?,
                None => vec![],
            };
            let overstated = match (&min, truthy(Some(&own))) {
                (Some(m), true) => iso_days(as_str(&own, "support_until")?)? - iso_days(m)?,
                _ => 0,
            };
            let mut eff = Map::new();
            eff.insert("support_until".into(), min.map(Value::String).unwrap_or(Value::Null));
            eff.insert("constrained_by".into(), Value::Array(constrained));
            eff.insert("overstated_days".into(), json!(overstated));
            eff.insert("tools".into(), json!(tools));
            eff.insert("unverified".into(), json!(unverified));
            if let Some(part) = part.filter(|_| layer["status"]["state"] != "problems") {
                layer["status"]["state"] = json!(part);
            }
            layer["status"]["parts_clear"] = json!(parts_clear);
            layer.insert("effective".into(), Value::Object(eff));
        }
    }
    Ok(())
}

fn repo_root() -> PathBuf {
    match std::env::var("PULSEENGINE_LAYERS_ROOT") {
        Ok(r) if !r.is_empty() => PathBuf::from(r),
        // tools/fetch-layers/Cargo.toml: the repository root is two up.
        _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    }
}

fn now_utc() -> String {
    if let Ok(n) = std::env::var("PULSEENGINE_LAYERS_NOW") {
        if !n.is_empty() {
            return n;
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // civil_from_days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn run() -> R<i32> {
    let out = repo_root().join("static").join("layers.json");
    let reg = Registry::new();
    let mut realms = Map::new();
    for (realm, repo) in REALMS {
        let fetched = fetch_realm(&reg, repo).and_then(|(mut r, docs)| {
            add_diffs(&mut r)?;
            add_status(&mut r, &docs)?;
            Ok(r)
        });
        match fetched {
            Ok(r) => {
                let order = r["order"].as_array().unwrap();
                let newest = order.first().and_then(|v| v.as_str()).unwrap_or("-");
                let docs = r["status"].as_object().unwrap();
                let problems: usize = docs.values().map(|d| d["problems"].as_array().unwrap().len()).sum();
                println!(
                    "  {realm:<18} {:>3} layers  newest {newest}  {} status documents, {problems} known problems",
                    order.len(),
                    docs.len()
                );
                realms.insert(realm.to_string(), Value::Object(r));
            }
            Err(Fail::Fetch(e)) => {
                // A registry hiccup must not fail the deploy. The committed
                // snapshot stays in place and the page reports how old it is
                // (pulseengine.eu#201: a stale panel that says so).
                eprintln!("warning: cannot read ghcr.io ({e}); keeping layers.json as committed");
                return Ok(if out.is_file() { 0 } else { 2 });
            }
            Err(e) => return Err(e),
        }
    }

    let empty: Vec<&String> = realms
        .iter()
        .filter(|(_, v)| v["order"].as_array().unwrap().is_empty())
        .map(|(k, _)| k)
        .collect();
    if !empty.is_empty() {
        eprintln!("error: realms answered but hold no layer: {empty:?}");
        return Ok(1);
    }

    resolve_compositions(&mut realms)?;
    add_tools_concerned(&mut realms)?;
    add_supported_until(&mut realms)?;
    let total: usize = realms.values().map(|v| v["order"].as_array().unwrap().len()).sum();
    let n = realms.len();
    let mut doc = Map::new();
    doc.insert("generated_utc".into(), Value::String(now_utc()));
    doc.insert("realms".into(), Value::Object(realms));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| crash(format!("{}: {e}", parent.display())))?;
    }
    std::fs::write(&out, pyjson::dumps(&Value::Object(doc))).map_err(|e| crash(format!("{}: {e}", out.display())))?;
    println!("{total} layers across {n} realms -> static/layers.json");
    Ok(0)
}

fn main() {
    let code = match run() {
        Ok(c) => c,
        Err(Fail::Crash(e)) | Err(Fail::Fetch(e)) => {
            eprintln!("error: {e}");
            1
        }
    };
    use std::io::Write;
    let _ = std::io::stdout().flush();
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_header_forms() {
        assert_eq!(
            next_link(r#"</v2/pulseengine/layers/tags/list?last=2026.11.39&n=0>; rel="next""#).as_deref(),
            Some("/v2/pulseengine/layers/tags/list?last=2026.11.39&n=0")
        );
        assert_eq!(next_link("<a>;rel=next").as_deref(), Some("a"));
        assert_eq!(next_link(r#"<a>; rel="prev", <b>; rel="next""#).as_deref(), Some("b"));
        assert_eq!(next_link("<>; rel=next"), None);
        assert_eq!(next_link(""), None);
    }

    #[test]
    fn urljoin_forms() {
        let b = "https://ghcr.io/v2/pulseengine/layers/tags/list";
        assert_eq!(urljoin(b, "/v2/x?last=1"), "https://ghcr.io/v2/x?last=1");
        assert_eq!(urljoin(b, "https://h/y"), "https://h/y");
        assert_eq!(urljoin(b, "?last=1"), "https://ghcr.io/v2/pulseengine/layers/tags/list?last=1");
        assert_eq!(urljoin(b, "list2"), "https://ghcr.io/v2/pulseengine/layers/tags/list2");
    }

    #[test]
    fn layer_tag_pattern() {
        assert!(is_layer_tag("2026.11.39"));
        assert!(!is_layer_tag("line-index-2026.12"));
        assert!(!is_layer_tag("realm-bootstrap"));
        assert!(!is_layer_tag("2026.1.3"));
        assert_eq!(status_tag_line("line-status-2026.12"), Some("2026.12"));
        assert_eq!(status_tag_line("line-index-2026.12"), None);
        assert_eq!(status_tag_line("line-status-2026.12.1"), None);
    }

    #[test]
    fn links_only_https() {
        let t = "kiln 0.9.1 (2026.12.0): https://a.b/x-1. http://c.d javascript:alert(1) \"https://a.b/x-1\", https://";
        assert_eq!(https_links(t), ["https://a.b/x-1"]);
    }

    #[test]
    fn iso_days_matches_known_dates() {
        assert_eq!(iso_days("1970-01-01").unwrap(), 0);
        assert_eq!(iso_days("2026-12-28").unwrap() - iso_days("2026-10-30").unwrap(), 59);
        assert!(iso_days("2026-02-30").is_err());
    }
}
