//! The scenarios of the file use cases (ADR-0007, M1-F18): the preparation, the call, and how many
//! events the call added. `events.rs` names each use case once and runs them.

use bb_core::files::PART_BYTES;
use bb_core::id::{AttachmentId, IssueId, UploadId};

use super::scenarios::{Added, a_project, measured, text, token};
use super::scenarios_issues::an_issue;
use super::world::World;
use crate::files::{
    DeleteAttachment, FinishUpload, RestoreAttachment, SendPartQuery, StartUploadQuery,
    delete_attachment, finish_upload, restore_attachment, send_part, start_upload,
};

/// The bytes of the file the scenarios upload.
pub(crate) const A_FILE: &[u8] = b"The printer jams on page two.";

/// The first bytes of a PNG, which the in-memory store takes for a picture.
pub(crate) const A_PICTURE: &[u8] = b"\x89PNG\r\n\x1a\nthe rest of a picture";

/// Starts an upload of `bytes` to the issue and sends all of them as one part; the ID of the upload.
pub(crate) async fn an_upload(
    world: &World,
    issue: IssueId,
    name: &str,
    bytes: &[u8],
) -> Result<UploadId, String> {
    let started = start_upload(
        &world.ctx(),
        StartUploadQuery {
            session_token: token(world),
            issue: issue.to_string(),
            comment: None,
            name: name.to_owned(),
            size: bytes.len() as u64,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    all_parts(world, started.id, bytes).await
}

/// Sends all of `bytes` to the upload, part after part; the ID of the upload. Every upload, of an
/// issue or of the documents, is sent so.
pub(crate) async fn all_parts(
    world: &World,
    upload: UploadId,
    bytes: &[u8],
) -> Result<UploadId, String> {
    for (at, part) in bytes.chunks(PART_BYTES).enumerate() {
        send_part(
            &world.ctx(),
            SendPartQuery {
                session_token: token(world),
                upload,
                offset: (at * PART_BYTES) as u64,
                bytes: part.to_vec(),
            },
        )
        .await
        .map_err(text)?;
    }
    Ok(upload)
}

/// A file on the issue.
pub(crate) async fn an_attachment(
    world: &World,
    issue: IssueId,
    name: &str,
    bytes: &[u8],
) -> Result<AttachmentId, String> {
    let upload = an_upload(world, issue, name, bytes).await?;
    Ok(finish_upload(
        &world.ctx(),
        FinishUpload {
            session_token: token(world),
            upload,
        },
    )
    .await
    .map_err(text)?
    .into_value()
    .id)
}

pub(crate) async fn finish_upload_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let issue = an_issue(world, project).await?;
    let upload = an_upload(world, issue, "jam.txt", A_FILE).await?;
    measured(
        &world.store,
        finish_upload(
            &world.ctx(),
            FinishUpload {
                session_token: token(world),
                upload,
            },
        ),
    )
    .await
}

pub(crate) async fn delete_attachment_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let issue = an_issue(world, project).await?;
    let attachment = an_attachment(world, issue, "jam.txt", A_FILE).await?;
    measured(
        &world.store,
        delete_attachment(
            &world.ctx(),
            DeleteAttachment {
                session_token: token(world),
                attachment,
            },
        ),
    )
    .await
}

pub(crate) async fn restore_attachment_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let issue = an_issue(world, project).await?;
    let attachment = an_attachment(world, issue, "jam.txt", A_FILE).await?;
    delete_attachment(
        &world.ctx(),
        DeleteAttachment {
            session_token: token(world),
            attachment,
        },
    )
    .await
    .map_err(text)?;
    measured(
        &world.store,
        restore_attachment(
            &world.ctx(),
            RestoreAttachment {
                session_token: token(world),
                attachment,
            },
        ),
    )
    .await
}

/// The address the scenarios give the virus check; the fake scanner answers at any address.
pub(crate) const SCANNER_ADDRESS: &str = "clamav.example:3310";

/// Switches the virus check on, from the version it has now.
pub(crate) async fn the_check_on(world: &World) -> Result<(), String> {
    let now = crate::files::virus_check(
        &world.ctx(),
        crate::files::VirusCheckQuery {
            session_token: token(world),
        },
    )
    .await
    .map_err(text)?
    .into_value();
    crate::files::change_virus_check(
        &world.ctx(),
        crate::files::ChangeVirusCheck {
            session_token: token(world),
            address: SCANNER_ADDRESS.to_owned(),
            let_through: None,
            version: now.version,
        },
    )
    .await
    .map_err(text)?;
    Ok(())
}

pub(crate) async fn change_virus_check_scenario(world: &World) -> Added {
    Box::pin(measured(&world.store, the_check_on(world))).await
}
