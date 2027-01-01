//! `index`: JSON indexes under /api/. pages.json (every page and section),
//! posts.json (the blog posts) and index.json (the indexes and data files the site
//! publishes, with a JSON-Schema-style shape). Data the site already ships is
//! linked from index.json, never copied.

use crate::model::{body_from, BodyFrom, Content, Doc, Kind};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn entry(content: &Content, d: &Doc) -> Value {
    let site = &content.site;
    json!({
        "url": d.url(site),
        "twin_url": d.twin_url(site),
        "kind": match d.kind { Kind::Page => "page", Kind::Section => "section" },
        "title": d.title,
        "description": d.description,
        "date": d.date,
        "section": d.parent.as_ref().map(|p| format!("{}{}", site.base_url, p)),
        "tags": d.tags,
        "twin_body": match body_from(&d.template) {
            Some(BodyFrom::Rendered) => "rendered",
            _ => "source",
        },
    })
}

fn entry_shape() -> Value {
    json!({
        "type": "object",
        "properties": {
            "url": {"type": "string", "format": "uri", "description": "canonical URL of the HTML page"},
            "twin_url": {"type": "string", "format": "uri", "description": "the page's markdown twin: url + index.md"},
            "kind": {"enum": ["page", "section"]},
            "title": {"type": "string"},
            "description": {"type": "string"},
            "date": {"type": ["string", "null"], "description": "publication date, YYYY-MM-DD, when the page has one"},
            "section": {"type": ["string", "null"], "format": "uri", "description": "URL of the section the page belongs to; null for the home page"},
            "tags": {"type": "array", "items": {"type": "string"}},
            "twin_body": {"enum": ["source", "rendered"], "description": "source: the twin is the page's markdown; rendered: the page is drawn from data, so the twin is its rendered text"}
        },
        "required": ["url", "twin_url", "kind", "title", "description", "date", "section", "tags", "twin_body"]
    })
}

fn list_shape(key: &str) -> Value {
    json!({
        "type": "object",
        "properties": {
            "count": {"type": "integer"},
            key: {"type": "array", "items": entry_shape()}
        },
        "required": ["count", key]
    })
}

/// A shallow shape of a JSON value, read from the file itself (two levels).
pub fn inferred_shape(v: &Value, depth: usize) -> Value {
    match v {
        Value::Null => json!({"type": "null"}),
        Value::Bool(_) => json!({"type": "boolean"}),
        Value::Number(n) if n.is_i64() || n.is_u64() => json!({"type": "integer"}),
        Value::Number(_) => json!({"type": "number"}),
        Value::String(_) => json!({"type": "string"}),
        Value::Array(a) => match (a.first(), depth) {
            (Some(first), d) if d > 0 => {
                json!({"type": "array", "items": inferred_shape(first, d - 1)})
            }
            _ => json!({"type": "array"}),
        },
        Value::Object(o) => {
            if depth == 0 {
                return json!({"type": "object"});
            }
            let mut props = serde_json::Map::new();
            for (k, val) in o {
                props.insert(k.clone(), inferred_shape(val, depth - 1));
            }
            json!({"type": "object", "properties": props})
        }
    }
}

/// Shipped data files linked from index.json, when present: (path, what).
const SHIPPED: &[(&str, &str)] = &[
    (
        "learn/learn.json",
        "the learning path for agents: each exercise with its prerequisites, pinned command, expected line and verification rule; rendered from /learn/",
    ),
    (
        "layers.json",
        "varve layer metadata, fetched from the registry at deploy; rendered at /layers/",
    ),
    (
        "reports/index.json",
        "index of versioned verification reports, fetched at deploy; listed at /reports/",
    ),
    (
        "reports/overview.json",
        "what the published reports say per tool version, by varve layer; rendered at /reports/",
    ),
];

/// Writes every `data-agent-file` block (html::agent_files) next to its page,
/// pretty-printed, after checking it parses. Runs before the index, so the
/// index lists what it wrote.
pub fn write_agent_files(site_dir: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    crate::validate::walk(site_dir, &mut files);
    let mut written = Vec::new();
    for f in files
        .iter()
        .filter(|f| f.extension().and_then(|e| e.to_str()) == Some("html"))
    {
        let Ok(page) = fs::read_to_string(f) else {
            continue;
        };
        for (name, block) in crate::html::agent_files(&page) {
            let fr = crate::validate::rel(site_dir, f);
            if !crate::html::agent_file_name_ok(&name) {
                return Err(format!(
                    "{}: data-agent-file {:?} is not a plain .json file name",
                    fr, name
                ));
            }
            let v: Value = serde_json::from_str(&block).map_err(|e| {
                format!("{}: agent data block {} does not parse: {}", fr, name, e)
            })?;
            let out = f.with_file_name(&name);
            let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
            fs::write(&out, text).map_err(|e| format!("{}: {}", out.display(), e))?;
            written.push(crate::validate::rel(site_dir, &out));
        }
    }
    Ok(written)
}

