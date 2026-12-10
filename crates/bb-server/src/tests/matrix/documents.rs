//! A restricted folder in the permission matrix (SEC-MATRIX, DOC-03, PRIV-13): every route of
//! documents, run on a folder, page, file or upload inside a folder restricted to one group, as a
//! project lead in that group (the member) and as a project lead in no group of it (the outsider).
//! The member is let in everywhere; the outsider is told on every route that what it names does not
//! exist. A list that belongs to something else, the *Documents* of an issue, tells the outsider
//! nothing of the restricted page when the page is left out of it, and counts as not there. The
//! lines of the record start with `restricted`. Beside it, the property test
//! `doc_03_nothing_tells_of_a_restricted_document` (`sign_in_tests`) tries random trees.

use axum::Router;
use bb_api::openapi::operations;
use bb_api_words::sec_matrix as words;
use bb_app::access::StartingRole;
use bb_testing::{Failure, TestDatabase};
use serde_json::{Value, json};

use super::examples_editing::NO_LOCK_TOKEN;
use super::record::{matches_the_repository_for, word};
use super::routes::{Expect, seen};
use crate::sign_in_tests::ai_mcp_rig::{Mcp, an_agent_with_a_key};
use crate::sign_in_tests::documents_http::{created, documents, upload};
use crate::sign_in_tests::documents_restricted_http::restrict;
use crate::sign_in_tests::http::Browser;
use crate::sign_in_tests::issues_site::{PROJECTS, Site, key_of, ok, text_in};

/// The words of the files the scene uploads.
const BYTES: &[u8] = b"Inside a restricted folder.";

/// What one route answered the member and the outsider.
pub(super) struct Answered {
    route: String,
    method: String,
    member: Expect,
    outsider: Expect,
    agent: Expect,
}

impl Answered {
    /// The line of the record.
    pub(super) fn line(&self) -> String {
        format!(
            "{}{} : {}={} {}={} {}={}",
            words::RESTRICTED_LINE,
            self.route,
            words::RESTRICTED_MEMBER,
            word(self.member),
            words::RESTRICTED_OUTSIDER,
            word(self.outsider),
            words::RESTRICTED_AGENT,
            word(self.agent),
        )
    }
}

/// The request of one call: its method, its address and its body, and a restricted document that
/// must not be named in an answer that lists the documents of something else.
type Request = (&'static str, String, Option<Value>, Option<String>);

/// The restricted folder of the scene, and Ada who makes what each route works on.
struct Scene<'a> {
    project: &'a str,
    folder: &'a str,
    /// The issue type of the issues the scene makes.
    issue_type: &'a str,
    numbers: std::cell::Cell<u32>,
}

