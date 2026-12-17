//! Every implemented check. Each one lives in its own file and is registered in [`registry`].
//!
//! To add a check (ADR-0020): write the rule in the docs, add the catalogue entry, implement
//! [`Check`] here, and add a failing and a passing example (`bad_example` / `good_example` tests
//! or `tools/checks/fixtures/<ID>/`).

mod a11y_report;
mod api_spec;
mod arch_ai_tools;
pub(crate) mod arch_api_freeze;
mod arch_api_lint;
mod arch_api_out;
mod arch_authz_only;
pub(crate) mod arch_db_parity;
mod arch_deps;
mod arch_errors;
mod arch_events;
mod arch_http_edge;
mod arch_lean;
mod arch_lock_order;
mod arch_map_sync;
mod arch_no_counters;
mod arch_no_unsafe;
mod arch_perms;
mod arch_person_ref;
mod arch_pure;
pub(crate) mod arch_settings;
mod arch_sql_edge;
mod arch_versioned;
mod arch_wasm;
mod arch_web_api;
mod arch_web_features;
mod arch_web_keys;
mod arch_web_roles;
mod build_location;
mod data_logs;
mod data_marks;
pub(crate) mod data_migrations;
pub(crate) mod dep_licenses;
pub(crate) mod dep_register;
mod dep_sbom;
mod dev_ports;
mod doc_adr_enforced;
mod doc_generated;
mod doc_proven_by;
mod exemptions;
mod fmt_css;
mod fmt_md;
mod fmt_rust;
mod fmt_toml;
mod fmt_ts;
pub(crate) mod git_commit_msg;
pub(crate) mod git_files;
mod git_linear;
mod lint_api_types;
mod lint_css;
mod lint_dry;
mod lint_file_size;
mod lint_html;
mod lint_links;
mod lint_paths;
mod lint_rust;
mod lint_spell;
mod lint_ts;
mod lint_types;
mod meta_catalog;
mod meta_coverage;
mod meta_fixtures;
mod meta_new_module;
mod meta_rule_trace;
mod meta_speed;
pub(crate) mod meta_suppress;
pub(crate) mod meta_wiring;
mod node_tool;
mod perf_bench;
mod perf_bundle;
mod perf_n1;
mod plan_trace;
mod required_tests;
mod sec_advisories;
pub(crate) mod sec_build_paths;
mod sec_cookies;
mod sec_headers;
mod sec_matrix;
mod sec_matrix_assistant;
mod sec_matrix_documents;
mod sec_matrix_map;
mod sec_matrix_tools;
mod sec_patterns;
pub(crate) mod sec_private;
mod sec_richtext;
mod sec_secrets;
mod sty_bold;
mod sty_contrast;
mod sty_parts;
mod sty_tokens;
mod test_a11y;
mod test_concurrent;
mod test_connections;
mod test_edit_locks;
mod test_issue_ids;
mod test_prompt_injection;
mod test_runner_patterns;
pub(crate) mod test_sample_data;
mod test_search_roundtrip;
mod test_upgrade;
mod test_uploads;
pub(crate) mod test_visual;
mod test_workflows;
mod test_working_time;
mod theme_only;
mod txt_catalog;
mod txt_dates;
mod txt_literal;
mod txt_terms;
mod unpushed;
mod web_source;

use anyhow::Context as _;

use crate::catalog::{CATALOG_PATH, Catalog, Entry};
use crate::repo::Repo;
use crate::source::{self, Kind, Source, read_sources};

/// One problem a check found.
pub(crate) struct Finding {
    /// Where the problem is (a file, `file:line`, or a catalogue ID), if it has a place.
    pub(crate) location: Option<String>,
    /// What is wrong and how to fix it, in plain words.
    pub(crate) message: String,
}

impl Finding {
    pub(crate) fn at(location: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            location: Some(location.into()),
            message: message.into(),
        }
    }

    pub(crate) fn general(message: impl Into<String>) -> Self {
        Self {
            location: None,
            message: message.into(),
        }
    }
}

