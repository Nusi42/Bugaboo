//! The trash of a project's documents over HTTP on SQLite and PostgreSQL (DOC-08, ADR-0051,
//! decision 11): what was deleted on its own is listed newest first with who put it there and when,
//! what went in with a folder is not, a restored entry leaves the list, and the list is a page at
//! a time.

use bb_testing::{Failure, TestResult, each_database};
use serde_json::Value;

use super::documents_http::{created, documents};
use super::http::{Browser, rig_and_app};
use super::issues_site::{Site, ok, text_in};

/// The trash of the project: the names of the entries, newest first, and the answer.
async fn trash(browser: &mut Browser, project: &str, query: &str) -> Result<Value, Failure> {
    let listed = browser
        .send("GET", &format!("{}/trash{query}", documents(project)), None)
        .await?;
    Ok(ok(&listed)?.clone())
}

/// The names in an answer of the trash.
fn names(answer: &Value) -> Vec<String> {
    answer["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["name"].as_str().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn doc_08_the_trash_lists_what_was_deleted_on_its_own_newest_first() -> TestResult {
    each_database("doc_08_trash_list", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        assert!(names(&trash(&mut ada, acme, "").await?).is_empty());
        let top = text_in(&created(&mut ada, acme, "folder", "Top", None).await?, "id")?;
        created(&mut ada, acme, "page", "Inside", Some(&top)).await?;
        let alone = text_in(&created(&mut ada, acme, "page", "Alone", None).await?, "id")?;
        let delete = |id: &str| format!("{}/{id}", documents(acme));
        ok(&ada.send("DELETE", &delete(&alone), None).await?)?;
        rig.clock.advance(60);
        ok(&ada.send("DELETE", &delete(&top), None).await?)?;
        // The page inside came with its folder, so it is not listed on its own.
        let listed = trash(&mut ada, acme, "").await?;
        assert_eq!(names(&listed), ["Top", "Alone"]);
        let first = &listed["items"][0];
        assert_eq!(first["kind"], "folder");
        assert_eq!(first["id"], top);
        assert!(first["deleted_at"].is_string());
        assert!(first["deleted_by"].is_object() || first["deleted_by"].is_string());
        // A page at a time.
        let one = trash(&mut ada, acme, "?limit=1").await?;
        assert_eq!(names(&one), ["Top"]);
        let next = text_in(&one, "next_cursor")?;
        let more = trash(&mut ada, acme, &format!("?limit=1&cursor={next}")).await?;
        assert_eq!(names(&more), ["Alone"]);
        // A restored entry is no longer in the trash.
        ok(&ada
            .send("POST", &format!("{}/restore", delete(&top)), None)
            .await?)?;
        assert_eq!(names(&trash(&mut ada, acme, "").await?), ["Alone"]);
        Ok(())
    })
    .await
}
