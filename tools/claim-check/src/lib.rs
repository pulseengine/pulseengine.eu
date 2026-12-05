//! claim-check: gate a repo's documentation claims against live evidence.
//!
//! A port of the pulseengine-claude plugin's claim-check.py
//! (skills/claim-verification) with the same CLI, output text and exit codes
//! (0 all claims hold, 1 one or more drifted). claims.yaml is read with rivet's
//! own parser, rivet-yaml; patterns are Python `re` patterns run on
//! fancy-regex through a translation (src/pyre.rs); globs follow Python's
//! glob.glob(recursive=True) (src/pyglob.rs). The Python script is the
//! equivalence oracle (tests/equivalence.rs) until the owner retires it.

pub mod check;
pub mod cli;
pub mod pyglob;
pub mod pypath;
pub mod pyre;
pub mod pyval;
pub mod selftest;
