//! claim-check: see lib.rs and the claim-verification SKILL.md.

use std::io::Write;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let o = claim_check::cli::run(&argv);
    {
        let mut so = std::io::stdout().lock();
        let _ = so.write_all(o.stdout.as_bytes());
        let _ = so.flush();
    }
    if !o.stderr.is_empty() {
        let _ = std::io::stderr().write_all(o.stderr.as_bytes());
    }
    // process::exit, never an ExitCode return, so the code survives a WASI build.
    std::process::exit(o.code);
}