pub fn write(content: &Content, site_dir: &Path) -> Result<Vec<String>, String> {
    let site = &content.site;
    let dir = site_dir.join("api");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;

    let pages: Vec<Value> = content.docs.iter().map(|d| entry(content, d)).collect();
    let mut posts: Vec<&Doc> = content
        .docs
        .iter()
        .filter(|d| d.kind == Kind::Page && d.area() == "blog")
        .collect();
    posts.sort_by(|a, b| b.date.cmp(&a.date).then(a.title.cmp(&b.title)));
    let posts: Vec<Value> = posts.iter().map(|d| entry(content, d)).collect();

    let mut shipped = Vec::new();
    for (p, what) in SHIPPED {
        let f = site_dir.join(p);
        if !f.is_file() {
            continue;
        }
        let text = fs::read_to_string(&f).map_err(|e| format!("{}: {}", f.display(), e))?;
        let v: Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {}", f.display(), e))?;
        shipped.push(json!({
            "url": format!("{}/{}", site.base_url, p),
            "description": what,
            "shape": inferred_shape(&v, 2),
            "shape_source": "inferred from the file at build time, two levels deep",
        }));
    }

    let index = json!({
        "site": site.title,
        "base_url": format!("{}/", site.base_url),
        "description": site.description,
        "markdown": {
            "llms_txt": format!("{}/llms.txt", site.base_url),
            "llms_full_txt": format!("{}/llms-full.txt", site.base_url),
            "llms_ctx_txt": format!("{}/llms-ctx.txt", site.base_url),
            "llms_ctx_full_txt": format!("{}/llms-ctx-full.txt", site.base_url),
            "twin_pattern": "<page URL>index.md",
            "twin_count": content.docs.len(),
        },
        "files": [
            {
                "url": format!("{}/api/index.json", site.base_url),
                "description": "this file: the JSON indexes and data files of the site, with their shapes",
                "shape": {"type": "object", "properties": {
                    "site": {"type": "string"}, "base_url": {"type": "string"}, "description": {"type": "string"},
                    "markdown": {"type": "object"}, "files": {"type": "array"}, "data": {"type": "array"}, "feeds": {"type": "array"}
                }}
            },
            {
                "url": format!("{}/api/pages.json", site.base_url),
                "description": "every page and section written in markdown (tag listings are not included), sorted by URL",
                "shape": list_shape("pages")
            },
            {
                "url": format!("{}/api/posts.json", site.base_url),
                "description": "the blog posts, newest first",
                "shape": list_shape("posts")
            }
        ],
        "data": shipped,
        "feeds": [
            {"url": format!("{}/atom.xml", site.base_url), "type": "application/atom+xml", "description": "Atom feed of the blog"},
            {"url": format!("{}/sitemap.xml", site.base_url), "type": "application/xml", "description": "every HTML page"}
        ]
    });

    let files = [
        ("pages.json", json!({"count": pages.len(), "pages": pages})),
        ("posts.json", json!({"count": posts.len(), "posts": posts})),
        ("index.json", index),
    ];
    let mut written = Vec::new();
    for (name, v) in files {
        let p = dir.join(name);
        let text = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
        fs::write(&p, text).map_err(|e| format!("{}: {}", p.display(), e))?;
        written.push(format!("api/{}", name));
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_are_shallow() {
        let v: Value = serde_json::from_str(r#"{"a":1,"b":{"c":[{"d":"x"}]},"e":null}"#).unwrap();
        let s = inferred_shape(&v, 2);
        assert_eq!(s["properties"]["a"]["type"], "integer");
        assert_eq!(s["properties"]["b"]["properties"]["c"]["type"], "array");
        assert!(s["properties"]["b"]["properties"]["c"]
            .get("items")
            .is_none());
        assert_eq!(s["properties"]["e"]["type"], "null");
    }
}
