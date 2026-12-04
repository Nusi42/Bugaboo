//! What a person may do in the projects of a screen, read once (`/api/v1/me/project-permissions`,
//! PLAN-06, PRIV-13): only the person's own permissions, only in projects they see, and the same as
//! the project itself says. Every flow runs on SQLite and PostgreSQL.

use bb_app::access::StartingRole;
use bb_testing::{TestResult, each_database};
use serde_json::{Value, json};

use super::http::{Browser, rig_and_app};
use super::issues_site::{PROJECTS, Site, ok, text_in};

/// The route of the read.
const PERMISSIONS: &str = "/api/v1/me/project-permissions";

/// The permissions the answer gives for each project, by its ID.
async fn asked(browser: &mut Browser, projects: &[&str]) -> Result<Value, bb_testing::Failure> {
    let reply = browser
        .send(
            "GET",
            &format!("{PERMISSIONS}?projects={}", projects.join(",")),
            None,
        )
        .await?;
    Ok(ok(&reply)?.clone())
}

#[tokio::test]
async fn plan_06_the_permissions_read_answers_only_the_persons_own_for_every_starting_role()
-> TestResult {
    each_database("plan_06_me_permissions", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        // A project nobody but Ada has a role in.
        let secret = text_in(
            ok(&ada
                .send(
                    "POST",
                    PROJECTS,
                    Some(json!({"short_name": "SEC", "name": "Secret"})),
                )
                .await?)?,
            "id",
        )?;
        let nowhere = "01a24148-ed8f-7aa0-bdba-bc3934d2cc1e";
        for (at, role) in StartingRole::ALL.iter().copied().enumerate() {
            let (mut person, _) = site.person_in_acme(role, &format!("p{at}")).await?;
            let answer = asked(&mut person, &[&site.acme, &secret, nowhere]).await?;
            let detail = person
                .send("GET", &format!("{PROJECTS}/{}", site.acme), None)
                .await?;
            let projects = answer["projects"].as_array().ok_or("no projects")?;
            if detail.status.is_success() {
                // Only ACME, with what the project itself says the person may do there.
                assert_eq!(projects.len(), 1, "{role:?}: {answer}");
                assert_eq!(projects[0]["project"], site.acme.as_str());
                assert_eq!(
                    projects[0]["permissions"], detail.body["permissions"],
                    "{role:?}"
                );
                // Nothing but the project and the permissions: nobody else is named.
                let mut members: Vec<&String> = projects[0]
                    .as_object()
                    .ok_or("not an object")?
                    .keys()
                    .collect();
                members.sort();
                assert_eq!(members, ["permissions", "project"], "{role:?}");
            } else {
                // A role that does not see ACME learns nothing of it either.
                assert!(projects.is_empty(), "{role:?}: {answer}");
            }
        }
        // Ada sees both of her projects.
        let both = asked(&mut ada, &[&site.acme, &secret]).await?;
        assert_eq!(both["projects"].as_array().map(Vec::len), Some(2), "{both}");
        // A project that does not exist is left out like a hidden one (above); what is no ID at all
        // is refused.
        let bad = ada
            .send("GET", &format!("{PERMISSIONS}?projects=x"), None)
            .await?;
        assert_eq!(bad.code(), "request.invalid", "{}", bad.body);
        Ok(())
    })
    .await
}
