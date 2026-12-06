//! The chips of pages over HTTP on SQLite and PostgreSQL (DOC-04; ADR-0051, decision 8).

use bb_app::access::StartingRole;
use bb_core::id::{ProjectId, RoleId};
use bb_testing::{Failure, TestResult, each_database};
use serde_json::json;

use super::document_links_http::page_with;
use super::documents_http::get;
use super::http::{Browser, rig_and_app};
use super::issues_site::{PROJECTS, Site, key_of, ok, text_in};

/// More issue IDs than a text has looked up (`bb_markdown::MAX_RESOLVED_ISSUE_IDS` is far below).
const FAR_PAST_THE_CAP: usize = 1_000;

/// The readable IDs of the chips of a page as `browser` sees it, and how many chips its HTML has.
async fn chips_of(
    browser: &mut Browser,
    project: &str,
    page: &str,
) -> Result<(Vec<String>, usize), Failure> {
    let read = get(browser, project, page).await?;
    let body = ok(&read)?;
    let keys = body["page"]["issues"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|issue| issue["readable_id"].as_str().map(str::to_owned))
        .collect();
    let html = body["page"]["html"].as_str().unwrap_or_default();
    Ok((keys, html.matches("data-kind=\"issue-id\"").count()))
}

#[tokio::test]
async fn doc_04_a_chip_shows_only_an_issue_the_reader_sees() -> TestResult {
    each_database("doc_04_chips", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let own = key_of(&site.create(&mut ada, "Here").await?)?;
        // Three more projects, each with an issue; which of them a reader sees is the property.
        let mut projects: Vec<(String, String)> = Vec::new();
        for short in ["ONE", "TWO", "SIX"] {
            let made = ada
                .send(
                    "POST",
                    PROJECTS,
                    Some(json!({"short_name": short, "name": short})),
                )
                .await?;
            let id = text_in(ok(&made)?, "id")?;
            let issue = ada
                .send(
                    "POST",
                    &format!("{PROJECTS}/{id}/issues"),
                    Some(site.new_issue("Elsewhere")),
                )
                .await?;
            projects.push((id, key_of(&issue)?));
        }
        let named: Vec<&str> = std::iter::once(own.as_str())
            .chain(projects.iter().map(|(_, key)| key.as_str()))
            .chain(std::iter::once("NOPE-404"))
            .collect();
        let page = text_in(
            &page_with(&mut ada, &acme, "Chips", &named.join(", ")).await?,
            "id",
        )?;
        let member: RoleId = site
            .role_id(StartingRole::TeamMember)
            .parse()
            .map_err(|_| "a role ID")?;
        // Every set of the hidden projects a reader may see: the chips are exactly the issues the
        // reader sees, and an issue they do not see stays text, as one that does not exist.
        for seen in 0_usize..(1 << projects.len()) {
            let (mut reader, holder) = site
                .person_holding(member, &format!("reader{seen}"), &acme)
                .await?;
            let mut expected = vec![own.clone()];
            for (place, (project, key)) in projects.iter().enumerate() {
                if seen & (1 << place) != 0 {
                    let project: ProjectId = project.parse().map_err(|_| "a project ID")?;
                    site.org.give(&holder, member, project).await?;
                    expected.push(key.clone());
                }
            }
            let (keys, in_html) = chips_of(&mut reader, &acme, &page).await?;
            assert_eq!(keys, expected, "the reader who sees {seen:b}");
            assert_eq!(in_html, expected.len(), "the HTML of {seen:b}");
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn doc_04_past_the_cap_an_issue_id_stays_text_in_a_page_and_in_a_comment() -> TestResult {
    each_database("doc_04_chips_cap", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let acme = site.acme.clone();
        let first = key_of(&site.create(&mut ada, "Seen first").await?)?;
        let late = key_of(&site.create(&mut ada, "Named too late").await?)?;
        // The cap counts the issue IDs of a text: one after a thousand others is past it, and
        // is not looked up.
        let filler = vec!["NOPE-1"; FAR_PAST_THE_CAP].join(" ");
        let text = format!("{first} {filler} {late}");
        let page = text_in(&page_with(&mut ada, &acme, "Many", &text).await?, "id")?;
        let (keys, in_html) = chips_of(&mut ada, &acme, &page).await?;
        assert_eq!(keys, vec![first.clone()]);
        assert_eq!(in_html, 1);
        let written = ada
            .send(
                "POST",
                &format!("/api/v1/issues/{first}/comments"),
                Some(json!({"text": text})),
            )
            .await?;
        let html = ok(&written)?["html"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert_eq!(html.matches("data-kind=\"issue-id\"").count(), 1, "{html}");
        Ok(())
    })
    .await
}
