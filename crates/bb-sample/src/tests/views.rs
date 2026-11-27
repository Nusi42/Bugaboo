//! The acceptance tests of the releases, boards and dashboards in the sample (M10 part 9, ISS-08,
//! ISS-16, PLAN-06, PLAN-09, CFG-03, CFG-05, QRY-07, TEST-SAMPLE-DATA): releases *2.4* (released)
//! and *2.5* (planned) in *Website* with bugs found in the one and planned for the other, Ana's
//! board and calendar, the blocking chain of the relation map, a loop of *blocks* kept from before,
//! an issue Ben may not see between two of his, Ana's dashboard shared with *Website* and her pins,
//! and Ben's weekly e-mailed search. They make the real thing on SQLite and PostgreSQL and read the
//! canonical dump.

use bb_dev_words::sample::Layout;
use bb_testing::{TestResult, each_database};
use serde_json::{Value, json};

use super::work::{ISSUES_ASKED as ISSUES, dump_of};
use crate::Target;

/// The sample of this run, judged by the plan as a whole: the part of the releases, boards and
/// dashboards is judged with everything else.
async fn judged_views(url: &str) -> Result<Value, bb_testing::Failure> {
    let folder = tempfile::tempdir()?;
    let dump = Box::pin(dump_of(&Target::Address(url.to_owned()), folder.path())).await?;
    let plan = Layout::bundled()?.issues;
    let problems = plan.problems(ISSUES, "sample", &dump);
    assert!(problems.is_empty(), "{problems:?}");
    Ok(dump["issues"]["work"]["views"].clone())
}

#[tokio::test]
async fn iss_08_the_sample_has_releases_with_found_in_and_planned_for() -> TestResult {
    Box::pin(each_database(
        "iss_08_the_sample_has_releases_with_found_in_and_planned_for",
        async |db| {
            let views = Box::pin(judged_views(db.url())).await?;
            let names: Vec<&Value> = views["releases"]
                .as_array()
                .map(|releases| releases.iter().map(|release| &release["name"]).collect())
                .unwrap_or_default();
            assert_eq!(names, [&json!("2.4"), &json!("2.5")]);
            assert_eq!(views["releases"][0]["state"], "released");
            assert_eq!(views["releases"][0]["released_on"], true);
            assert_eq!(views["releases"][1]["state"], "planned");
            assert!(views["releases"][1]["release_day"].as_i64() > Some(0));
            assert_eq!(views["found_in_and_planned_for"], 3);
            assert_eq!(views["board"]["view"], "board");
            assert_eq!(views["board"]["card_limits"], 3);
            assert_eq!(views["calendar"]["view"], "calendar");
            assert_eq!(views["loop"]["blocks_loops"], 1);
            // Its issues have dates, so the timeline of their project shows the loop's warning.
            assert_eq!(views["loop"]["dated"], 3);
            assert_eq!(views["hidden"]["kept_out"], json!(["Ben Hale"]));
            Ok(())
        },
    ))
    .await
}

#[tokio::test]
async fn cfg_03_the_sample_has_a_shared_dashboard_pins_and_an_e_mailed_search() -> TestResult {
    Box::pin(each_database(
        "cfg_03_the_sample_has_a_shared_dashboard_pins_and_an_e_mailed_search",
        async |db| {
            let views = Box::pin(judged_views(db.url())).await?;
            let dashboard = &views["dashboard"];
            assert_eq!(dashboard["name"], "Website this week");
            assert_eq!(dashboard["maker"], "Ana Moreno");
            assert_eq!(dashboard["shared_with"], json!(["WEB"]));
            assert!(
                dashboard["boxes"]
                    .as_array()
                    .is_some_and(|boxes| boxes.len() > 1)
            );
            assert_eq!(
                views["pins"],
                json!([
                    ["saved-search", "Website board"],
                    ["dashboard", "Website this week"]
                ])
            );
            let mail = &views["mails"][0];
            assert_eq!(mail["person"], "Ben Hale");
            assert_eq!(
                mail["days"],
                json!([true, false, false, false, false, false, false])
            );
            assert_eq!(mail["hour"], 8);
            Ok(())
        },
    ))
    .await
}
