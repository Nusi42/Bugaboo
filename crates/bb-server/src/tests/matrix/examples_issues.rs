//! The example requests of the routes of issues and issue types (M3 WP-03).
//!
//! Every example that changes or reads one issue makes a new one first, reported by the
//! administrator of the matrix in the target project, so each actor who is let in works on an
//! issue of their own and nobody else's work gets in the way; and the actor, who reported none of
//! them, shows what the rules about other people's issues say (*See issues*, *Change issues*).

use bb_app::issues::{CreateIssue, CreateIssueType, DeleteIssue, IssueQuery, IssueTypesQuery};
use bb_core::issue::IssueIcon;
use bb_testing::Failure;
use serde_json::json;

use super::actors::Project;
use super::examples::Request;
use super::routes::Fixture;
use crate::sign_in_tests::rig::Rig;

/// The ID of the first issue type (*Bug*).
async fn a_type(fixture: &Fixture<'_>) -> Result<String, Failure> {
    let page = fixture
        .rig()
        .api()
        .issue_types(
            Rig::info(),
            IssueTypesQuery {
                session_token: fixture.admin_session().to_owned(),
                cursor: None,
                limit: 50,
                project: None,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    // *Task* uses the workflow *Simple*, where a many-changes example can set any status.
    page.items
        .iter()
        .find(|found| found.name == "Task")
        .map(|found| found.id.to_string())
        .ok_or_else(|| "the matrix has no issue type Task".into())
}

/// The version of an issue (for the routes that change it).
pub(super) async fn version_of(fixture: &Fixture<'_>, issue: &str) -> Result<i64, Failure> {
    Ok(fixture
        .rig()
        .api()
        .issue(
            Rig::info(),
            IssueQuery {
                session_token: fixture.admin_session().to_owned(),
                issue: issue.to_owned(),
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .issue
        .version)
}

/// A new issue in the target project, reported by the administrator of the matrix: its readable ID.
pub(super) async fn an_issue(fixture: &Fixture<'_>) -> Result<String, Failure> {
    a_planned_issue(fixture, None, None).await
}

/// The same with a *Start date* and the people it is assigned to: an issue the timeline gives a
/// bar.
pub(super) async fn a_planned_issue(
    fixture: &Fixture<'_>,
    start_date: Option<jiff::civil::Date>,
    assigned_to: Option<Vec<bb_core::id::UserId>>,
) -> Result<String, Failure> {
    let made = fixture
        .rig()
        .api()
        .create_issue(
            Rig::info(),
            CreateIssue {
                session_token: fixture.admin_session().to_owned(),
                project: fixture.project(Project::Target).to_string(),
                issue_type: a_type(fixture).await?.parse().map_err(|_| "no type ID")?,
                title: format!("Issue {}", fixture.next_number()),
                description: None,
                status: None,
                priority: None,
                assigned_to,
                start_date,
                due_date: None,
                estimated_time: None,
                fields: std::collections::BTreeMap::new(),
                parent: None,
                found_in_release: None,
                planned_for_release: None,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    Ok(made.key)
}

/// An issue type, created by the administrator of the matrix for the whole organization or in the
/// project: its ID.
async fn a_new_type(fixture: &Fixture<'_>, project: Option<String>) -> Result<String, Failure> {
    Ok(fixture
        .rig()
        .api()
        .create_issue_type(
            Rig::info(),
            CreateIssueType {
                session_token: fixture.admin_session().to_owned(),
                project,
                name: format!("Type {}", fixture.next_number()),
                icon: IssueIcon::Bug,
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value()
        .id
        .to_string())
}

/// An issue type created in the target project, the one that is there already if there is one: a
/// route that only reads takes the same type for every actor, so the matrix does not use up the room
/// of the project (`ISSUE_TYPES_MAX`).
async fn a_type_of_the_target(fixture: &Fixture<'_>) -> Result<String, Failure> {
    let target = fixture.project(Project::Target).to_string();
    let listed = fixture
        .rig()
        .api()
        .issue_types(
            Rig::info(),
            IssueTypesQuery {
                session_token: fixture.admin_session().to_owned(),
                cursor: None,
                limit: 100,
                project: Some(target.clone()),
            },
        )
        .await
        .map_err(|error| error.to_string())?
        .into_value();
    match listed.items.iter().find(|found| found.created_in.is_some()) {
        Some(found) => Ok(found.id.to_string()),
        None => a_new_type(fixture, Some(target)).await,
    }
}

/// The move of the dates of one issue of the target project.
async fn move_dates_request(fixture: &Fixture<'_>) -> Result<Request, Failure> {
    Ok((
        "POST",
        "/api/v1/issues/move-dates".into(),
        Some(json!({"issues": [{
            "issue": an_issue(fixture).await?,
            "version": 1,
            "start_date": "2026-11-03",
            "due_date": "2026-11-07"
        }]})),
    ))
}

pub(super) async fn issue_request(
    fixture: &Fixture<'_>,
    operation: &str,
) -> Result<Option<Request>, Failure> {
    let target = fixture.project(Project::Target).to_string();
    Ok(Some(match operation {
        "listIssueTypes" => ("GET", "/api/v1/issue-types".into(), None),
        "createIssueType" => (
            "POST",
            "/api/v1/issue-types".into(),
            Some(json!({
                "name": format!("Type {}", fixture.next_number()),
                "icon": "bug",
                "project": target,
            })),
        ),
        "changeIssueType" => (
            "PATCH",
            format!(
                "/api/v1/issue-types/{}",
                a_new_type(fixture, Some(target.clone())).await?
            ),
            Some(json!({"version": 1, "icon": "star"})),
        ),
        "listIssueTypeOffers" => (
            "GET",
            format!(
                "/api/v1/issue-types/{}/offers",
                a_type_of_the_target(fixture).await?
            ),
            None,
        ),
        "changeIssueTypeOffers" => (
            "PUT",
            format!(
                "/api/v1/issue-types/{}/offers",
                a_new_type(fixture, None).await?
            ),
            Some(json!({"version": 1, "changes": [{"project": target, "offered": false}]})),
        ),
        "listIssues" => ("GET", format!("/api/v1/projects/{target}/issues"), None),
        "listAssignablePeople" => (
            "GET",
            format!("/api/v1/projects/{target}/assignable-people"),
            None,
        ),
        "createIssue" => (
            "POST",
            format!("/api/v1/projects/{target}/issues"),
            Some(json!({"issue_type": a_type(fixture).await?, "title": "Made by the matrix"})),
        ),
        "getIssue" => (
            "GET",
            format!("/api/v1/issues/{}", an_issue(fixture).await?),
            None,
        ),
        "changeIssue" => (
            "PATCH",
            format!("/api/v1/issues/{}", an_issue(fixture).await?),
            Some(json!({"version": 1, "priority": "high"})),
        ),
        "moveDates" => move_dates_request(fixture).await?,
        "saveIssueDescription" => (
            "PUT",
            format!("/api/v1/issues/{}/description", an_issue(fixture).await?),
            Some(json!({
                "version": 1,
                "lock_token": super::examples_editing::NO_LOCK_TOKEN,
                "text": "Typed by the matrix"
            })),
        ),
        "deleteIssue" => (
            "DELETE",
            format!("/api/v1/issues/{}", an_issue(fixture).await?),
            None,
        ),
        "restoreIssue" => {
            // An issue that is in the trash, so a person who is let in takes it out.
            let key = an_issue(fixture).await?;
            fixture
                .rig()
                .api()
                .delete_issue(
                    Rig::info(),
                    DeleteIssue {
                        session_token: fixture.admin_session().to_owned(),
                        issue: key.clone(),
                        version: None,
                    },
                )
                .await
                .map_err(|error| error.to_string())?;
            ("POST", format!("/api/v1/issues/{key}/restore"), None)
        }
        _ => {
            return match search_request(operation) {
                Some(found) => Ok(Some(found)),
                None => super::examples_releases::release_request(fixture, operation).await,
            };
        }
    }))
}

/// The requests of the search routes, which need nothing of the fixture.
fn search_request(operation: &str) -> Option<Request> {
    Some(match operation {
        "searchIssues" => (
            "GET",
            "/api/v1/search/issues?q=priority%20is%20high".into(),
            None,
        ),
        "countSearchedIssues" => ("GET", "/api/v1/search/issues/count".into(), None),
        "groupSearchedIssues" => (
            "GET",
            "/api/v1/search/issues/groups?by=priority".into(),
            None,
        ),
        "totalSearchedIssues" => (
            "POST",
            "/api/v1/search/totals".into(),
            Some(serde_json::json!({"by": "priority", "sums": ["count", "estimated"]})),
        ),
        "listSearchFields" => ("GET", "/api/v1/search/fields".into(), None),
        "searchDocuments" => ("GET", "/api/v1/search/documents?q=matrix".into(), None),
        "listSearchNames" => (
            "GET",
            "/api/v1/search/names?kind=people&starting_with=a".into(),
            None,
        ),
        _ => return None,
    })
}
