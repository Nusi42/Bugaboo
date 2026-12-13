//! The words that the developer tools, the tests and `xtask` share, each written once: which
//! databases Bugaboo runs on and the variables that tell the test harness what to do
//! ([`database`]), and the schema of `tools/dev/sample.json`, which says where the sample
//! organization is made and what its files, groups, projects and roles are called ([`sample`]), and
//! what the tests of sign-in share ([`accounts`]).
//!
//! The crate does no work and no input or output, so `bb-testing`, `bb-sample` and `xtask` can
//! import it without pulling in the store or the use cases (coding-standards §1, one definition).

#![forbid(unsafe_code)]

pub mod accounts;
pub mod database;
pub mod sample;
mod sample_ai;
mod sample_documents;
mod sample_issues;
mod sample_large;
mod sample_privacy;
mod sample_time;
mod sample_timeline;
mod sample_views;
mod sample_work;

pub use sample_large::{LargeAgents, LargeDocuments, LargePlan, LargeReleases};
pub use sample_work::WorkCounts;
