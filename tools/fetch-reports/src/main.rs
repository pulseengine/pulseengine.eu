use fetch_reports::{fetch, pages};
use std::path::PathBuf;

fn main() {
    // The Cargo manifest lives at tools/fetch-reports/Cargo.toml, so the site
    // is two directories up. Another copy of the site can be named instead.
    let root = match std::env::args_os().nth(1) {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")),
    };
    let Some((config, fetched, releases)) = fetch::run(&root) else {
        return;
    };
    let files = pages::wanted(&root, &config, &releases).map(|w| fetch::release_files(&root, &w));
    match files.and_then(|files| pages::build(&root, &config, &fetched, &releases, &files)) {
        Ok(n) => println!("Wrote the overview and {n} report pages"),
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}
