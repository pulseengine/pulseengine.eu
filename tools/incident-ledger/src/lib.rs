//! incident-ledger: escape and catch rates per 100 merges, org-wide. A port
//! of scripts/incident-ledger.py with the same CLI, output text and exit
//! codes. This is port 1 of N, the offline half: the rate math, commit
//! classification, git log parsing, merge units, the revert / hotfix-ref /
//! merge-guard signals, the ledger file and its closure rule, summarise,
//! render_md and the trend file. The GitHub half (run, publish) is port 2.
//!
//! The Python script is the equivalence oracle (tests/equivalence.rs) until
//! the Rust tool has produced one correct month.

pub mod classify;
pub mod cli;
pub mod json;
pub mod ledger;
pub mod pyval;
pub mod report;
pub mod selftest;
pub mod text;
pub mod units;
