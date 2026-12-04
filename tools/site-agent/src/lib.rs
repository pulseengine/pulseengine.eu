//! The agent-readable surface of pulseengine.eu, built after `zola build`:
//! a markdown twin of every page, /llms.txt and /llms-full.txt, JSON indexes
//! under /api/, and `validate`, which fails the build when any of it is
//! incomplete, broken, or carries a deny-listed string.

pub mod api;
pub mod cli;
pub mod convert;
pub mod html;
pub mod llms;
pub mod model;
pub mod selftest;
pub mod twin;
pub mod validate;
