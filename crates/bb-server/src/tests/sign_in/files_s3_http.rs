//! Files over HTTP while they are kept in S3-compatible storage (ATT-06, ADR-0052 decision 9): the
//! browser gets Bugaboo's own links only, never an address of the store, and the files come back
//! whole. The store is the fake server of `bb-testing`. Every flow runs on SQLite and PostgreSQL.

use axum::http::StatusCode;
use bb_files::fixtures::{Format, picture};
use bb_testing::{TestResult, each_database};

use super::file_links::{download, files, named};
use super::files_http::{run_jobs, upload};
use super::http::rig_in_s3_and_app;
use super::issues_site::{Site, key_of};

#[tokio::test]
async fn att_06_the_browser_never_gets_an_address_of_the_store() -> TestResult {
    each_database("att_06_no_store_address", async |db| {
        let (rig, app) = rig_in_s3_and_app(db).await?;
        let fake = rig.s3.as_ref().ok_or("a rig in S3-compatible storage")?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let bytes = picture(800, 600, Format::Png);
        let added = upload(&mut ada, &issue, "screenshot.png", &bytes).await?;
        run_jobs(&rig).await?;
        let listed = files(&mut ada, &issue).await?;
        let item = named(&listed, "screenshot.png")?;
        // The files are in the storage, not on this computer.
        assert_eq!(fake.keys().len(), 2, "{:?}", fake.keys());
        // Every answer that names the file holds Bugaboo's own links only.
        let host = fake.address().trim_start_matches("http://");
        for answer in [added.to_string(), serde_json::to_string(&listed)?] {
            for word in [host, bb_testing::s3::BUCKET, "X-Amz", "amazonaws"] {
                assert!(!answer.contains(word), "{word} in {answer}");
            }
        }
        for link in ["download_url", "preview_url"] {
            let address = item[link].as_str().ok_or("a link")?;
            assert!(address.starts_with("/api/"), "{address}");
            let sent = download(&mut ada, item, link).await?;
            assert_eq!(sent.status, StatusCode::OK, "{link}");
            assert!(
                sent.header("location").is_empty(),
                "no redirect to the store"
            );
        }
        let sent = download(&mut ada, item, "download_url").await?;
        assert_eq!(sent.bytes, bytes);
        assert!(fake.every_request_signed());
        Ok(())
    })
    .await
}
