//! The files of an issue as the browser sees them: the list, one file of it by name, and the
//! answer to one of its signed links.

use bb_testing::Failure;
use serde_json::Value;

use super::http::{Browser, RawReply};
use super::issues_site::ISSUES;
use super::issues_site::ok;

/// The files of an issue.
pub(super) async fn files(browser: &mut Browser, issue: &str) -> Result<Vec<Value>, Failure> {
    let list = browser
        .send("GET", &format!("{ISSUES}/{issue}/files"), None)
        .await?;
    Ok(ok(&list)?["items"].as_array().cloned().unwrap_or_default())
}

/// The file of this name in a list.
pub(super) fn named<'a>(items: &'a [Value], name: &str) -> Result<&'a Value, Failure> {
    items
        .iter()
        .find(|item| item["name"] == name)
        .ok_or_else(|| format!("no file {name}").into())
}

/// A file as the browser fetches it: the answer to the signed link of an attachment.
pub(super) async fn download(
    browser: &mut Browser,
    item: &Value,
    link: &str,
) -> Result<RawReply, Failure> {
    browser
        .fetch(item[link].as_str().ok_or("no link in the item")?)
        .await
}
