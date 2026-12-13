//! The acceptance test of the documents in the sample (M11 part 10, DOC-01 to DOC-08,
//! TEST-SAMPLE-DATA): folders, pages and files in every project and most of them in the handbook,
//! a page that names issues with seven versions by two people, a page made from its ready-made
//! page, a folder restricted to one group, a locked file whose words stand only inside it, and a
//! page in the trash. It makes the real thing on SQLite and PostgreSQL and reads the canonical dump.

use bb_dev_words::sample::Layout;
use bb_testing::{TestResult, each_database};
use serde_json::json;

use super::work::{ISSUES_ASKED as ISSUES, dump_of};
use crate::Target;

#[tokio::test]
async fn doc_01_the_sample_has_documents_with_versions_a_restricted_folder_and_a_locked_file()
-> TestResult {
    Box::pin(each_database(
        "doc_01_the_sample_has_documents_with_versions_a_restricted_folder_and_a_locked_file",
        async |db| {
            let folder = tempfile::tempdir()?;
            let dump = Box::pin(dump_of(
                &Target::Address(db.url().to_owned()),
                folder.path(),
            ))
            .await?;
            let plan = Layout::bundled()?.issues;
            let problems = plan.problems(ISSUES, "sample", &dump);
            assert!(problems.is_empty(), "{problems:?}");
            let documents = &dump["issues"]["work"]["documents"];
            let handbook = &documents["projects"][plan.work.documents.handbook.as_str()];
            // Every project has documents, the handbook most of them.
            for project in ["APP", "DOC", "OPS", "WEB"] {
                assert!(
                    documents["projects"][project]["pages"].as_u64() > Some(0),
                    "{project}"
                );
            }
            assert_eq!(handbook["folders"], 4);
            assert_eq!(documents["page"]["versions"], 7);
            assert_eq!(
                documents["page"]["writers"],
                json!(["Ben Hale", "Lea Fischer"])
            );
            assert_eq!(documents["page"]["links"], 2);
            assert_eq!(documents["ready_made"]["text_of_the_ready_made_page"], true);
            assert_eq!(documents["restricted"]["groups"], json!(["Design"]));
            assert_eq!(documents["restricted"]["kept_from_ai"], true);
            assert_eq!(
                documents["locked"],
                json!([{ "file": "wireframes.pdf", "by": "Lea Fischer" }])
            );
            assert_eq!(documents["inside_only"], json!(["wireframes.pdf"]));
            assert_eq!(documents["trash"][0]["name"], "Notes nobody needs");
            Ok(())
        },
    ))
    .await
}
