//! incident-ledger: see `incident-ledger --help` and scripts/incident-ledger.py.

use std::io::Write;

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (out, err, code) = match incident_ledger::cli::run(&argv) {
        Ok(o) => (o.stdout, o.stderr, o.code),
        // Where incident-ledger.py dies with a traceback: nothing more on
        // stdout, exit 1.
        Err(crash) => (String::new(), format!("incident-ledger: internal error: {}\n", crash.0), 1),
    };
    let _ = std::io::stderr().lock().write_all(err.as_bytes());
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(out.as_bytes());
    let _ = so.flush();
    std::process::exit(code);
}
