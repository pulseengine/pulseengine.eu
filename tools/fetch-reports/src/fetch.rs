//! Downloads the report archives named in `reports.toml` from GitHub releases
//! into `static/reports/`, and reads the release lists the pages need.

use crate::pages::{Fetched, PageConfig, ReleaseFile, ReleaseFiles, ReleaseInfo, Releases, Wanted};
use flate2::read::GzDecoder;
use glob_match::glob_match;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tar::Archive;

// ── Manifest types ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct Manifest {
    projects: HashMap<String, ProjectConfig>,
}

#[derive(Debug, Deserialize)]
struct ProjectConfig {
    repo: String,
    asset_pattern: String,
    exclude: Vec<String>,
    /// Report kind: "compliance" (rivet HTML bundle, the default) or "mcdc"
    /// (witness MC/DC evidence bundle). Controls the extract subdirectory and
    /// the entry-point HTML file the website links to.
    #[serde(default = "default_kind")]
    kind: String,
    /// The file a reader lands on, inside a version's directory. Default: the
    /// kind's own (see `kind_layout`).
    #[serde(default)]
    entry: Option<String>,
}

impl ProjectConfig {
    fn entry(&self) -> String {
        self.entry.clone().unwrap_or_else(|| {
            let (subdir, entry) = kind_layout(&self.kind);
            format!("{subdir}/{entry}")
        })
    }
}

fn default_kind() -> String {
    "compliance".to_string()
}

/// Map a report kind to its (extract subdirectory, entry-point HTML filename).
fn kind_layout(kind: &str) -> (&'static str, &'static str) {
    match kind {
        // The witness evidence bundle nests its viewer under verdict-evidence/.
        "mcdc" => ("mcdc", "verdict-evidence/suite-index.html"),
        _ => ("compliance", "index.html"),
    }
}

// ── GitHub API types ────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
    /// Not public yet. GitHub lists drafts to a token that may write to the
    /// repository.
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// Asset size in bytes (from the GitHub API). Used to skip pathologically
    /// large report bundles that would bloat `site.tar.gz` until the deploy hangs.
    #[serde(default)]
    size: u64,
}

/// A compliance/MC-DC report is HTML + YAML + a few SVGs — single-digit MB in a
/// healthy release (witness ships 169 of them for ~52 MB total). A multi-hundred-MB
/// asset is a packaging bug (e.g. `target/` bundled in); fetching it balloons
/// `static/reports/` until the scp deploy stalls. Skip anything over this cap.
const MAX_REPORT_BYTES: u64 = 50 * 1024 * 1024;

// ── Resolved version ────────────────────────────────────────────────────

#[derive(Debug)]
struct ResolvedVersion {
    version: Version,
    _tag: String,
    download_url: String,
}

// ── index.json types ────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
struct IndexJson {
    projects: HashMap<String, ProjectIndex>,
}

#[derive(Debug, Serialize)]
struct ProjectIndex {
    /// "compliance" or "mcdc" — lets the reports page group the two kinds.
    kind: String,
    latest: String,
    /// All versions, sorted descending by semver.
    versions: Vec<String>,
    /// Latest patch per minor version (e.g., 0.1.2, 0.2.5, 0.3.0, 1.0.0).
    /// Used by the reports page to show a compact version list.
    display_versions: Vec<String>,
}

// ── Helpers ─────────────────────────────────────────────────────────────

/// Strip the leading `v` (or `V`) from a tag name if present.
fn strip_v_prefix(tag: &str) -> &str {
    tag.strip_prefix('v')
        .or_else(|| tag.strip_prefix('V'))
        .unwrap_or(tag)
}

/// Build the expected asset filename by substituting placeholders.
fn expected_asset_name(pattern: &str, project_name: &str, version_str: &str) -> String {
    pattern
        .replace("{name}", project_name)
        .replace("{version}", version_str)
}

/// Capitalize the first letter of a string.
fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().to_string() + chars.as_str(),
    }
}

