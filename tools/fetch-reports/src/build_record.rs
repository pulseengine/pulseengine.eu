//! What a release says about how it was built: `build-env.txt` (one
//! `name: value` per line) and the parts lists (SBOM, CycloneDX JSON).
//!
//! Only tool names with versions, the operating system, the processor type and
//! the number of outside packages leave this module. The files also hold
//! machine names and paths of the build machine; those are never handed on.

use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

pub const BUILD_FILE: &str = "build-env.txt";

pub fn is_parts_list(file: &str) -> bool {
    file.ends_with(".cdx.json") && !file.contains(".vex.") || file == "sbom.json"
}

#[derive(Debug, Default, Clone, Serialize, PartialEq)]
pub struct BuildTools {
    pub tools: Vec<BuildTool>,
    pub os: Option<&'static str>,
    pub processor: Option<&'static str>,
    /// Lines that are not in a form this site knows.
    pub unread: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BuildTool {
    pub name: String,
    /// `None`: the file names the tool, but not its version.
    pub version: Option<String>,
}

/// Tools that are named even when their line holds no version.
const TOOLS: [&str; 4] = ["rustc", "cargo", "cosign", "rivet"];
/// What the file says about the release itself. `tag` is checked.
const ABOUT_THE_RELEASE: [&str; 3] = ["commit", "workflow", "workflow_ref"];

pub fn build_tools(path: &Path, tag: &str) -> Result<BuildTools, String> {
    let text = std::fs::read_to_string(path).map_err(|_| "it is not text")?;
    let mut b = BuildTools::default();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            b.unread += 1;
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if name == "tag" {
            if value != tag {
                return Err("it does not name this version".into());
            }
        } else if name == "runner" {
            (b.os, b.processor) = machine(value);
        } else if TOOLS.contains(&name) {
            b.tools.push(BuildTool {
                name: name.into(),
                version: version(name, value),
            });
        } else if let (true, Some(v)) = (is_name(name), version(name, value)) {
            b.tools.push(BuildTool {
                name: name.into(),
                version: Some(v),
            });
        } else if !ABOUT_THE_RELEASE.contains(&name) {
            b.unread += 1;
        }
    }
    if b == BuildTools::default() {
        return Err("it is empty".into());
    }
    Ok(b)
}

/// Operating system and processor type, from a fixed list of words. Whatever
/// else the line says is dropped.
fn machine(value: &str) -> (Option<&'static str>, Option<&'static str>) {
    let words: Vec<&str> = value
        .split(|c: char| c.is_whitespace() || "()".contains(c))
        .collect();
    let os = match words[0] {
        "Linux" => Some("Linux"),
        "Darwin" | "macOS" => Some("macOS"),
        "Windows" | "Windows_NT" => Some("Windows"),
        _ => None,
    };
    let processor = words.iter().find_map(|w| match *w {
        "x86_64" | "X64" => Some("x86_64"),
        "aarch64" | "arm64" | "ARM64" => Some("aarch64"),
        _ => None,
    });
    (os, processor)
}

fn is_name(s: &str) -> bool {
    s.len() <= 30
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
}

/// The version in `1.2.3`, `v1.2.3`, `name 1.2.3`, each with or without a
/// remark after it that starts with a bracket, and `GitVersion: v1.2.3`.
fn version(name: &str, value: &str) -> Option<String> {
    let value = ["GitVersion:", name]
        .iter()
        .find_map(|p| value.strip_prefix(p))
        .unwrap_or(value)
        .trim_start();
    let (v, rest) = value.split_once(' ').unwrap_or((value, ""));
    let v = v.strip_prefix('v').unwrap_or(v);
    let fits = semver::Version::parse(v).is_ok() && v.len() <= 30;
    (fits && (rest.is_empty() || rest.starts_with('('))).then(|| v.to_string())
}

/// How many different packages from outside the project's own source folders
/// a CycloneDX parts list names.
pub fn outside_packages(path: &Path) -> Result<u64, String> {
    let text = std::fs::read_to_string(path).map_err(|_| "it is not text")?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "it is not complete JSON")?;
    if v["bomFormat"] != "CycloneDX" {
        return Err("its format is not known to this site".into());
    }
    let parts = v["components"].as_array().ok_or("it holds no list")?;
    let mut outside = BTreeSet::new();
    for p in parts {
        let address = p["purl"].as_str().filter(|a| a.starts_with("pkg:"));
        let (Some(address), None) = (address, p.get("components")) else {
            return Err("it holds an entry this site can't read".into());
        };
        // The project's own packages lie in a folder beside the built one.
        if !address.contains("download_url=file:") {
            outside.insert(address);
        }
    }
    Ok(outside.len() as u64)
}
