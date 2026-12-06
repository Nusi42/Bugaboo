//! The stale saves of the documents of a project: the rows of the table of `conflict_http` for a
//! rename of a document, its restriction, the save of a page under its edit lock, and the rename,
//! save and deletion of a ready-made page.

use bb_testing::Failure;
use serde_json::json;

use super::{Browser, Save, made};
use crate::sign_in_tests::issues_site::{PROJECTS, Site, text_in};

pub(super) async fn prepare(id: &str, site: &Site<'_>, ada: &mut Browser) -> Result<Save, Failure> {
    if id.ends_with("ReadyMadePage") {
        return ready_made(id, ada).await;
    }
    let documents = format!("{PROJECTS}/{}/documents", site.acme);
    let page = made(
        ada,
        &documents,
        json!({"kind": "page", "name": format!("Stale save of {id}"), "text": "First"}),
    )
    .await?;
    let path = format!("{documents}/{}", text_in(&page, "id")?);
    match id {
        "changeDocument" => Save::new(
            "PATCH",
            path,
            json!({"name": format!("Renamed by {id}")}),
            &page["version"],
        ),
        "restrictDocument" => Save::new(
            "PUT",
            format!("{path}/restriction"),
            json!({"groups": []}),
            &page["version"],
        ),
        "savePage" => {
            let record = json!({"kind": "document", "id": text_in(&page, "record_id")?});
            Ok(Save::new(
                "PUT",
                format!("{path}/page"),
                json!({"text": "Second"}),
                &page["version"],
            )?
            .under_lock(&record, "page"))
        }
        other => Err(format!("no row for {other}").into()),
    }
}

/// A new ready-made page, and the stale rename or save of it.
async fn ready_made(id: &str, ada: &mut Browser) -> Result<Save, Failure> {
    let pages = "/api/v1/ready-made-pages";
    let page = made(
        ada,
        pages,
        json!({"name": format!("Stale save of {id}"), "text": "First"}),
    )
    .await?;
    let path = format!("{pages}/{}", text_in(&page, "id")?);
    match id {
        "changeReadyMadePage" => Save::new(
            "PATCH",
            path,
            json!({"name": format!("Renamed by {id}")}),
            &page["version"],
        ),
        "deleteReadyMadePage" => {
            Ok(Save::new("DELETE", path, json!({}), &page["version"])?.in_the_query())
        }
        "saveReadyMadePage" => {
            let record = json!({"kind": "ready-made-page", "id": text_in(&page, "record_id")?});
            Ok(Save::new(
                "PUT",
                format!("{path}/text"),
                json!({"text": "Second"}),
                &page["version"],
            )?
            .under_lock(&record, "page"))
        }
        other => Err(format!("no row for {other}").into()),
    }
}