/// Parse the `Link` header to find the URL for `rel="next"`.
fn parse_link_next(link_header: &str) -> Option<String> {
    for part in link_header.split(',') {
        let part = part.trim();
        // Each part looks like: <https://...>; rel="next"
        if part.contains("rel=\"next\"")
            && let (Some(start), Some(end)) = (part.find('<'), part.find('>'))
        {
            return Some(part[start + 1..end].to_string());
        }
    }
    None
}

/// Recursively copy a directory tree of regular files and folders.
fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path)?;
        } else {
            return Err(io::Error::other(format!(
                "{} is not a file or folder",
                src_path.display()
            )));
        }
    }
    Ok(())
}

/// Remove a directory if it exists (ignoring "not found" errors).
fn remove_dir_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

// ── GitHub API ──────────────────────────────────────────────────────────

/// The releases of a repository, and whether the list is complete. A page that
/// failed leaves a list nobody may conclude an absence from.
fn fetch_releases(agent: &ureq::Agent, repo: &str, token: &Option<String>) -> (Vec<Release>, bool) {
    let mut all_releases: Vec<Release> = Vec::new();
    let mut url = format!("https://api.github.com/repos/{repo}/releases?per_page=100");

    loop {
        let mut req = agent.get(&url).header("User-Agent", "fetch-reports/0.1.0");

        if let Some(tok) = token {
            req = req.header("Authorization", &format!("Bearer {tok}"));
        }

        let response = match req.call() {
            Ok(resp) => resp,
            Err(e) => {
                eprintln!("  Warning: GitHub API request failed for {repo}: {e}");
                return (all_releases, false);
            }
        };

        // Grab the Link header before consuming the body.
        let link_header = response
            .headers()
            .get("link")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let mut response = response; // rebind for body_mut
        let body_str = match response.body_mut().read_to_string() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("  Warning: failed to read response body for {repo}: {e}");
                return (all_releases, false);
            }
        };
        let page = match public_releases(&body_str) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("  Warning: failed to parse releases JSON for {repo}: {e}");
                return (all_releases, false);
            }
        };

        all_releases.extend(page);

        // Follow pagination via Link header.
        match link_header.and_then(|h| parse_link_next(&h)) {
            Some(next_url) => url = next_url,
            None => break,
        }
    }

    (all_releases, true)
}

/// One page of GitHub's list, without the drafts.
fn public_releases(body: &str) -> serde_json::Result<Vec<Release>> {
    let all: Vec<Release> = serde_json::from_str(body)?;
    Ok(all.into_iter().filter(|r| !r.draft).collect())
}

fn release_info(list: &[Release]) -> Vec<ReleaseInfo> {
    list.iter()
        .map(|r| ReleaseInfo {
            tag: r.tag_name.clone(),
            prerelease: r.prerelease,
            published: r.published_at.clone(),
            files: r.assets.iter().map(|a| a.name.clone()).collect(),
        })
        .collect()
}

