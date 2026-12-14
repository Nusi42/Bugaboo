//! The virus check of the exit demo of M11 (docs/milestones/M11/README.md, step 7), with the scanner
//! of the tests (`bb_testing::clamd`), on both databases: a new file of the documents waits for its
//! check, nobody can download it and it has no preview yet; when the scanner answers it is given
//! and its preview follows; a file with the test string is *Held back*, nobody can download it, and
//! its person is told. The screens of step 7 are `web/app/e2e/m11-exit-demo.spec.ts`, whose test
//! server has no scanner and shows the states the server answers here.

use bb_dev_words::sample::Layout;
use bb_files::fixtures::text_pdf;

use super::super::documents_http::{created, upload};
use super::super::issues_site::text_in;
use super::*;

#[tokio::test]
async fn m11_exit_demo_7_a_file_waits_for_its_check_and_harmful_content_is_held_back() -> TestResult
{
    each_database("m11_exit_demo_7_virus_check", async |db| {
        let documents = Layout::bundled()?.issues.work.documents;
        let file = documents.files.first().ok_or("the sample has files")?;
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let (mut lea, _) = site
            .person_called(StartingRole::TeamMember, "lea", "Lea Fischer")
            .await?;
        let fake = FakeClamd::start().await?;
        check_on(&mut ada, &fake).await?;
        let name = file.folder.as_deref().ok_or("the file is in a folder")?;
        let folder = text_in(&created(&mut ada, &acme, "folder", name, None).await?, "id")?;
        // The scanner takes its time: the new file waits, with no download and no preview.
        fake.behave(Behaviour::Hang);
        let lines: Vec<&str> = file.lines.iter().map(String::as_str).collect();
        let sent = upload(
            &mut lea,
            &acme,
            ("folder", Some(&folder)),
            &file.name,
            &text_pdf(&lines),
            None,
        )
        .await?;
        let id = text_in(ok(&sent)?, "id")?;
        run(&rig).await?;
        let waiting = document_file(&mut lea, &acme, &id).await?;
        assert_eq!(waiting["check"], "waiting");
        assert_eq!(waiting["given"], false);
        assert!(waiting["preview_url"].is_null());
        assert_eq!(
            opened(&mut lea, &waiting, "download_url").await?,
            StatusCode::CONFLICT
        );
        // It answers: the file is given, and then its preview is made.
        fake.behave(Behaviour::Answer);
        rig.clock.advance(60);
        run(&rig).await?;
        run(&rig).await?;
        let clean = document_file(&mut lea, &acme, &id).await?;
        assert_eq!(clean["check"], "clean");
        assert_eq!(clean["preview"], "ready");
        assert_eq!(
            opened(&mut lea, &clean, "download_url").await?,
            StatusCode::OK
        );
        assert_eq!(
            opened(&mut lea, &clean, "preview_url").await?,
            StatusCode::OK
        );
        // A file with the test string is held back: nobody can download it, and Lea is told.
        let harmful = upload(
            &mut lea,
            &acme,
            ("folder", Some(&folder)),
            "notes.txt",
            TEST_HARMFUL.as_bytes(),
            None,
        )
        .await?;
        let held_id = text_in(ok(&harmful)?, "id")?;
        run(&rig).await?;
        for browser in [&mut lea, &mut ada] {
            let held = document_file(browser, &acme, &held_id).await?;
            assert_eq!(held["check"], "held-back");
            assert_eq!(held["given"], false);
            assert_eq!(
                opened(browser, &held, "download_url").await?,
                StatusCode::CONFLICT
            );
        }
        assert!(
            heard(&mut lea)
                .await?
                .contains(&"file-held-back".to_owned())
        );
        Ok(())
    })
    .await
}
