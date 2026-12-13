//! The trash of a project's documents over HTTP on SQLite and PostgreSQL (DOC-08, ADR-0051,
//! decision 11): what was deleted on its own is listed newest first with who put it there and when,
//! what went in with a folder is not, a restored entry leaves the list, and the list is a page at
//! a time.

use bb_app::access::StartingRole;
use bb_testing::{Failure, TestResult, each_database};
use serde_json::Value;

use super::documents_http::{created, documents, names_in};
use super::documents_restricted_http::restricted;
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

#[tokio::test]
async fn doc_08_the_trash_says_which_folders_an_entry_was_in_as_far_as_the_reader_sees_them()
-> TestResult {
    each_database("doc_08_trash_from", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut bob, bob_id) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let (mut cora, _) = site
            .person_in_acme(StartingRole::TeamMember, "cora")
            .await?;
        let outer = text_in(
            &created(&mut ada, acme, "folder", "Outer", None).await?,
            "id",
        )?;
        let inner = text_in(
            &created(&mut ada, acme, "folder", "Inner", Some(&outer)).await?,
            "id",
        )?;
        let page = text_in(
            &created(&mut ada, acme, "page", "Moved", Some(&inner)).await?,
            "id",
        )?;
        ok(&ada
            .send("DELETE", &format!("{}/{page}", documents(acme)), None)
            .await?)?;
        let from = |answer: &Value| -> Vec<String> {
            answer["items"][0]["from"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|step| step["name"].as_str().map(str::to_owned))
                .collect()
        };
        assert_eq!(from(&trash(&mut ada, acme, "").await?), ["Outer", "Inner"]);
        // Bob is in the group and Cora is not: the folders are restricted to it, one after the other.
        site.org.add_to_group(design, bob_id).await?;
        restricted(&mut ada, acme, &outer, &[design]).await?;
        assert_eq!(from(&trash(&mut bob, acme, "").await?), ["Outer", "Inner"]);
        restricted(&mut ada, acme, &inner, &[design]).await?;
        assert_eq!(from(&trash(&mut bob, acme, "").await?), ["Outer", "Inner"]);
        assert_eq!(from(&trash(&mut ada, acme, "").await?), ["Outer", "Inner"]);
        // Cora is outside the group: the folders and what was in them are not in her trash, nor in her tree.
        assert!(names_in(&mut cora, acme, None).await?.is_empty());
        assert!(names(&trash(&mut cora, acme, "").await?).is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_a_page_deleted_before_its_folder_still_says_it_was_in_that_folder() -> TestResult {
    each_database("doc_08_trash_from_trashed_parent", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let specs = text_in(
            &created(&mut ada, acme, "folder", "Specs", None).await?,
            "id",
        )?;
        let plan = text_in(
            &created(&mut ada, acme, "page", "Plan", Some(&specs)).await?,
            "id",
        )?;
        let delete = |id: &str| format!("{}/{id}", documents(acme));
        ok(&ada.send("DELETE", &delete(&plan), None).await?)?;
        rig.clock.advance(60);
        ok(&ada.send("DELETE", &delete(&specs), None).await?)?;
        let listed = trash(&mut ada, acme, "").await?;
        assert_eq!(names(&listed), ["Specs", "Plan"]);
        let from = |at: usize| -> Vec<String> {
            listed["items"][at]["from"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|step| step["name"].as_str().map(str::to_owned))
                .collect()
        };
        assert!(from(0).is_empty());
        assert_eq!(from(1), ["Specs"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_the_trash_is_read_a_page_at_a_time_in_the_one_order_whatever_the_cursor()
-> TestResult {
    each_database("doc_08_trash_paging", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let mut expected = Vec::new();
        for (name, kind) in [
            ("A", "page"),
            ("B", "folder"),
            ("C", "page"),
            ("D", "folder"),
            ("E", "page"),
        ] {
            let id = text_in(&created(&mut ada, acme, kind, name, None).await?, "id")?;
            ok(&ada
                .send("DELETE", &format!("{}/{id}", documents(acme)), None)
                .await?)?;
            rig.clock.advance(60);
            expected.insert(0, name.to_owned());
        }
        let mut seen = Vec::new();
        let mut query = String::from("?limit=2");
        loop {
            let page = trash(&mut ada, acme, &query).await?;
            seen.extend(names(&page));
            match page["next_cursor"].as_str() {
                Some(next) => query = format!("?limit=2&cursor={next}"),
                None => break,
            }
        }
        assert_eq!(seen, expected);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_the_list_of_a_folder_marks_what_is_restricted_by_itself_or_by_a_folder_above()
-> TestResult {
    each_database("doc_03_list_marks", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let open = created(&mut ada, acme, "folder", "Open", None).await?;
        let closed = text_in(
            &created(&mut ada, acme, "folder", "Closed", None).await?,
            "id",
        )?;
        let inside = created(&mut ada, acme, "page", "Inside", Some(&closed)).await?;
        restricted(&mut ada, acme, &closed, &[design]).await?;
        let marked = |list: &Value, name: &str| -> Option<bool> {
            list["items"]
                .as_array()?
                .iter()
                .find(|item| item["name"] == name)?["restricted"]
                .as_bool()
        };
        let top = ok(&ada.send("GET", &documents(acme), None).await?)?.clone();
        assert_eq!(marked(&top, "Open"), Some(false));
        assert_eq!(marked(&top, "Closed"), Some(true));
        let below = ok(&ada
            .send("GET", &format!("{}?folder={closed}", documents(acme)), None)
            .await?)?
        .clone();
        // A page in a restricted folder is restricted by it, though it names no group of its own.
        assert_eq!(marked(&below, "Inside"), Some(true));
        assert!(open["id"].is_string() && inside["id"].is_string());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_03_a_restricted_folder_that_was_deleted_is_not_in_the_trash_of_an_outsider()
-> TestResult {
    each_database("doc_03_trash_outsider", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut bob, _) = site.person_in_acme(StartingRole::TeamMember, "bob").await?;
        let secret = text_in(
            &created(&mut ada, acme, "folder", "Secret", None).await?,
            "id",
        )?;
        let open = text_in(
            &created(&mut ada, acme, "folder", "Open", None).await?,
            "id",
        )?;
        restricted(&mut ada, acme, &secret, &[design]).await?;
        let delete = |id: &str| format!("{}/{id}", documents(acme));
        ok(&ada.send("DELETE", &delete(&secret), None).await?)?;
        ok(&ada.send("DELETE", &delete(&open), None).await?)?;
        // Ada, who is in the group, sees both; Bob sees only the folder that was open to him, and no count tells him more.
        assert_eq!(names(&trash(&mut ada, acme, "").await?).len(), 2);
        assert_eq!(names(&trash(&mut bob, acme, "").await?), ["Open"]);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_a_folder_in_the_trash_counts_the_pages_and_files_the_reader_sees_inside()
-> TestResult {
    each_database("doc_08_trash_counts", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let design = site.org.group("Design").await?;
        site.org.add_to_group(design, site.org.admin.id).await?;
        let (mut cora, _) = site
            .person_in_acme(StartingRole::TeamMember, "cora")
            .await?;
        let outer = text_in(
            &created(&mut ada, acme, "folder", "Outer", None).await?,
            "id",
        )?;
        created(&mut ada, acme, "page", "One", Some(&outer)).await?;
        created(&mut ada, acme, "page", "Two", Some(&outer)).await?;
        let secret = text_in(
            &created(&mut ada, acme, "folder", "Secret", Some(&outer)).await?,
            "id",
        )?;
        created(&mut ada, acme, "page", "Hidden", Some(&secret)).await?;
        restricted(&mut ada, acme, &secret, &[design]).await?;
        ok(&ada
            .send("DELETE", &format!("{}/{outer}", documents(acme)), None)
            .await?)?;
        let counts = |answer: &Value| {
            (
                answer["items"][0]["pages_inside"].clone(),
                answer["items"][0]["files_inside"].clone(),
            )
        };
        // Ada is in the group and counts all three pages; Cora is not and counts the two she may see.
        let hers = trash(&mut ada, acme, "").await?;
        assert_eq!(counts(&hers), (3.into(), 0.into()), "{hers}");
        let cora_sees = trash(&mut cora, acme, "").await?;
        assert_eq!(counts(&cora_sees), (2.into(), 0.into()), "{cora_sees}");
        // A page deleted on its own has no count of what is inside.
        let page = text_in(&created(&mut ada, acme, "page", "Alone", None).await?, "id")?;
        ok(&ada
            .send("DELETE", &format!("{}/{page}", documents(acme)), None)
            .await?)?;
        let both = trash(&mut ada, acme, "").await?;
        let alone = both["items"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["name"] == "Alone"))
            .ok_or("no Alone in the trash")?;
        assert!(alone.get("pages_inside").is_none(), "{alone}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_08_the_trash_tells_its_periods_and_the_longer_keep_only_when_there_is_one()
-> TestResult {
    each_database("doc_08_trash_periods", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = &site.acme;
        let listed = trash(&mut ada, acme, "").await?;
        assert!(
            listed["trash_days"].as_i64().is_some_and(|days| days > 0),
            "{listed}"
        );
        // The project keeps its documents for no longer than the trash lists them: nothing to add.
        assert!(listed.get("kept_years").is_none(), "{listed}");
        Ok(())
    })
    .await
}