/// Release lists of the repositories in the layers and in `[[product]]` that
/// are not report projects. Only the lists are read, no file is downloaded.
fn other_repos(root: &Path, config: &PageConfig) -> Vec<String> {
    let layers: serde_json::Value = fs::read_to_string(root.join("static/layers.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut out: Vec<String> = config.products.iter().map(|p| p.repo.clone()).collect();
    let in_realm = &layers["realms"][crate::pages::REALM]["layers"];
    for layer in in_realm.as_object().into_iter().flat_map(|l| l.values()) {
        for t in layer["tools"]
            .as_object()
            .into_iter()
            .flat_map(|t| t.values())
        {
            out.extend(t["repo"].as_str().map(String::from));
        }
    }
    out.retain(|r| {
        r.split('/').count() == 2
            && r.chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
    });
    out.sort();
    out.dedup();
    out
}

// ── Filtering ───────────────────────────────────────────────────────────

fn filter_releases(
    releases: Vec<Release>,
    project_name: &str,
    config: &ProjectConfig,
) -> Vec<ResolvedVersion> {
    let mut resolved: Vec<ResolvedVersion> = Vec::new();

    for release in releases {
        // Skip tags matching any exclude pattern.
        let excluded = config
            .exclude
            .iter()
            .any(|pat| glob_match(pat, &release.tag_name));
        if excluded {
            continue;
        }

        let version_str = strip_v_prefix(&release.tag_name);
        let version = match Version::parse(version_str) {
            Ok(v) => v,
            Err(_) => continue, // skip non-semver tags
        };

        let expected = expected_asset_name(&config.asset_pattern, project_name, version_str);

        // Find the matching asset.
        let asset = release.assets.iter().find(|a| a.name == expected);
        let asset = match asset {
            Some(a) => a,
            None => continue,
        };

        // Skip pathologically large report assets — a packaging bug (e.g. rivet
        // v0.4.x/v0.7–0.9 shipped ~800 MB bundles) that would bloat site.tar.gz
        // until the deploy scp hangs. Warn loudly rather than silently ship it.
        if asset.size > MAX_REPORT_BYTES {
            eprintln!(
                "[{project_name}] {}: SKIPPING oversized report ({} MB > {} MB cap) — likely a packaging bug in the report producer",
                release.tag_name,
                asset.size / (1024 * 1024),
                MAX_REPORT_BYTES / (1024 * 1024),
            );
            continue;
        }

        resolved.push(ResolvedVersion {
            version,
            _tag: release.tag_name.clone(),
            download_url: asset.browser_download_url.clone(),
        });
    }

    // Sort descending by semver.
    resolved.sort_by(|a, b| b.version.cmp(&a.version));
    resolved
}

// ── Tarball safety ──────────────────────────────────────────────────────

/// Accepts an archive of regular files and folders with relative paths, and
/// nothing else. The error names the entry.
fn validate_tarball(path: &Path) -> Result<(), String> {
    let file = fs::File::open(path).map_err(|e| format!("failed to open tarball: {e}"))?;
    let mut archive = Archive::new(GzDecoder::new(file));

    for entry in archive
        .entries()
        .map_err(|e| format!("failed to read tarball entries: {e}"))?
    {
        let entry = entry.map_err(|e| format!("failed to read tarball entry: {e}"))?;
        let entry_path = entry
            .path()
            .map_err(|e| format!("invalid path in tarball: {e}"))?;
        let name = entry_path.to_string_lossy();

        let kind = entry.header().entry_type();
        // Metadata for the entry after it, not an entry of its own.
        let metadata = kind.is_pax_global_extensions()
            || kind.is_pax_local_extensions()
            || kind.is_gnu_longname()
            || kind.is_gnu_longlink();
        if !(kind.is_file() || kind.is_dir() || metadata) {
            let what = if kind.is_symlink() || kind.is_hard_link() {
                "a link"
            } else {
                "not a file or folder"
            };
            return Err(format!("entry {name:?} in the tarball is {what}"));
        }
        if !entry_path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
        {
            return Err(format!("entry {name:?} in the tarball is not inside it"));
        }
    }

    Ok(())
}

// ── Download & extract ──────────────────────────────────────────────────

fn download_and_extract(
    agent: &ureq::Agent,
    token: &Option<String>,
    url: &str,
    dest_dir: &Path,
    subdir: &str,
) -> Result<(), String> {
    // Download to a temporary file.
    let tmp_path = dest_dir.join("_download.tar.gz");
    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("failed to create directory {}: {e}", dest_dir.display()))?;

    let mut req = agent.get(url).header("User-Agent", "fetch-reports/0.1.0");
    if let Some(tok) = token {
        req = req.header("Authorization", &format!("Bearer {tok}"));
    }

    let mut response = req.call().map_err(|e| format!("download failed: {e}"))?;

    {
        let mut file =
            fs::File::create(&tmp_path).map_err(|e| format!("failed to create temp file: {e}"))?;
        let mut reader = response.body_mut().as_reader();
        io::copy(&mut reader, &mut file).map_err(|e| format!("failed to write download: {e}"))?;
    }

    // Validate tarball safety.
    validate_tarball(&tmp_path)?;

    // Extract into the kind's subdirectory (the tarballs have flat files).
    let out_dir = dest_dir.join(subdir);
    fs::create_dir_all(&out_dir).map_err(|e| format!("failed to create {subdir} dir: {e}"))?;
    let file = fs::File::open(&tmp_path)
        .map_err(|e| format!("failed to open tarball for extraction: {e}"))?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    archive
        .unpack(&out_dir)
        .map_err(|e| format!("failed to extract tarball: {e}"))?;

    // Clean up temp file.
    let _ = fs::remove_file(&tmp_path);

    Ok(())
}

// ── single files on a release ───────────────────────────────────────────

/// The text of the named files in an archive that `validate_tarball` accepts.
/// Nothing is unpacked to disk. Names are without a leading `./`.
pub fn read_members(path: &Path, names: &[&str]) -> Result<BTreeMap<String, String>, String> {
    validate_tarball(path)?;
    let file = fs::File::open(path).map_err(|e| format!("failed to open tarball: {e}"))?;
    let mut archive = Archive::new(GzDecoder::new(file));
    let mut out = BTreeMap::new();
    for entry in archive
        .entries()
        .map_err(|e| format!("failed to read tarball entries: {e}"))?
    {
        let mut entry = entry.map_err(|e| format!("failed to read tarball entry: {e}"))?;
        let name = entry
            .path()
            .map_err(|e| format!("invalid path in tarball: {e}"))?
            .to_string_lossy()
            .trim_start_matches("./")
            .to_string();
        if !entry.header().entry_type().is_file() || !names.contains(&name.as_str()) {
            continue;
        }
        if entry.size() > MAX_REPORT_BYTES {
            return Err(format!("{name} in it is too large"));
        }
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .map_err(|_| format!("{name} in it is not text"))?;
        if out.insert(name.clone(), text).is_some() {
            return Err(format!("{name} is in it twice"));
        }
    }
    Ok(out)
}

/// The checksum a list in the form of `sha256sum` gives for `file`. Two
/// different ones are an error.
fn listed_sum(sums: &str, file: &str) -> Result<Option<String>, String> {
    let mut found: Option<String> = None;
    for line in sums.lines() {
        let Some((sum, name)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let name = name.trim().trim_start_matches('*').trim_start_matches("./");
        if name != file {
            continue;
        }
        let sum = sum.to_ascii_lowercase();
        if found.as_ref().is_some_and(|f| *f != sum) {
            return Err("the release gives two checksums for it".into());
        }
        found = Some(sum);
    }
    Ok(found)
}

/// Whether a list of the release names the file; an error if the bytes are not
/// the named ones. A file that no list names is accepted, and the page says so.
fn check_sum(bytes: &[u8], file: &str, lists: &[String]) -> Result<bool, String> {
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut listed = false;
    for list in lists {
        if let Some(sum) = listed_sum(list, file)? {
            if sum != actual {
                return Err("its checksum is not the one the release gives".into());
            }
            listed = true;
        }
    }
    Ok(listed)
}

/// At most `MAX_REPORT_BYTES` of `from`; more is an error.
fn read_limited(from: impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    from.take(MAX_REPORT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("the download broke off: {e}"))?;
    if bytes.len() as u64 > MAX_REPORT_BYTES {
        return Err("it is too large".into());
    }
    Ok(bytes)
}

/// The HTML of a public page.
pub fn page(url: &str) -> Result<String, String> {
    let mut response = ureq::get(url)
        .header("User-Agent", "fetch-reports/0.1.0")
        .call()
        .map_err(|e| format!("the download failed: {e}"))?;
    let bytes = read_limited(response.body_mut().as_reader())?;
    String::from_utf8(bytes).map_err(|_| "it is not text".into())
}

/// Downloads the files the pages want into `tools/fetch-reports/files/`, which
/// is not published, and checks them against the release's checksums.
pub fn release_files(root: &Path, wanted: &[Wanted]) -> ReleaseFiles {
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .http_status_as_error(true)
            .build(),
    );
    let get = |url: &str, accept: &str, token: Option<&String>| -> Result<Vec<u8>, String> {
        let mut req = agent
            .get(url)
            .header("User-Agent", "fetch-reports/0.1.0")
            .header("Accept", accept);
        if let Some(t) = token {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
        let mut response = req
            .call()
            .map_err(|e| format!("the download failed: {e}"))?;
        read_limited(response.body_mut().as_reader())
    };
    let token = std::env::var("GITHUB_TOKEN").ok();
    // All files of one release: its checksums are fetched once.
    let release = |files: &[Wanted]| -> Vec<Result<ReleaseFile, String>> {
        let w = &files[0];
        let all = |why: &str| files.iter().map(|_| Err(why.to_string())).collect();
        if !w.repo.starts_with("pulseengine/") {
            return all("it is not on one of our releases");
        }
        let at = format!("https://github.com/{}/releases/download/{}", w.repo, w.tag);
        let mut lists = Vec::new();
        for name in &w.sums {
            let list = get(&format!("{at}/{name}"), "*/*", None);
            let Some(list) = list.ok().and_then(|b| String::from_utf8(b).ok()) else {
                return all("the release's checksums could not be read");
            };
            lists.push(list);
        }
        let commit = files.iter().any(|f| f.needs_commit).then(|| {
            get(
                &format!("https://api.github.com/repos/{}/commits/{}", w.repo, w.tag),
                "application/vnd.github.sha",
                token.as_ref(),
            )
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit()))
        });
        let commit = commit.flatten();
        let dir = root
            .join("tools/fetch-reports/files")
            .join(&w.repo)
            .join(&w.tag);
        let one = |file: &str| -> Result<ReleaseFile, String> {
            fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let path = dir.join(file);
            // A copy of an earlier run is used only if it still passes.
            let kept = fs::read(&path)
                .ok()
                .and_then(|b| check_sum(&b, file, &lists).ok());
            let listed = match kept {
                Some(listed) => listed,
                None => {
                    let bytes = get(&format!("{at}/{file}"), "*/*", None)?;
                    let listed = check_sum(&bytes, file, &lists)?;
                    fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                    listed
                }
            };
            Ok(ReleaseFile {
                path,
                listed,
                commit: commit.clone(),
            })
        };
        files.iter().map(|f| one(&f.file)).collect()
    };
    // Several hundred small files: a few releases at a time.
    let releases: Vec<&[Wanted]> = wanted
        .chunk_by(|a, b| a.repo == b.repo && a.tag == b.tag)
        .collect();
    let next = AtomicUsize::new(0);
    let out = Mutex::new(ReleaseFiles::new());
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                while let Some(files) = releases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    for (w, got) in files.iter().zip(release(files)) {
                        match &got {
                            Ok(_) => println!("[{} {}] {}: read", w.repo, w.tag, w.file),
                            Err(e) => eprintln!("[{} {}] {}: {e}", w.repo, w.tag, w.file),
                        }
                        let key = (w.repo.clone(), w.tag.clone(), w.file.clone());
                        out.lock().unwrap().insert(key, got);
                    }
                }
            });
        }
    });
    out.into_inner().unwrap()
}

