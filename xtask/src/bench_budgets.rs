//! The budgets of the benchmarks (PERF-01, PERF-BENCH): `tools/checks/perf-bench.toml` is their
//! only home. This file reads it, lists the scenarios of `web/tooling/bench/scenarios.ts` and the
//! lists it spreads (the one place where scenarios are registered), says what is wrong with the two
//! together, writes the TypeScript constant the speed tests and the benchmarks import, and judges a
//! run against the budgets.

use std::collections::BTreeMap;

use std::fmt::Write as _;

use anyhow::Context as _;
use bb_dev_words::database::DatabaseKind;
use serde::Deserialize;

/// Where the budgets are, relative to the repository root.
pub(crate) const BUDGETS_PATH: &str = "tools/checks/perf-bench.toml";
/// Where the scenarios are registered.
pub(crate) const SCENARIOS_PATH: &str = "web/tooling/bench/scenarios.ts";
/// Where the scenarios of the agents are registered; `scenarios.ts` spreads them into its list.
pub(crate) const AGENT_SCENARIOS_PATH: &str = "web/tooling/bench/agent-scenarios.ts";
/// Where the scenarios of the timeline are registered; `scenarios.ts` spreads them into its list.
pub(crate) const TIMELINE_SCENARIOS_PATH: &str = "web/tooling/bench/timeline-scenarios.ts";
/// Where the scenarios of privacy and operations are registered; `scenarios.ts` spreads them in.
pub(crate) const PRIVACY_SCENARIOS_PATH: &str = "web/tooling/bench/privacy-scenarios.ts";
/// Where the scenarios of the totals are registered; `scenarios.ts` spreads them in.
pub(crate) const TOTALS_SCENARIOS_PATH: &str = "web/tooling/bench/totals-scenarios.ts";
/// Where the scenarios of the board, the calendar, the releases and the ready-made boxes are
/// registered; `totals-scenarios.ts` spreads them in.
pub(crate) const VIEWS_SCENARIOS_PATH: &str = "web/tooling/bench/views-scenarios.ts";
/// Every file that registers scenarios: `scenarios.ts` and the lists it spreads.
pub(crate) const REGISTRY_PATHS: [&str; 6] = [
    SCENARIOS_PATH,
    AGENT_SCENARIOS_PATH,
    TIMELINE_SCENARIOS_PATH,
    PRIVACY_SCENARIOS_PATH,
    TOTALS_SCENARIOS_PATH,
    VIEWS_SCENARIOS_PATH,
];
/// The record of `views-scenarios.ts` that names each ready-made box with its budget; each entry
/// is the scenario of that box, its name the prefix followed by the box.
const BOX_BUDGETS_START: &str = "const BOX_BUDGETS = {";
/// The prefix of the name of the scenario of a ready-made box.
const BOX_PREFIX: &str = "dashboard-box-";
/// The TypeScript the budgets are written to.
pub(crate) const OUTPUT: &str = "web/tooling/bench/budgets.generated.ts";

/// The settings file.
#[derive(Debug, Deserialize)]
pub(crate) struct Budgets {
    #[serde(rename = "budgets")]
    limits: BTreeMap<String, Budget>,
    /// Scenarios that are over their budget on one database and are accepted for now: a scenario
    /// has one entry with its `database`, or one table for each database it is over on.
    #[serde(default, rename = "known_gaps")]
    written_gaps: BTreeMap<String, WrittenGaps>,
    /// The same, one entry for each scenario and database (made by [`Budgets::parse`]).
    #[serde(skip)]
    known_gaps: Vec<(String, KnownGap)>,
    /// What a scenario may name instead of a budget while its length is only written down: a new
    /// kind of work whose budget waits for the numbers of a few milestones, each with its reason.
    #[serde(default)]
    written_down: BTreeMap<String, WrittenDown>,
}

/// A name a scenario takes instead of a budget: its length is written down and held to nothing yet.
#[derive(Debug, Deserialize)]
struct WrittenDown {
    reason: String,
}

/// How a scenario writes its known gaps: one for the database it names, or a table for each
/// database (`[known_gaps.name.sqlite]`, `[known_gaps.name.postgres]`).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum WrittenGaps {
    One(KnownGap),
    Each(BTreeMap<String, KnownGap>),
}

