//! The versions of the documents of a project over HTTP on SQLite and PostgreSQL (DOC-02, DOC-07,
//! PRIV-03, ADR-0051): a version for every save and upload with its author, time and note, none for
//! a draft, a page saved only under its edit lock, the versions a person wrote in *Download my
//! data*, and the statements of a folder and of a page with its versions (PERF-N1).

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_testing::{TestResult, each_database};
use serde_json::{Value, json};

use super::documents_http::{
    ADA_EDITOR, BOB_EDITOR, DRAFTS, LOCKS, change, created, documents, get, lock, save, token_of,
    upload, versions,
};
use super::http::rig_and_app;
use super::issues_site::{Site, ok, text_in};
use super::perf_queries::{
    Counter, LIST_AT_MOST, assert_as_many_statements, assert_same_statements, five_and_forty,
};

#[tokio::test]
async fn doc_02_every_save_of_a_page_and_upload_of_a_file_makes_a_version_with_its_author_time_and_note()
-> TestResult {
    each_database("doc_02_versions", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let page = created(&mut ada, acme, "page", "Runbook", None).await?;
        let (id, record) = (text_in(&page, "id")?, text_in(&page, "record_id")?);
        for (round, text) in ["First steps", "Second steps"].iter().enumerate() {
            let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
            let version = i64::try_from(round)? + 1;
            let note = format!("Round {round}");
            let saved = save(&mut ada, acme, &id, (version, &token), text, Some(&note)).await?;
            assert_eq!(ok(&saved)?["page"]["text"], json!(text), "{}", saved.body);
            assert_eq!(saved.body["note"], json!(note));
        }
        let listed = versions(&mut ada, acme, &id).await?;
        assert_eq!(listed.len(), 3, "the empty start and two saves");
        assert_eq!(listed[0]["note"], "Round 1");
        assert_eq!(listed[1]["note"], "Round 0");
        assert_eq!(listed[0]["author"]["name"], "Ada Admin", "{}", listed[0]);
        assert!(listed[0]["saved_at"].is_string());
        // A note longer than 500 characters is refused.
        let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let long = "x".repeat(501);
        let refused = save(&mut ada, acme, &id, (3, &token), "Third", Some(&long)).await?;
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
        // Each upload of a file is a version, with the name it was uploaded with.
        let file = upload(
            &mut ada,
            acme,
            ("folder", None),
            "plan.txt",
            b"v1",
            Some("First"),
        )
        .await?;
        let file_id = text_in(ok(&file)?, "id")?;
        let again = upload(
            &mut ada,
            acme,
            ("document", Some(&file_id)),
            "plan-v2.txt",
            b"version two",
            Some("Second"),
        )
        .await?;
        let again = ok(&again)?;
        assert_eq!(again["id"], json!(file_id));
        assert_eq!(again["name"], "plan.txt", "the document keeps its name");
        assert_eq!(again["file"]["name"], "plan-v2.txt");
        assert_eq!(again["file"]["size"], 11);
        let listed = versions(&mut ada, acme, &file_id).await?;
        let notes: Vec<&Value> = listed.iter().map(|each| &each["note"]).collect();
        assert_eq!(notes, [&json!("Second"), &json!("First")]);
        assert_eq!(listed[0]["file_name"], "plan-v2.txt");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_02_a_draft_is_not_a_version() -> TestResult {
    each_database("doc_02_draft", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let page = created(&mut ada, &site.acme, "page", "Runbook", None).await?;
        let (id, record) = (text_in(&page, "id")?, text_in(&page, "record_id")?);
        token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let kept = ada
            .send(
                "PUT",
                DRAFTS,
                Some(json!({
                    "target": {"record": {"kind": "document", "id": record}, "part": "page"},
                    "draft": {"text": "Half written", "base_version": 1},
                })),
            )
            .await?;
        ok(&kept)?;
        assert_eq!(versions(&mut ada, &site.acme, &id).await?.len(), 1);
        let found = get(&mut ada, &site.acme, &id).await?;
        assert_eq!(ok(&found)?["page"]["text"], "");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_07_a_page_is_saved_only_under_its_edit_lock() -> TestResult {
    each_database("doc_07_edit_lock", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let page = created(&mut ada, acme, "page", "Runbook", None).await?;
        let (id, record) = (text_in(&page, "id")?, text_in(&page, "record_id")?);
        // No lock, or a token that is none: not saved, and the text is kept as a draft.
        let unlocked = save(
            &mut ada,
            acme,
            &id,
            (1, "5b0f6a3e-2d1c-4e8a-9f77-0a1b2c3d4e5f"),
            "Typed",
            None,
        )
        .await?;
        assert_eq!(unlocked.code(), "edit.lock-lost", "{}", unlocked.body);
        // Two people on one page: Bob sees that Ada is editing, asks her to finish, then takes over.
        let (mut bob, _) = site
            .person_called(StartingRole::ProjectLead, "bob", "Bob Baker")
            .await?;
        let ada_token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let held = lock(&mut bob, &record, BOB_EDITOR).await?;
        assert_eq!(ok(&held)?["kind"], "held-by-other", "{}", held.body);
        assert_eq!(held.body["can_edit_anyway"], true, "{}", held.body);
        let target = json!({"record": {"kind": "document", "id": record}, "part": "page"});
        let asked = bob
            .send(
                "POST",
                &format!("{LOCKS}/ask-to-finish"),
                Some(json!({"target": target})),
            )
            .await?;
        assert_eq!(asked.status, StatusCode::NO_CONTENT, "{}", asked.body);
        let over = bob
            .send(
                "POST",
                &format!("{LOCKS}/edit-anyway"),
                Some(json!({"target": target, "editor_id": BOB_EDITOR})),
            )
            .await?;
        let bob_token = token_of(&over)?;
        // Ada's save is refused, and her text is her draft.
        let late = save(&mut ada, acme, &id, (1, &ada_token), "Ada's text", None).await?;
        assert_eq!(late.code(), "edit.taken-over", "{}", late.body);
        let draft = ada
            .send(
                "GET",
                &format!("{DRAFTS}?record_kind=document&record_id={record}&part=page"),
                None,
            )
            .await?;
        assert_eq!(ok(&draft)?["draft"]["text"], "Ada's text");
        // Bob saves; a save on the old version afterwards is stale, with the structured answer.
        let saved = save(&mut bob, acme, &id, (1, &bob_token), "Bob's text", None).await?;
        assert_eq!(ok(&saved)?["version"], 2, "{}", saved.body);
        let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        let stale = save(&mut ada, acme, &id, (1, &token), "Old text", None).await?;
        assert_eq!(stale.status, StatusCode::CONFLICT, "{}", stale.body);
        assert_eq!(stale.code(), "edit.version-changed");
        assert_eq!(stale.body["conflict"]["version"], 2, "{}", stale.body);
        // A rename meanwhile does not refuse the text: the lock covers only the text.
        let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
        ok(&change(
            &mut bob,
            acme,
            &id,
            json!({"version": 2, "name": "Runbook 2"}),
        )
        .await?)?;
        let after_rename = save(&mut ada, acme, &id, (2, &token), "Ada again", None).await?;
        assert_eq!(
            ok(&after_rename)?["name"],
            "Runbook 2",
            "{}",
            after_rename.body
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn perf_n1_a_folder_of_forty_and_a_page_with_its_versions_run_a_fixed_number_of_statements()
-> TestResult {
    each_database("perf_n1_documents", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let folder = text_in(
            &created(&mut ada, acme, "folder", "Many", None).await?,
            "id",
        )?;
        let mut last = String::new();
        for number in 0..40 {
            let kind = if number % 2 == 0 { "page" } else { "folder" };
            let name = format!("Entry {number:02}");
            last = text_in(
                &created(&mut ada, acme, kind, &name, Some(&folder)).await?,
                "id",
            )?;
        }
        let of_the_folder =
            |limit: u32| format!("{}?folder={folder}&limit={limit}", documents(acme));
        let (on_five, on_forty) = five_and_forty(&mut ada, &rig.database, of_the_folder).await?;
        assert_as_many_statements(on_five, on_forty, LIST_AT_MOST, "a folder of forty");
        // A page with one version and with many reads as many statements, and its versions too.
        let page = created(&mut ada, acme, "page", "Busy", None).await?;
        let (id, record) = (text_in(&page, "id")?, text_in(&page, "record_id")?);
        let mut counter = Counter::on(&rig.database);
        ok(&get(&mut ada, acme, &id).await?)?;
        counter.take();
        ok(&get(&mut ada, acme, &id).await?)?;
        let (one, one_log) = counter.take_logged();
        for version in 1..=12 {
            let token = token_of(&lock(&mut ada, &record, ADA_EDITOR).await?)?;
            ok(&save(
                &mut ada,
                acme,
                &id,
                (version, &token),
                &format!("Text {version}"),
                None,
            )
            .await?)?;
        }
        counter.take();
        ok(&get(&mut ada, acme, &id).await?)?;
        let (many, many_log) = counter.take_logged();
        assert_same_statements(&one_log, &many_log);
        assert_eq!(one, many);
        let versions_page = |limit: u32| format!("{}/{id}/versions?limit={limit}", documents(acme));
        let mut counter = Counter::on(&rig.database);
        ok(&ada.send("GET", &versions_page(2), None).await?)?;
        counter.take();
        ok(&ada.send("GET", &versions_page(2), None).await?)?;
        let (few, few_log) = counter.take_logged();
        ok(&ada.send("GET", &versions_page(12), None).await?)?;
        let (more, more_log) = counter.take_logged();
        assert_same_statements(&few_log, &more_log);
        assert_eq!(few, more);
        assert!(!last.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn priv_03_download_my_data_holds_the_versions_and_change_notes_a_person_wrote() -> TestResult
{
    each_database("priv_03_document_versions", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let (mut bob, _) = site
            .person_called(StartingRole::ProjectLead, "bob", "Bob Baker")
            .await?;
        let page = created(&mut ada, acme, "page", "Runbook", None).await?;
        let (id, record) = (text_in(&page, "id")?, text_in(&page, "record_id")?);
        let token = token_of(&lock(&mut bob, &record, BOB_EDITOR).await?)?;
        let written = "Bob writes the steps.";
        ok(&save(
            &mut bob,
            acme,
            &id,
            (1, &token),
            written,
            Some("Bob's note"),
        )
        .await?)?;
        let mut file = super::data_exports_http::my_file(&rig, &mut bob).await?;
        let versions = file.rows("document_version")?;
        assert_eq!(versions.len(), 1, "{versions:?}");
        assert_eq!(versions[0]["text"], written, "{}", versions[0]);
        assert_eq!(versions[0]["note"], "Bob's note");
        // Ada's first, empty version is not in Bob's file.
        let mut hers = super::data_exports_http::my_file(&rig, &mut ada).await?;
        let her_versions = hers.rows("document_version")?;
        assert!(
            her_versions.iter().all(|row| row["text"] != written),
            "{her_versions:?}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn priv_03_download_my_data_leaves_out_a_document_hidden_from_the_person() -> TestResult {
    each_database("priv_03_hidden_document", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut ana, _) = site
            .person_called(StartingRole::TeamMember, "ana", "Ana Alves")
            .await?;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let written = "Ana's first steps.";
        let page = ok(&ana
            .send(
                "POST",
                &documents(acme),
                Some(json!({"kind": "page", "name": "Draft", "folder": specs, "text": written})),
            )
            .await?)?
        .clone();
        let id = text_in(&page, "id")?;
        // The folder is restricted to a group Ana is not in, and the page renamed after.
        ok(&super::documents_restricted_http::restrict(
            &mut ada,
            acme,
            &specs,
            1,
            &[design],
            false,
        )
        .await?)?;
        ok(&change(
            &mut ada,
            acme,
            &id,
            json!({"version": 1, "name": "Secret plan"}),
        )
        .await?)?;
        let mut file = super::data_exports_http::my_file(&rig, &mut ana).await?;
        let documents = file.rows("document")?;
        assert!(documents.is_empty(), "{documents:?}");
        let versions = file.rows("document_version")?;
        assert_eq!(versions.len(), 1, "{versions:?}");
        assert_eq!(versions[0]["text"], written);
        assert!(
            !format!("{versions:?}").contains("Secret plan"),
            "{versions:?}"
        );
        Ok(())
    })
    .await
}