/// What a check can see while it runs.
pub(crate) struct Context<'a> {
    pub(crate) repo: &'a Repo,
    pub(crate) catalog: &'a Catalog,
    /// The files that triggered this run, or `None` when the whole repository is checked.
    pub(crate) files: Option<&'a [String]>,
}

impl Context<'_> {
    /// The existing files among the triggering ones that this check cares about, or `None` when
    /// the whole repository is checked.
    pub(crate) fn files_for(&self, id: &str) -> anyhow::Result<Option<Vec<String>>> {
        let (Some(files), Some(entry)) = (self.files, self.catalog.get(id)) else {
            return Ok(None);
        };
        let mut wanted = entry.matching(files)?;
        wanted.retain(|file| self.repo.path(file).is_file());
        Ok(Some(wanted))
    }

    /// The same, as if the whole repository were checked: for the checks that one changed file can
    /// break in another.
    pub(crate) fn everything(&self) -> Self {
        Self {
            repo: self.repo,
            catalog: self.catalog,
            files: None,
        }
    }

    /// The catalogue entry of the check that is running.
    fn entry(&self, id: &str) -> anyhow::Result<&Entry> {
        self.catalog
            .get(id)
            .with_context(|| format!("{id} is not in {CATALOG_PATH}"))
    }

    /// The files a tool runs on: what the check's `files` globs cover among the triggering files,
    /// or among all files when the whole repository is checked.
    pub(crate) fn selected(&self, id: &str) -> anyhow::Result<Vec<String>> {
        source::selected(self.repo, self.entry(id)?, self.files)
    }

    /// The code of `kind` that the check's `files` globs cover, always from the whole repository.
    pub(crate) fn sources(&self, id: &str, kind: Kind) -> anyhow::Result<Vec<Source>> {
        read_sources(self.repo, Some(self.entry(id)?), kind)
    }
}

/// A check from the catalogue. An empty list of findings means it passed.
/// One check of the catalogue. Checks run side by side (`runner::run_entries`), so a check keeps
/// its own work folder and takes a lock around anything it shares with another check.
pub(crate) trait Check: Send + Sync {
    fn id(&self) -> &'static str;
    fn run(&self, context: &Context<'_>) -> anyhow::Result<Vec<Finding>>;
}

/// Every implemented check, in catalogue order.
pub(crate) fn registry() -> Vec<Box<dyn Check>> {
    let mut checks = up_to_the_themes();
    checks.extend(the_tests_and_after());
    checks
}

/// The checks of the catalogue up to those of the theme.
fn up_to_the_themes() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(meta_catalog::MetaCatalog),
        Box::new(build_location::BuildLocation),
        Box::new(fmt_rust::FmtRust),
        Box::new(fmt_toml::FmtToml),
        Box::new(fmt_md::FmtMd),
        Box::new(lint_rust::LintRust),
        Box::new(lint_spell::LintSpell),
        Box::new(lint_links::LintLinks),
        Box::new(lint_dry::LintDry),
        Box::new(arch_deps::ArchDeps),
        Box::new(arch_no_unsafe::ArchNoUnsafe),
        Box::new(arch_errors::ArchErrors),
        Box::new(arch_settings::ArchSettings),
        Box::new(arch_sql_edge::ArchSqlEdge),
        Box::new(arch_events::ArchEvents),
        Box::new(arch_authz_only::ArchAuthzOnly),
        Box::new(arch_perms::ArchPerms),
        Box::new(arch_api_out::ArchApiOut),
        Box::new(arch_no_counters::ArchNoCounters),
        Box::new(arch_ai_tools::ArchAiTools),
        Box::new(test_prompt_injection::TestPromptInjection),
        Box::new(arch_person_ref::ArchPersonRef),
        Box::new(arch_pure::ArchPure),
        Box::new(arch_wasm::ArchWasm),
        Box::new(arch_http_edge::ArchHttpEdge),
        Box::new(arch_api_freeze::ArchApiFreeze),
        Box::new(arch_api_lint::ArchApiLint),
        Box::new(arch_lean::ArchLean),
        Box::new(arch_lock_order::ArchLockOrder),
        Box::new(arch_versioned::ArchVersioned),
        Box::new(arch_web_api::ArchWebApi),
        Box::new(arch_web_features::ArchWebFeatures),
        Box::new(arch_web_keys::ArchWebKeys),
        Box::new(arch_web_roles::ArchWebRoles),
        Box::new(sty_parts::StyParts),
        Box::new(sty_bold::StyBold),
        Box::new(data_marks::DataMarks),
        Box::new(arch_db_parity::ArchDbParity),
        Box::new(data_migrations::DataMigrations),
        Box::new(sec_secrets::SecSecrets),
        Box::new(sec_private::SecPrivate),
        Box::new(sec_build_paths::SecBuildPaths),
        Box::new(sec_headers::SecHeaders),
        Box::new(sec_matrix::SecMatrix),
        Box::new(sec_patterns::SecPatterns),
        Box::new(sec_richtext::SecRichtext),
        Box::new(sec_advisories::SecAdvisories),
        Box::new(sec_cookies::SecCookies),
        Box::new(data_logs::DataLogs),
        Box::new(dep_register::DepRegister),
        Box::new(dep_licenses::DepLicenses),
        Box::new(dep_sbom::DepSbom),
        Box::new(git_files::GitFiles),
        Box::new(git_commit_msg::GitCommitMsg),
        Box::new(git_linear::GitLinear),
        Box::new(fmt_ts::FmtTs),
        Box::new(fmt_css::FmtCss),
        Box::new(lint_ts::LintTs),
        Box::new(lint_file_size::LintFileSize),
        Box::new(lint_paths::LintPaths),
        Box::new(lint_types::LintTypes),
        Box::new(lint_api_types::LintApiTypes),
        Box::new(lint_css::LintCss),
        Box::new(lint_html::LintHtml),
        Box::new(dev_ports::DevPorts),
        Box::new(sty_contrast::StyContrast),
        Box::new(sty_tokens::StyTokens),
        Box::new(theme_only::ThemeOnly),
    ]
}

