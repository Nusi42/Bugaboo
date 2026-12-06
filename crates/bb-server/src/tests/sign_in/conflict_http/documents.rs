//! The stale saves of the documents of a project: the rows of the table of `conflict_http` for a
//! rename of a document, its restriction, and the save of a page under its edit lock.

use bb_testing::Failure;
use serde_json::json;

use super::{Browser, Save, made};
use crate::sign_in_tests::issues_site::{PROJECTS, Site, text_in};

pub(super) async fn prepare(id: &str, site: &Site<'_>, ada: &mut Browser) -> Result<Save, Failure> {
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