impl Scene<'_> {
    fn next(&self) -> u32 {
        let number = self.numbers.get() + 1;
        self.numbers.set(number);
        number
    }

    /// A new page in the folder.
    async fn page(&self, ada: &mut Browser) -> Result<String, Failure> {
        let name = format!("Page {}", self.next());
        text_in(
            &created(ada, self.project, "page", &name, Some(self.folder)).await?,
            "id",
        )
    }

    /// A new issue of the project, by its readable ID.
    async fn issue(&self, ada: &mut Browser) -> Result<String, Failure> {
        let title = format!("Issue {}", self.next());
        let made = ada
            .send(
                "POST",
                &format!("{PROJECTS}/{}/issues", self.project),
                Some(json!({"issue_type": self.issue_type, "title": title})),
            )
            .await?;
        key_of(&made)
    }

    /// A new page in the folder that names `issue`.
    async fn page_naming(&self, ada: &mut Browser, issue: &str) -> Result<String, Failure> {
        let name = format!("Page {}", self.next());
        let body = json!({"kind": "page", "name": name, "folder": self.folder, "text": issue});
        let made = ada
            .send("POST", &documents(self.project), Some(body))
            .await?;
        text_in(ok(&made)?, "id")
    }

    /// A new file in the folder.
    async fn file(&self, ada: &mut Browser) -> Result<String, Failure> {
        let name = format!("file-{}.txt", self.next());
        let made = upload(
            ada,
            self.project,
            ("folder", Some(self.folder)),
            &name,
            BYTES,
            None,
        )
        .await?;
        text_in(ok(&made)?, "id")
    }

    /// A new file in the folder by Ada that `holder` locked for editing.
    async fn locked_file(&self, ada: &mut Browser, holder: Holder<'_>) -> Result<String, Failure> {
        let file = self.file(ada).await?;
        let lock = format!("{}/{file}/lock", documents(self.project));
        let locking = match holder {
            Holder::Ada => &mut *ada,
            Holder::Member(member) => member,
        };
        ok(&locking
            .send("POST", &lock, Some(json!({"version": 1})))
            .await?)?;
        Ok(file)
    }

    /// An upload of the member into the folder, with all its bytes.
    async fn upload_of(&self, member: &mut Browser) -> Result<String, Failure> {
        let base = documents(self.project);
        let started = member
            .send(
                "POST",
                &format!("{base}/uploads"),
                Some(json!({"name": format!("up-{}.txt", self.next()), "size": BYTES.len(), "folder": self.folder})),
            )
            .await?;
        let id = text_in(ok(&started)?, "id")?;
        ok(&member
            .send_bytes(
                "PUT",
                &format!("/api/v1/uploads/{id}?offset=0"),
                BYTES.to_vec(),
            )
            .await?)?;
        Ok(id)
    }

    /// The request of the trash list. What is in the trash is the page of the scene: an outsider is
    /// not told of it.
    async fn trash_request(&self, ada: &mut Browser, base: &str) -> Result<Request, Failure> {
        let page = self.page(ada).await?;
        ok(&ada.send("DELETE", &format!("{base}/{page}"), None).await?)?;
        Ok(("GET", format!("{base}/trash"), None, Some(page)))
    }

    /// The request of `route` for one call, made fresh: what it names was made for it.
    async fn request(
        &self,
        route: &str,
        (ada, member): (&mut Browser, &mut Browser),
    ) -> Result<Request, Failure> {
        let base = documents(self.project);
        if let Some(request) = self.link_request(route, ada, &base).await? {
            return Ok(request);
        }
        if let Some(request) = self.lock_request(route, (ada, &mut *member), &base).await? {
            return Ok(request);
        }
        if route == "listDocumentsTrash" {
            return self.trash_request(ada, &base).await;
        }
        let folder = self.folder;
        let (method, address, body) = match route {
            "listDocuments" => ("GET", format!("{base}?folder={folder}"), None),
            "getDocument" => ("GET", format!("{base}/{}", self.page(ada).await?), None),
            "listDocumentVersions" => (
                "GET",
                format!("{base}/{}/versions", self.page(ada).await?),
                None,
            ),
            "createDocument" => (
                "POST",
                base,
                Some(
                    json!({"kind": "page", "name": format!("New {}", self.next()), "folder": folder}),
                ),
            ),
            "changeDocument" => (
                "PATCH",
                format!("{base}/{}", self.page(ada).await?),
                Some(json!({"version": 1, "name": format!("Renamed {}", self.next())})),
            ),
            "savePage" => (
                "PUT",
                format!("{base}/{}/page", self.page(ada).await?),
                Some(json!({"version": 1, "lock_token": NO_LOCK_TOKEN, "text": "Typed"})),
            ),
            "deleteDocument" => ("DELETE", format!("{base}/{}", self.page(ada).await?), None),
            "restoreDocument" => {
                let page = self.page(ada).await?;
                ok(&ada.send("DELETE", &format!("{base}/{page}"), None).await?)?;
                ("POST", format!("{base}/{page}/restore"), None)
            }
            "restrictDocument" => (
                "PUT",
                format!("{base}/{}/restriction", self.page(ada).await?),
                Some(json!({"version": 1, "groups": []})),
            ),
            "startDocumentUpload" => (
                "POST",
                format!("{base}/uploads"),
                Some(json!({"name": "a.txt", "size": BYTES.len(), "folder": folder})),
            ),
            "finishDocumentUpload" => (
                "POST",
                format!(
                    "/api/v1/document-uploads/{}/finish",
                    self.upload_of(member).await?
                ),
                Some(json!({})),
            ),
            "downloadDocumentFile" => {
                let file = self.file(ada).await?;
                let seen = ok(&member.send("GET", &format!("{base}/{file}"), None).await?)?.clone();
                let link = seen["file"]["download_url"]
                    .as_str()
                    .ok_or("the member gets no link")?;
                ("GET", link.to_owned(), None)
            }
            "compareDocumentVersions" => (
                "GET",
                format!("{base}/{}/compare?from=1&to=1", self.page(ada).await?),
                None,
            ),
            "restoreDocumentVersion" => (
                "POST",
                format!("{base}/{}/versions/1/restore", self.file(ada).await?),
                Some(json!({"version": 1})),
            ),
            // The newest version is never deleted: a person who may gets that answer.
            "deleteDocumentVersion" => (
                "DELETE",
                format!("{base}/{}/versions/1", self.page(ada).await?),
                None,
            ),
            other => return Err(format!("{other}: no request of a restricted folder").into()),
        };
        Ok((method, address, body, None))
    }

    /// The request of a route of the lock of a file, if `route` is one.
    async fn lock_request(
        &self,
        route: &str,
        (ada, member): (&mut Browser, &mut Browser),
        base: &str,
    ) -> Result<Option<Request>, Failure> {
        let (method, address, body) = match route {
            "lockDocumentFile" => (
                "POST",
                format!("{base}/{}/lock", self.file(ada).await?),
                Some(json!({"version": 1})),
            ),
            "unlockDocumentFile" => (
                "DELETE",
                // The member's own lock: what refuses their agent is that it is an agent.
                format!(
                    "{base}/{}/lock",
                    self.locked_file(ada, Holder::Member(member)).await?
                ),
                None,
            ),
            "askToFinishDocumentFile" => (
                "POST",
                format!(
                    "{base}/{}/lock/ask-to-finish",
                    self.locked_file(ada, Holder::Ada).await?
                ),
                None,
            ),
            _ => return Ok(None),
        };
        Ok(Some((method, address, body, None)))
    }

    /// The request of a route of the links and follows of documents, if `route` is one.
    async fn link_request(
        &self,
        route: &str,
        ada: &mut Browser,
        base: &str,
    ) -> Result<Option<Request>, Failure> {
        Ok(Some(match route {
            "listDocumentIssues" => {
                let page = self.page(ada).await?;
                ("GET", format!("{base}/{page}/issues"), None, None)
            }
            "listIssueDocuments" => {
                let issue = self.issue(ada).await?;
                let page = self.page_naming(ada, &issue).await?;
                let address = format!("/api/v1/issues/{issue}/documents");
                ("GET", address, None, Some(page))
            }
            "linkDocumentIssue" | "unlinkDocumentIssue" => {
                let (page, issue) = (self.page(ada).await?, self.issue(ada).await?);
                let method = if route == "linkDocumentIssue" {
                    "PUT"
                } else {
                    "DELETE"
                };
                (method, format!("{base}/{page}/issues/{issue}"), None, None)
            }
            "followDocument" | "unfollowDocument" => {
                let page = self.page(ada).await?;
                let method = if route == "followDocument" {
                    "PUT"
                } else {
                    "DELETE"
                };
                (method, format!("{base}/{page}/follow"), None, None)
            }
            _ => return Ok(None),
        }))
    }
}