/// A scenario over its budget that the maintainer accepted: the one place that says so, with the
/// follow-up that closes it and the reason. The budget itself stays as it is.
#[derive(Debug, Deserialize)]
struct KnownGap {
    /// The database it is for: written in a gap with one entry, the name of the table in a gap
    /// with a table for each database.
    #[serde(default)]
    database: String,
    /// The most the scenario may take at the 95th percentile while it is a known gap; over it the
    /// run fails, so the gap cannot grow unseen.
    p95_ms_at_most: f64,
    follow_up: String,
    reason: String,
}

#[derive(Debug, Deserialize)]
struct Budget {
    p95_ms: f64,
}

/// A scenario as registered: its name and the budget it is held to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scenario {
    pub(crate) name: String,
    pub(crate) budget: String,
}

/// What a scenario took in a run, as the driver writes it.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct Measured {
    pub(crate) budget: String,
    #[serde(default)]
    pub(crate) p50: f64,
    #[serde(default)]
    pub(crate) p95: f64,
    #[serde(default)]
    pub(crate) p99: f64,
    /// How many runs were made, how many of them the server stopped for taking longer than the
    /// limit of a search, and how many were not made after that.
    #[serde(default)]
    pub(crate) made: u32,
    #[serde(default, rename = "tooSlow")]
    pub(crate) too_slow: u32,
    #[serde(default)]
    pub(crate) skipped: u32,
    /// The words of the error that ended the scenario, when a run failed; the driver went on with
    /// the next scenario.
    #[serde(default)]
    pub(crate) failed: Option<String>,
}

impl Measured {
    /// A sentence that says the number is the limit of a search, not a time, when the server stopped
    /// runs; none when it did not.
    pub(crate) fn cut_off(&self) -> Option<String> {
        (self.too_slow > 0).then(|| {
            format!(
                "{} of {} runs were stopped by the limit of a search and {} were not made after that, so the number is that limit, not a time.",
                self.too_slow, self.made, self.skipped
            )
        })
    }
}

impl Budgets {
    /// Reads the settings.
    ///
    /// # Errors
    /// The text is not TOML of this shape.
    pub(crate) fn parse(text: &str) -> anyhow::Result<Self> {
        let mut budgets: Self =
            toml::from_str(text).with_context(|| format!("{BUDGETS_PATH} is not valid"))?;
        for (name, written) in std::mem::take(&mut budgets.written_gaps) {
            match written {
                WrittenGaps::One(gap) => budgets.known_gaps.push((name, gap)),
                WrittenGaps::Each(each) => {
                    for (database, gap) in each {
                        budgets
                            .known_gaps
                            .push((name.clone(), KnownGap { database, ..gap }));
                    }
                }
            }
        }
        Ok(budgets)
    }

    fn gap_of(&self, scenario: &str, database: &str) -> Option<&KnownGap> {
        self.known_gaps
            .iter()
            .find(|(name, gap)| name == scenario && gap.database == database)
            .map(|(_, gap)| gap)
    }

    /// The most a budget allows at the 95th percentile.
    pub(crate) fn p95_ms(&self, name: &str) -> Option<f64> {
        self.limits.get(name).map(|budget| budget.p95_ms)
    }

    /// Whether a scenario that names this has its length written down and no budget yet.
    pub(crate) fn written_down(&self, name: &str) -> bool {
        self.written_down.contains_key(name)
    }
}

/// The scenarios a registry file lists: each is a `name: "…"` followed by its `budget: "…"`.
pub(crate) fn scenarios(source: &str) -> Vec<(Scenario, usize)> {
    let quoted = |line: &str, key: &str| {
        let rest = line
            .trim()
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix('"')?;
        rest.split('"').next().map(str::to_owned)
    };
    let mut found = Vec::new();
    let mut name: Option<(String, usize)> = None;
    let mut in_boxes = false;
    for (at, line) in source.lines().enumerate() {
        if line.trim() == BOX_BUDGETS_START {
            in_boxes = true;
        } else if in_boxes {
            if line.trim_start().starts_with('}') {
                in_boxes = false;
            } else if let Some((which, budget)) = box_entry(line) {
                found.push((
                    Scenario {
                        name: format!("{BOX_PREFIX}{which}"),
                        budget,
                    },
                    at + 1,
                ));
            }
        } else if let Some(each) = quoted(line, "name:") {
            name = Some((each, at + 1));
        } else if let Some(budget) = quoted(line, "budget:")
            && let Some((name, line)) = name.take()
        {
            found.push((Scenario { name, budget }, line));
        }
    }
    found
}