// ── config.js generation ────────────────────────────────────────────────

fn write_config_js(
    project_name: &str,
    all_versions: &[&Version],
    version_dir: &Path,
) -> io::Result<()> {
    let config_path = version_dir.join("compliance").join("config.js");

    let pretty_name = capitalize_first(project_name);
    let version_label = format!(
        "v{version_dir}",
        version_dir = version_dir.file_name().unwrap().to_string_lossy()
    );

    // Build the versions array entries.
    let mut version_entries = String::new();
    for (i, v) in all_versions.iter().enumerate() {
        let comma = if i + 1 < all_versions.len() + 1 {
            ","
        } else {
            ""
        }; // +1 for latest
        version_entries.push_str(&format!(
            "    {{ label: \"v{v}\", path: \"../../{v}/compliance/\" }}{comma}\n"
        ));
    }
    // Add "latest" entry (always last, no trailing comma).
    // Paths go up twice: out of compliance/, out of <version>/, into <target>/.
    version_entries.push_str("    { label: \"latest\", path: \"../../latest/compliance/\" }\n");

    let content = format!(
        "var RIVET_EXPORT = {{\n  \
         homepage: \"https://pulseengine.eu/projects/\",\n  \
         projectName: \"{pretty_name}\",\n  \
         versionLabel: \"{version_label}\",\n  \
         versions: [\n{version_entries}  ]\n\
         }};\n"
    );

    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&config_path, content)?;
    Ok(())
}