/// Who asks a route of the matrix of a restricted folder.
enum Asker<'a> {
    /// The member, with their session.
    Member,
    /// The outsider, with their session.
    Outsider(&'a mut Browser),
    /// The agent of the member, with its key.
    Agent(&'a str),
}

/// Who holds the lock of a file made for a request.
enum Holder<'a> {
    Ada,
    Member(&'a mut Browser),
}

/// What `route`, made fresh, answers the one who asks.
async fn ask(
    scene: &Scene<'_>,
    route: &str,
    (ada, member): (&mut Browser, &mut Browser),
    asker: Asker<'_>,
) -> Result<Expect, Failure> {
    let (method, address, body, hidden) = scene.request(route, (ada, &mut *member)).await?;
    let reply = match asker {
        Asker::Member => member.send(method, &address, body).await?,
        Asker::Outsider(outsider) => outsider.send(method, &address, body).await?,
        Asker::Agent(key) => member.script(method, &address, body, key).await?,
    };
    Ok(match (seen(&reply), hidden) {
        (Expect::Allowed, Some(document)) if !reply.body.to_string().contains(&document) => {
            Expect::NotFound
        }
        (said, _) => said,
    })
}

/// Every route of documents for the member and the outsider of a restricted folder.
///
/// # Errors
/// The server answers something the scene does not expect.
pub(super) async fn run(db: &TestDatabase) -> Result<Vec<Answered>, Failure> {
    let (rig, app): (_, Router) = Mcp::start(db).await?;
    let (site, mut ada) = Site::start(&rig, &app).await?;
    let design = site.org.group("Design").await?;
    site.org.add_to_group(design, site.org.admin.id).await?;
    let (mut member, member_id) = site
        .person_in_acme(StartingRole::ProjectLead, "member")
        .await?;
    site.org.add_to_group(design, member_id).await?;
    let (mut outsider, _) = site
        .person_in_acme(StartingRole::ProjectLead, "outsider")
        .await?;
    let folder = text_in(
        &created(&mut ada, &site.acme, "folder", "Restricted", None).await?,
        "id",
    )?;
    ok(&restrict(&mut ada, &site.acme, &folder, 1, &[design], false).await?)?;
    let scene = Scene {
        project: &site.acme,
        folder: &folder,
        issue_type: &site.kind,
        numbers: std::cell::Cell::new(0),
    };
    // An agent of the member that took an issue of ACME: its attempt runs, and its person may
    // change documents there.
    let worked_on = scene.issue(&mut ada).await?;
    let (_, agent) =
        an_agent_with_a_key(&mut member, "Agent of the folder", Some(&worked_on)).await?;
    let taken = Mcp::new(&app)
        .post(
            Some(&agent),
            json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": "take", "arguments": {"issue": worked_on} },
            }),
        )
        .await?;
    if taken.json["result"]["isError"] == json!(true) {
        return Err("the agent could not take its issue".into());
    }
    let mut answered = Vec::new();
    for route in operations()
        .iter()
        .filter(|route| words::is_document_route(&route.path))
    {
        let member_said = ask(&scene, &route.id, (&mut ada, &mut member), Asker::Member).await?;
        let outsider_said = ask(
            &scene,
            &route.id,
            (&mut ada, &mut member),
            Asker::Outsider(&mut outsider),
        )
        .await?;
        let agent_said = ask(
            &scene,
            &route.id,
            (&mut ada, &mut member),
            Asker::Agent(&agent),
        )
        .await?;
        answered.push(Answered {
            route: route.id.clone(),
            method: route.method.to_string(),
            member: member_said,
            outsider: outsider_said,
            agent: agent_said,
        });
    }
    Ok(answered)
}

#[tokio::test]
async fn sec_01_a_restricted_folder_lets_its_member_in_and_is_not_there_for_an_outsider()
-> bb_testing::TestResult {
    bb_testing::each_database("sec_matrix_restricted", async |db| {
        let answered = run(db).await?;
        assert!(answered.len() >= 12, "the routes of documents");
        for each in &answered {
            assert_eq!(each.member, Expect::Allowed, "{}", each.line());
            assert_eq!(each.outsider, Expect::NotFound, "{}", each.line());
            // An agent changes no document on the routes, whatever its person may.
            if each.method != "GET" {
                assert_ne!(each.agent, Expect::Allowed, "{}", each.line());
            }
        }
        let lines: Vec<String> = answered.iter().map(Answered::line).collect();
        matches_the_repository_for(words::RESTRICTED_LINE, &lines)
    })
    .await
}