/// One entry `"box": "budget",` of the record of the ready-made boxes.
fn box_entry(line: &str) -> Option<(String, String)> {
    let mut parts = line.split('"');
    let _ = parts.next()?;
    let which = parts.next()?;
    let colon = parts.next()?;
    let budget = parts.next()?;
    (colon.trim() == ":").then(|| (which.to_owned(), budget.to_owned()))
}

/// What is wrong with the budgets and the scenarios, each in a sentence with its place.
pub(crate) fn problems(budgets: &Budgets, listed: &[(Scenario, usize)]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (name, budget) in &budgets.limits {
        if budget.p95_ms.is_nan() || budget.p95_ms <= 0.0 {
            found.push((
                BUDGETS_PATH.to_owned(),
                format!("The budget {name} must be more than 0 milliseconds."),
            ));
        }
    }
    if listed.is_empty() {
        found.push((
            SCENARIOS_PATH.to_owned(),
            "No scenario is registered: each needs a name and a budget.".to_owned(),
        ));
    }
    for (at, (scenario, line)) in listed.iter().enumerate() {
        let place = format!("{SCENARIOS_PATH}:{line}");
        if budgets.p95_ms(&scenario.budget).is_none() && !budgets.written_down(&scenario.budget) {
            found.push((
                place.clone(),
                format!(
                    "The scenario {} has no budget: {} is not in {BUDGETS_PATH}. Every scenario names its budget there.",
                    scenario.name, scenario.budget
                ),
            ));
        }
        if listed[..at]
            .iter()
            .any(|(each, _)| each.name == scenario.name)
        {
            found.push((
                place,
                format!("The scenario {} is registered twice.", scenario.name),
            ));
        }
    }
    for (name, written) in &budgets.written_down {
        if written.reason.trim().is_empty() || budgets.limits.contains_key(name) {
            found.push((
                BUDGETS_PATH.to_owned(),
                format!("The length {name} that is only written down needs a reason and must not be a budget too."),
            ));
        }
    }
    for (name, gap) in &budgets.known_gaps {
        if !DatabaseKind::ALL
            .iter()
            .any(|kind| kind.code() == gap.database)
        {
            found.push((
                BUDGETS_PATH.to_owned(),
                format!(
                    "The known gap {name} names the database {}, which does not exist.",
                    gap.database
                ),
            ));
        }
        if gap.p95_ms_at_most.is_nan() || gap.p95_ms_at_most <= 0.0 {
            found.push((
                BUDGETS_PATH.to_owned(),
                format!("The known gap {name} must allow more than 0 milliseconds."),
            ));
        }
        let budget = listed
            .iter()
            .find(|(each, _)| &each.name == name)
            .and_then(|(each, _)| budgets.p95_ms(&each.budget));
        if budget.is_some_and(|allowed| gap.p95_ms_at_most <= allowed) {
            found.push((
                BUDGETS_PATH.to_owned(),
                format!("The known gap {name} must allow more than the budget of the scenario."),
            ));
        }
        if !listed.iter().any(|(each, _)| &each.name == name) {
            found.push((
                BUDGETS_PATH.to_owned(),
                format!("The known gap {name} is not a registered scenario."),
            ));
        }
    }
    found
}

/// The TypeScript constant of the budgets, already formatted.
pub(crate) fn typescript(budgets: &Budgets) -> String {
    let mut text = String::from(
        "// Generated by `cargo xtask gen bench-budgets`. Do not edit by hand.\n\n\
         /** The most a request may take at the 95th percentile, in milliseconds (tools/checks/perf-bench.toml). */\n\
         export const budgets = {\n",
    );
    for (name, budget) in &budgets.limits {
        let _ = writeln!(text, "  {name}: {{ p95Ms: {} }},", budget.p95_ms);
    }
    text.push_str(
        "} as const;\n\n/** What a scenario names instead of a budget while its length is only written down. */\nexport const writtenDown = [",
    );
    let names: Vec<String> = budgets
        .written_down
        .keys()
        .map(|name| format!("\"{name}\""))
        .collect();
    text.push_str(&names.join(", "));
    text.push_str(
        "] as const;\n\n/** The name of a budget, or of a length that is only written down. */\nexport type BudgetName = keyof typeof budgets | (typeof writtenDown)[number];\n",
    );
    text
}