/// The checks of the catalogue from the tests on.
fn the_tests_and_after() -> Vec<Box<dyn Check>> {
    vec![
        Box::new(test_a11y::TestA11y),
        Box::new(test_concurrent::TestConcurrent),
        Box::new(test_connections::TestConnections),
        Box::new(test_runner_patterns::TestRunnerPatterns),
        Box::new(test_edit_locks::TestEditLocks),
        Box::new(test_issue_ids::TestIssueIds),
        Box::new(test_search_roundtrip::TestSearchRoundtrip),
        Box::new(test_sample_data::TestSampleData),
        Box::new(test_upgrade::TestUpgrade),
        Box::new(test_uploads::TestUploads),
        Box::new(test_visual::TestVisual),
        Box::new(test_working_time::TestWorkingTime),
        Box::new(perf_n1::PerfN1),
        Box::new(test_workflows::TestWorkflows),
        Box::new(txt_catalog::TxtCatalog),
        Box::new(txt_dates::TxtDates),
        Box::new(txt_literal::TxtLiteral),
        Box::new(txt_terms::TxtTerms),
        Box::new(doc_generated::DocGenerated),
        Box::new(doc_adr_enforced::DocAdrEnforced),
        Box::new(doc_proven_by::DocProvenBy),
        Box::new(plan_trace::PlanTrace),
        Box::new(arch_map_sync::ArchMapSync),
        Box::new(perf_bundle::PerfBundle),
        Box::new(perf_bench::PerfBench),
        Box::new(meta_fixtures::MetaFixtures),
        Box::new(meta_coverage::MetaCoverage),
        Box::new(meta_new_module::MetaNewModule),
        Box::new(meta_rule_trace::MetaRuleTrace),
        Box::new(meta_wiring::MetaWiring),
        Box::new(meta_suppress::MetaSuppress),
        Box::new(meta_speed::MetaSpeed),
    ]
}