// ── main ────────────────────────────────────────────────────────────────

/// Downloads everything and writes `static/reports/index.json`. `None` when
/// there is no `reports.toml` to work from.
pub fn run(root: &Path) -> Option<(PageConfig, Vec<Fetched>, Releases)> {
    let manifest_path = root.join("reports.toml");

    // Graceful exit if manifest doesn't exist.
    if !manifest_path.exists() {
        println!("reports.toml not found — nothing to fetch.");
        return None;
    }

    let content = match fs::read_to_string(&manifest_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Warning: failed to read {}: {e}", manifest_path.display());
            return None;
        }
    };

    let parsed = toml::from_str::<Manifest>(&content)
        .and_then(|m| toml::from_str::<PageConfig>(&content).map(|p| (m, p)));
    let (manifest, page_config) = match parsed {
        Ok(m) => m,
        Err(e) => {
            eprintln!("Error: failed to parse reports.toml: {e}");
            std::process::exit(1);
        }
    };

    let token = std::env::var("GITHUB_TOKEN").ok();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .http_status_as_error(true)
            .build(),
    );

    let reports_dir = root.join("static").join("reports");
    fs::create_dir_all(&reports_dir).expect("failed to create static/reports/");

    let mut all_releases = Releases::new();
    let mut fetched: Vec<Fetched> = Vec::new();

    // Collect results for index.json.
    let mut index = IndexJson {
        projects: HashMap::new(),
    };

    // Sort project names for deterministic output.
    let mut project_names: Vec<&String> = manifest.projects.keys().collect();
    project_names.sort();

    for project_name in project_names {
        let config = &manifest.projects[project_name];
        println!("[{project_name}] Fetching releases...");

        let (releases, complete) = fetch_releases(&agent, &config.repo, &token);
        if complete {
            all_releases.insert(config.repo.clone(), release_info(&releases));
        }
        println!("[{project_name}] Found {} release(s)", releases.len());

        let resolved = filter_releases(releases, project_name, config);
        if resolved.is_empty() {
            println!("[{project_name}] No matching compliance report assets found.");
            continue;
        }

        println!(
            "[{project_name}] {} version(s) with matching assets",
            resolved.len()
        );

        let (subdir, _) = kind_layout(&config.kind);
        let entry = config.entry();
        let project_dir = reports_dir.join(project_name);
        let mut successful_versions: Vec<Version> = Vec::new();
        let mut unreadable: Vec<Version> = Vec::new();

        for rv in &resolved {
            let version_str = rv.version.to_string();
            let version_dir = project_dir.join(&version_str);
            let entry_html = version_dir.join(&entry);

            if entry_html.exists() {
                println!("[{project_name}] v{version_str}: cached, skipping");
                successful_versions.push(rv.version.clone());
                continue;
            }

            println!("[{project_name}] v{version_str}: downloading...");
            match download_and_extract(&agent, &token, &rv.download_url, &version_dir, subdir) {
                Ok(()) => {
                    println!("[{project_name}] v{version_str}: extracted");
                    successful_versions.push(rv.version.clone());
                }
                Err(e) => {
                    eprintln!("[{project_name}] v{version_str}: failed — {e}");
                    unreadable.push(rv.version.clone());
                    // Clean up partial extraction.
                    let _ = remove_dir_if_exists(&version_dir);
                }
            }
        }

        fetched.push(Fetched {
            name: project_name.clone(),
            repo: config.repo.clone(),
            mcdc: config.kind == "mcdc",
            entry,
            versions: successful_versions.clone(),
            unreadable,
        });

        if successful_versions.is_empty() {
            continue;
        }

        // Versions are already sorted descending from filter_releases.
        let version_refs: Vec<&Version> = successful_versions.iter().collect();
        let is_compliance = config.kind == "compliance";

        // config.js (the rivet HTML report's version switcher) is compliance-
        // specific; the witness MC/DC bundle ships its own self-contained viewer.
        if is_compliance {
            for v in &successful_versions {
                let version_dir = project_dir.join(v.to_string());
                if let Err(e) = write_config_js(project_name, &version_refs, &version_dir) {
                    eprintln!("[{project_name}] Warning: failed to write config.js for v{v}: {e}");
                }
            }
        }

        // Copy latest version to {project}/latest/.
        let latest_version = &successful_versions[0]; // highest semver (sorted desc)
        let latest_src = project_dir.join(latest_version.to_string()).join(subdir);
        let latest_dst = project_dir.join("latest").join(subdir);

        // Remove existing latest directory.
        let _ = remove_dir_if_exists(&project_dir.join("latest"));

        if latest_src.exists() {
            if let Err(e) = copy_dir_recursive(&latest_src, &latest_dst) {
                eprintln!("[{project_name}] Warning: failed to copy latest: {e}");
                let _ = remove_dir_if_exists(&project_dir.join("latest"));
            } else {
                if is_compliance {
                    // Also write config.js for the latest directory.
                    let latest_dir = project_dir.join("latest");
                    if let Err(e) = write_config_js(project_name, &version_refs, &latest_dir) {
                        eprintln!(
                            "[{project_name}] Warning: failed to write config.js for latest: {e}"
                        );
                    }
                }
                println!("[{project_name}] latest -> v{latest_version}");
            }
        }

        // Compute display versions: latest patch per minor version.
        // Versions are already sorted descending, so first seen per (major, minor) wins.
        let display_versions = {
            let mut seen: Vec<(u64, u64)> = Vec::new();
            let mut display: Vec<String> = Vec::new();
            for v in &successful_versions {
                let key = (v.major, v.minor);
                if !seen.contains(&key) {
                    seen.push(key);
                    display.push(v.to_string());
                }
            }
            display
        };

        // Record in index.
        index.projects.insert(
            project_name.clone(),
            ProjectIndex {
                kind: config.kind.clone(),
                latest: latest_version.to_string(),
                versions: successful_versions.iter().map(|v| v.to_string()).collect(),
                display_versions,
            },
        );
    }

    // Write index.json.
    let index_path = reports_dir.join("index.json");
    let index_json = serde_json::to_string_pretty(&index).expect("failed to serialize index.json");
    fs::write(&index_path, index_json + "\n").expect("failed to write index.json");
    println!("Wrote {}", index_path.display());

    for repo in other_repos(root, &page_config) {
        if all_releases.contains_key(&repo) {
            continue;
        }
        println!("[{repo}] Reading the release list...");
        if let (list, true) = fetch_releases(&agent, &repo, &token) {
            all_releases.insert(repo, release_info(&list));
        }
    }
    Some((page_config, fetched, all_releases))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_release_is_never_used() {
        let list = public_releases(
            r#"[{"tag_name": "v2.0.0", "draft": true, "assets": []},
                {"tag_name": "v1.0.0", "draft": false, "assets": []}]"#,
        )
        .unwrap();
        let tags: Vec<&str> = list.iter().map(|r| r.tag_name.as_str()).collect();
        assert_eq!(tags, ["v1.0.0"]);
        assert!(public_releases("{").is_err());
    }

    use std::path::PathBuf;
    use tar::EntryType;

    fn folder(name: &str) -> PathBuf {
        // Unit tests have no CARGO_TARGET_TMPDIR; the test binary's own folder
        // is inside the target directory too.
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap().join("fetch-tests").join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An archive with a plain file, a folder, and one entry as given.
    fn archive(test: &str, kind: EntryType, name: &str, link: &str) -> PathBuf {
        let file = folder(test).join("a.tar.gz");
        let gz = flate2::write::GzEncoder::new(
            fs::File::create(&file).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gz);
        for (kind, name, link) in [
            (EntryType::Directory, "sub/", ""),
            (EntryType::Regular, "sub/index.html", ""),
            (kind, name, link),
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(kind);
            h.set_mode(0o755);
            h.set_size(0);
            // Written as bytes: `set_path` would not take every name.
            let raw = h.as_old_mut();
            raw.name[..name.len()].copy_from_slice(name.as_bytes());
            raw.linkname[..link.len()].copy_from_slice(link.as_bytes());
            h.set_cksum();
            tar.append(&h, io::empty()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        file
    }

    #[test]
    fn files_and_folders_are_accepted() {
        let a = archive("plain", EntryType::Regular, "b.txt", "");
        assert_eq!(validate_tarball(&a), Ok(()));
        let a = archive("pax", EntryType::XGlobalHeader, "pax_global_header", "");
        assert_eq!(validate_tarball(&a), Ok(()));
    }

    #[test]
    fn symlink_to_an_absolute_path_is_refused() {
        let a = archive("sym-abs", EntryType::Symlink, "link", "/etc/hosts");
        assert!(validate_tarball(&a).unwrap_err().contains("link"));
    }

    #[test]
    fn symlink_upwards_is_refused() {
        let a = archive("sym-up", EntryType::Symlink, "link", "../../x");
        assert!(validate_tarball(&a).unwrap_err().contains("link"));
    }

    #[test]
    fn hard_link_is_refused() {
        let a = archive("hard", EntryType::Link, "link", "sub/index.html");
        assert!(validate_tarball(&a).unwrap_err().contains("link"));
    }

    #[test]
    fn other_kinds_of_entry_are_refused() {
        for (n, kind) in [EntryType::Fifo, EntryType::Char, EntryType::Block]
            .into_iter()
            .enumerate()
        {
            let a = archive(&format!("kind-{n}"), kind, "thing", "");
            assert!(validate_tarball(&a).unwrap_err().contains("thing"));
        }
    }

    #[test]
    fn absolute_and_upward_paths_are_refused() {
        let a = archive("abs", EntryType::Regular, "/x.html", "");
        assert!(validate_tarball(&a).unwrap_err().contains("/x.html"));
        let a = archive("up", EntryType::Regular, "sub/../../x.html", "");
        assert!(validate_tarball(&a).unwrap_err().contains("x.html"));
    }

    #[cfg(unix)]
    #[test]
    fn copying_refuses_links() {
        let dir = folder("copy");
        fs::create_dir_all(dir.join("from")).unwrap();
        fs::write(dir.join("outside.txt"), "x").unwrap();
        std::os::unix::fs::symlink(dir.join("outside.txt"), dir.join("from/a.txt")).unwrap();
        assert!(copy_dir_recursive(&dir.join("from"), &dir.join("to")).is_err());
        assert!(!dir.join("to/a.txt").exists());
    }

    #[test]
    fn a_checksum_that_differs_is_refused() {
        // sha256 of "abc"
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let other = "0".repeat(64);
        let check = |lists: &[String]| check_sum(b"abc", "a.json", lists);
        for line in [
            format!("{sum}  ./a.json\n"),
            format!("{sum} *a.json"),
            format!("{other}  ./xa.json\n{}  a.json", sum.to_uppercase()),
        ] {
            assert_eq!(check(std::slice::from_ref(&line)), Ok(true));
            // One list that names it is enough.
            assert_eq!(check(&[line, String::new()]), Ok(true));
        }
        // No list names it: accepted, but known as not listed.
        assert_eq!(check(&[format!("{other}  ./other.json\n")]), Ok(false));
        assert_eq!(check(&[]), Ok(false));
        assert!(check(&[format!("{other}  ./a.json")]).is_err());
        // Every list counts, and one list must not say two things.
        assert!(check(&[format!("{sum}  a.json"), format!("{other}  a.json")]).is_err());
        assert!(check(&[format!("{sum}  a.json\n{other}  a.json")]).is_err());
        assert!(check(&[format!("{other}  a.json\n{sum}  a.json")]).is_err());
    }

    #[test]
    fn a_file_over_the_limit_is_refused() {
        assert!(read_limited(io::repeat(0).take(MAX_REPORT_BYTES + 1)).is_err());
        assert_eq!(read_limited(&b"abc"[..]).unwrap(), b"abc");
    }

    #[test]
    fn members_come_only_from_an_accepted_archive() {
        let a = archive("member", EntryType::Regular, "b.txt", "");
        let got = read_members(&a, &["b.txt", "sub/index.html", "none"]).unwrap();
        assert_eq!(got.keys().collect::<Vec<_>>(), ["b.txt", "sub/index.html"]);
        let a = archive("member-link", EntryType::Symlink, "b.txt", "/etc/hosts");
        assert!(read_members(&a, &["sub/index.html"]).is_err());
        let a = archive("member-twice", EntryType::Regular, "sub/index.html", "");
        assert!(read_members(&a, &["sub/index.html"]).is_err());
    }
}