/// What a run is judged to be: the sentences that fail it, and the known gaps it showed.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Judged {
    pub(crate) failures: Vec<String>,
    pub(crate) known: Vec<String>,
}

/// The scenarios of a run on `database` that are over their budget. A scenario that
/// `known_gaps` names for this database is told as a known gap and fails the run only over the
/// limit of its entry.
pub(crate) fn over(budgets: &Budgets, database: &str, run: &BTreeMap<String, Measured>) -> Judged {
    let mut judged = Judged::default();
    for (name, measured) in run {
        if let Some(failed) = &measured.failed {
            judged.failures.push(format!(
                "The scenario {name} failed after {} counted runs: {failed}",
                measured.made
            ));
            continue;
        }
        if let Some(written) = budgets.written_down.get(&measured.budget) {
            judged.known.push(format!(
                "The scenario {name} took {:.1} ms at the 95th percentile, written down with no budget yet: {}",
                measured.p95, written.reason
            ));
            continue;
        }
        match budgets.p95_ms(&measured.budget) {
            None => judged.failures.push(format!(
                "The scenario {name} has no budget: {} is not in {BUDGETS_PATH}.",
                measured.budget
            )),
            Some(allowed) if measured.p95 > allowed => {
                let mut sentence = format!(
                    "The scenario {name} took {:.1} ms at the 95th percentile, over its budget of {allowed} ms ({}).",
                    measured.p95, measured.budget
                );
                if let Some(cut) = measured.cut_off() {
                    sentence = format!("{sentence} {cut}");
                }
                match budgets.gap_of(name, database) {
                    Some(gap) if measured.p95 <= gap.p95_ms_at_most => judged.known.push(format!(
                        "{sentence} Known gap {}: {}",
                        gap.follow_up, gap.reason
                    )),
                    Some(gap) => judged.failures.push(format!(
                        "{sentence} It is over the {} ms that the known gap {} allows.",
                        gap.p95_ms_at_most, gap.follow_up
                    )),
                    None => judged.failures.push(sentence),
                }
            }
            Some(_) => {
                if let Some(gap) = budgets.gap_of(name, database) {
                    judged.known.push(format!(
                        "The scenario {name} meets its budget again: remove the known gap {} from {BUDGETS_PATH}.",
                        gap.follow_up
                    ));
                }
            }
        }
    }
    judged
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = "[budgets.page]\np95_ms = 100\n[budgets.search]\np95_ms = 300\n";
    const SOURCE: &str = "  {\n    name: \"issue-page\",\n    budget: \"page\",\n  },\n  {\n    name: \"search\",\n    budget: \"search\",\n  },\n";

    fn budgets() -> Budgets {
        Budgets::parse(TOML).unwrap()
    }

    #[test]
    fn the_scenarios_are_read_from_the_registry_with_their_lines() {
        let listed = scenarios(SOURCE);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].0.name, "issue-page");
        assert_eq!(listed[0].0.budget, "page");
        assert_eq!(listed[1].1, 6);
    }

    #[test]
    fn each_entry_of_the_record_of_the_boxes_is_a_scenario() {
        let source = "const BOX_BUDGETS = {
  \"my-timer\": \"page\",
  \"due-soon\": \"search\",
} as const;
";
        let listed = scenarios(source);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].0.name, "dashboard-box-my-timer");
        assert_eq!(listed[0].0.budget, "page");
        assert_eq!(listed[1].0.name, "dashboard-box-due-soon");
        assert_eq!(listed[1].1, 3);
    }

    #[test]
    fn a_good_file_passes() {
        assert!(problems(&budgets(), &scenarios(SOURCE)).is_empty());
    }

    #[test]
    fn a_scenario_without_a_budget_fails() {
        let source = SOURCE.replace("budget: \"search\"", "budget: \"nothing\"");
        let found = problems(&budgets(), &scenarios(&source));
        assert_eq!(found.len(), 1);
        assert!(found[0].1.contains("has no budget"), "{}", found[0].1);
    }

    #[test]
    fn a_budget_of_zero_and_a_twice_registered_scenario_fail() {
        let zero = Budgets::parse(
            "[budgets.page]
p95_ms = 0
[budgets.search]
p95_ms = 1
",
        )
        .unwrap();
        assert_eq!(problems(&zero, &scenarios(SOURCE)).len(), 1);
        let twice = SOURCE.replace("issue-page", "search");
        assert_eq!(problems(&budgets(), &scenarios(&twice)).len(), 1);
    }

    #[test]
    fn perf_bench_a_scenario_that_failed_fails_the_run_and_the_others_are_judged() {
        let run = BTreeMap::from([
            (
                "backup-large".to_owned(),
                Measured {
                    budget: "page".to_owned(),
                    made: 2,
                    failed: Some("no answer within 35 s".to_owned()),
                    ..Measured::default()
                },
            ),
            (
                "issue-page".to_owned(),
                Measured {
                    budget: "page".to_owned(),
                    p95: 12.0,
                    ..Measured::default()
                },
            ),
        ]);
        let found = over(&budgets(), "sqlite", &run);
        assert_eq!(
            found.failures,
            ["The scenario backup-large failed after 2 counted runs: no answer within 35 s"]
        );
        let read: Measured =
            serde_json::from_str(r#"{"budget":"page","made":2,"failed":"no answer"}"#).unwrap();
        assert_eq!(read.failed.as_deref(), Some("no answer"));
    }

    #[test]
    fn a_run_that_the_server_stopped_says_that_the_number_is_the_limit() {
        let run = BTreeMap::from([(
            "project-time-totals".to_owned(),
            Measured {
                budget: "page".to_owned(),
                p95: 2016.2,
                made: 7,
                too_slow: 3,
                skipped: 193,
                ..Measured::default()
            },
        )]);
        let found = over(&budgets(), "sqlite", &run);
        assert_eq!(found.failures.len(), 1);
        assert!(
            found.failures[0].contains(
                "3 of 7 runs were stopped by the limit of a search and 193 were not made"
            ),
            "{found:?}"
        );
    }

    #[test]
    fn a_result_over_a_budget_fails_with_the_scenario_the_number_and_the_budget() {
        let run = BTreeMap::from([
            (
                "issue-page".to_owned(),
                Measured {
                    budget: "page".to_owned(),
                    p50: 0.0,
                    p95: 123.4,
                    p99: 0.0,
                    ..Measured::default()
                },
            ),
            (
                "search".to_owned(),
                Measured {
                    budget: "search".to_owned(),
                    p50: 0.0,
                    p95: 299.0,
                    p99: 0.0,
                    ..Measured::default()
                },
            ),
        ]);
        let found = over(&budgets(), "sqlite", &run);
        assert_eq!(
            found.failures,
            [
                "The scenario issue-page took 123.4 ms at the 95th percentile, over its budget of 100 ms (page)."
            ]
        );
        assert!(found.known.is_empty());
    }

    #[test]
    fn a_scenario_has_a_known_gap_for_each_database_with_its_own_limit() {
        let gaps = Budgets::parse(&format!(
            "{TOML}[known_gaps.search.sqlite]
p95_ms_at_most = 1500
follow_up = \"M6-F186\"
reason = \"slow\"

[known_gaps.search.postgres]
p95_ms_at_most = 600
follow_up = \"M6-F186\"
reason = \"slow\"
"
        ))
        .unwrap();
        let at = |p95: f64| {
            BTreeMap::from([(
                "search".to_owned(),
                Measured {
                    budget: "search".to_owned(),
                    p95,
                    ..Measured::default()
                },
            )])
        };
        // 1,400 ms is a known gap on SQLite and over the limit on PostgreSQL, 500 ms the other way.
        assert!(over(&gaps, "sqlite", &at(1400.0)).failures.is_empty());
        assert_eq!(over(&gaps, "sqlite", &at(1400.0)).known.len(), 1);
        assert_eq!(over(&gaps, "postgres", &at(1400.0)).failures.len(), 1);
        assert!(over(&gaps, "postgres", &at(500.0)).failures.is_empty());
        assert_eq!(over(&gaps, "sqlite", &at(1600.0)).failures.len(), 1);
    }

    #[test]
    fn a_known_gap_is_told_but_fails_only_the_database_it_names() {
        let gap = Budgets::parse(&format!(
            "{TOML}[known_gaps.search]
database = \"sqlite\"
p95_ms_at_most = 700
follow_up = \"M5-F89\"
reason = \"slow\"
"
        ))
        .unwrap();
        let run = BTreeMap::from([(
            "search".to_owned(),
            Measured {
                budget: "search".to_owned(),
                p50: 0.0,
                p95: 560.0,
                p99: 0.0,
                ..Measured::default()
            },
        )]);
        let took = |p95: f64| {
            BTreeMap::from([(
                "search".to_owned(),
                Measured {
                    budget: "search".to_owned(),
                    p50: 0.0,
                    p95,
                    p99: 0.0,
                    ..Measured::default()
                },
            )])
        };
        let past = over(&gap, "sqlite", &took(701.0));
        assert!(past.failures[0].contains("allows"), "{:?}", past.failures);
        let again = over(&gap, "sqlite", &took(250.0));
        assert!(again.failures.is_empty() && again.known[0].contains("meets its budget again"));
        let nowhere = Budgets::parse(&format!(
            "{TOML}[known_gaps.search]
database = \"oracle\"
p95_ms_at_most = 700
follow_up = \"M5-F89\"
reason = \"x\"
"
        ))
        .unwrap();
        assert_eq!(problems(&nowhere, &scenarios(SOURCE)).len(), 1);
        let low = Budgets::parse(&format!(
            "{TOML}[known_gaps.search]
database = \"sqlite\"
p95_ms_at_most = 300
follow_up = \"M5-F89\"
reason = \"x\"
"
        ))
        .unwrap();
        let found = problems(&low, &scenarios(SOURCE));
        assert!(found[0].1.contains("more than the budget"), "{found:?}");
        let on_sqlite = over(&gap, "sqlite", &run);
        assert!(on_sqlite.failures.is_empty());
        assert!(on_sqlite.known[0].contains("Known gap M5-F89: slow"));
        assert_eq!(over(&gap, "postgres", &run).failures.len(), 1);
        assert!(problems(&gap, &scenarios(SOURCE)).is_empty());
        let stray = Budgets::parse(&format!(
            "{TOML}[known_gaps.nothing]
database = \"sqlite\"
p95_ms_at_most = 700
follow_up = \"M5-F89\"
reason = \"x\"
"
        ))
        .unwrap();
        assert_eq!(problems(&stray, &scenarios(SOURCE)).len(), 1);
    }

    const WRITTEN_DOWN: &str = "[written_down.backup]\nreason = \"a new kind of work\"\n";

    #[test]
    fn a_length_that_is_written_down_is_told_and_never_fails_a_run() {
        let budgets = Budgets::parse(&format!("{TOML}{WRITTEN_DOWN}")).unwrap();
        let source =
            format!("{SOURCE}  {{\n    name: \"backup-large\",\n    budget: \"backup\",\n  }},\n");
        assert!(problems(&budgets, &scenarios(&source)).is_empty());
        let run = BTreeMap::from([(
            "backup-large".to_owned(),
            Measured {
                budget: "backup".to_owned(),
                p95: 600_000.0,
                ..Measured::default()
            },
        )]);
        let judged = over(&budgets, "sqlite", &run);
        assert!(judged.failures.is_empty());
        assert_eq!(judged.known.len(), 1);
        assert!(judged.known[0].contains("a new kind of work"), "{judged:?}");
        let text = typescript(&budgets);
        assert!(
            text.contains("export const writtenDown = [\"backup\"] as const;"),
            "{text}"
        );
        // Without its reason it is refused.
        let bare =
            Budgets::parse(&format!("{TOML}[written_down.backup]\nreason = \"\"\n")).unwrap();
        assert_eq!(problems(&bare, &scenarios(&source)).len(), 1);
    }

    #[test]
    fn the_typescript_lists_every_budget_once() {
        let text = typescript(&budgets());
        assert!(text.contains("page: { p95Ms: 100 },"), "{text}");
        assert!(text.contains("search: { p95Ms: 300 },"), "{text}");
    }
}
