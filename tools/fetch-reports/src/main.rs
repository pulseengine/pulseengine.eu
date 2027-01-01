use fetch_reports::{fetch, pages};
use std::path::PathBuf;

fn main() {
    // `check-faults`: does every release page linked in data/known-faults.toml
    // still say so? By hand, not in the deploy.
    let mut args = std::env::args_os().skip(1).peekable();
    let check = args.next_if(|a| a == "check-faults").is_some();
    // The Cargo manifest lives at tools/fetch-reports/Cargo.toml, so the site
    // is two directories up. Another copy of the site can be named instead.
    let root = match args.next() {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")),
    };
    if check {
        match pages::check_faults(&root, &fetch::page) {
            Ok(n) => println!("{n} linked pages checked, every phrase still stands there"),
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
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
