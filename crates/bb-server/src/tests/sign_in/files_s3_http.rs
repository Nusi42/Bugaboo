//! Files over HTTP while they are kept in S3-compatible storage (ATT-06, ADR-0052 decision 9): the
//! browser gets Bugaboo's own links only, never an address of the store, and the files come back
//! whole; the virus check reads the files from the store like from the disk (ATT-05). The store is
//! the fake server of `bb-testing`. Every flow runs on SQLite and PostgreSQL.

use axum::http::StatusCode;
use bb_files::fixtures::{Format, picture};
use bb_testing::clamd::{FakeClamd, TEST_HARMFUL};
use bb_testing::{TestResult, each_database};

use super::file_links::{download, files, named};
use super::files_http::{run_jobs, upload};
use super::files_http_check::check_on;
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

#[tokio::test]
async fn att_05_the_virus_check_reads_the_files_of_the_s3_compatible_store() -> TestResult {
    each_database("att_05_check_in_s3", async |db| {
        let (rig, app) = rig_in_s3_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let issue = key_of(&site.create(&mut ada, "Printer jams").await?)?;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        let clean = picture(40, 30, Format::Png);
        upload(&mut ada, &issue, "clean.png", &clean).await?;
        upload(&mut ada, &issue, "invoice.txt", TEST_HARMFUL.as_bytes()).await?;
        run_jobs(&rig).await?;
        let listed = files(&mut ada, &issue).await?;
        let good = named(&listed, "clean.png")?;
        assert_eq!(good["check"], "clean");
        let sent = download(&mut ada, good, "download_url").await?;
        assert_eq!(sent.status, StatusCode::OK);
        assert_eq!(sent.bytes, clean);
        let bad = named(&listed, "invoice.txt")?;
        assert_eq!(bad["check"], "held-back");
        let refused = download(&mut ada, bad, "download_url").await?;
        assert_eq!(refused.status, StatusCode::CONFLICT);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn att_06_the_page_of_the_file_storage_names_the_store_and_checks_it() -> TestResult {
    each_database("att_06_file_storage_page", async |db| {
        let (rig, app) = rig_in_s3_and_app(db).await?;
        let fake = rig.s3.as_ref().ok_or("a rig in S3-compatible storage")?;
        let (_site, mut ada) = Site::start(&rig, &app).await?;
        let read = ada.send("GET", "/api/v1/admin/file-storage", None).await?;
        assert_eq!(read.status, StatusCode::OK, "{}", read.body);
        assert_eq!(read.body["store"], "s3");
        let checked = ada
            .send("POST", "/api/v1/admin/file-storage/check-now", None)
            .await?;
        assert_eq!(checked.status, StatusCode::OK, "{}", checked.body);
        assert_eq!(checked.body["works"], true);
        assert!(fake.keys().is_empty(), "the small object is gone again");
        let host = fake.address().trim_start_matches("http://");
        for answer in [read.body.to_string(), checked.body.to_string()] {
            assert!(!answer.contains(host) && !answer.contains(bb_testing::s3::BUCKET));
        }
        // A store that refuses writes does not work, and says no more.
        fake.refuse_writes_after(0);
        let failed = ada
            .send("POST", "/api/v1/admin/file-storage/check-now", None)
            .await?;
        assert_eq!(failed.body, serde_json::json!({ "works": false }));
        Ok(())
    })
    .await
}
