//! The property test of restricted documents (DOC-03, PRIV-13, SEC-MATRIX; ADR-0051, decision 7),
//! on SQLite and PostgreSQL: random trees of folders, pages and files with random restrictions,
//! read by people in random groups. Every answer a reader gets is the answer for the tree with the
//! hidden folders and documents taken out: each folder lists exactly what the administrator, who
//! sees everything, finds there minus what is hidden, in the same order and with the same values;
//! each seen folder or document reads the same; and every route that names a hidden one answers
//! as for an address that names nothing.
//!
//! After the tree is made, random steps change it before the readers look: a node moves to another
//! folder, a folder goes into the trash and comes back, a restricted folder or document gets other
//! groups after what is inside was restricted, and a reader joins or leaves a group. Besides the
//! reads, each reader tries a change (a rename on a version that is not the one stored), which for
//! a hidden node answers as for an address that names nothing.
//!
//! The deterministic cases run on every build, and as many with a fresh seed as
//! `BB_DOC_03_FRESH_CASES` says (16 when it says nothing). Names are
//! unique among all siblings, so a person who may change documents could learn of a hidden name by
//! typing it exactly (`document.name-taken`); that edge is accepted and written down in
//! architecture §12 (*Documents*), and the test does not try names.

use std::collections::BTreeSet;

use axum::http::StatusCode;
use bb_api::LimitsConfig;
use bb_app::access::StartingRole;
use bb_core::id::{GroupId, UserId};
use bb_testing::{Failure, TestResult, each_database};
use proptest::prelude::*;
use proptest::strategy::ValueTree as _;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use super::documents_http::{created, documents, get, upload};
use super::documents_restricted_http::restrict;
use super::http::Browser;
use super::issues_site::{PROJECTS, Site, ok, text_in};
use super::rig::{Rig, Tries};
use super::status::app_with_probe_and_limits;

/// How many groups the trees choose from.
const GROUPS: usize = 3;
/// How many trees each database gets from the fixed seed.
const FIXED_CASES: usize = 6;
/// The variable that says how many trees with a fresh seed each database gets, and how many when it
/// says nothing.
const FRESH_CASES_VARIABLE: &str = "BB_DOC_03_FRESH_CASES";
const FRESH_CASES: usize = 16;
/// A version no folder or document has, for the change each reader tries.
const NO_SUCH_VERSION: i64 = 999_999;
/// An address no folder or document has.
const NOWHERE: &str = "ZZZZZZZZ";
/// The groups each reader is in, by number.
const READERS: [&[usize]; 4] = [&[], &[0], &[1], &[0, 2]];

/// What a node of a random tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Folder,
    Page,
    File,
}

/// One node: what it is, the earlier node it sits in (a folder, or the top), and the groups it is
/// restricted to (none: not restricted).
#[derive(Clone, Debug)]
pub(super) struct Node {
    pub(super) kind: Kind,
    pub(super) parent: Option<usize>,
    pub(super) groups: BTreeSet<usize>,
}

/// A step that changes the tree after it was made, by the administrator unless it says otherwise.
#[derive(Clone, Debug)]
pub(super) enum Step {
    /// The node moves into the folder (none: the top); skipped where a folder would go into itself.
    Move(usize, Option<usize>),
    /// The folder goes into the trash and comes back.
    TrashAndRestore(usize),
    /// The restricted node gets these groups, kept to those of the folders above it; none takes
    /// the restriction away.
    Regroup(usize, BTreeSet<usize>),
    /// The reader joins the group, or leaves it.
    Membership(usize, usize),
}

/// A random tree and the steps that change it.
#[derive(Clone, Debug)]
pub(super) struct Case {
    nodes: Vec<Node>,
    steps: Vec<Step>,
}

fn case() -> impl Strategy<Value = Case> {
    (
        tree(),
        prop::collection::vec(
            (
                0..4_u8,
                any::<prop::sample::Index>(),
                any::<prop::sample::Index>(),
                any::<bool>(),
                prop::collection::btree_set(0..GROUPS, 0..=GROUPS),
            ),
            0..5,
        ),
    )
        .prop_map(|(nodes, drawn)| {
            let size = nodes.len();
            let steps = drawn
                .into_iter()
                .map(|(kind, one, other, to_top, groups)| match kind {
                    0 => Step::Move(one.index(size), (!to_top).then(|| other.index(size))),
                    1 => Step::TrashAndRestore(one.index(size)),
                    2 => Step::Regroup(one.index(size), groups),
                    _ => Step::Membership(one.index(READERS.len()), other.index(GROUPS)),
                })
                .collect();
            Case { nodes, steps }
        })
}

/// Whether `node` is `folder` or lies inside it.
fn is_within(nodes: &[Node], node: usize, folder: usize) -> bool {
    let mut walk = Some(node);
    while let Some(here) = walk {
        if here == folder {
            return true;
        }
        walk = nodes[here].parent;
    }
    false
}

/// A random tree: each node sits in an earlier folder or at the top, and a restriction keeps only
/// the groups of every restricted folder above it (a wider one is refused, ADR-0051, decision 6).
fn tree() -> impl Strategy<Value = Vec<Node>> {
    (1_usize..9).prop_flat_map(|size| {
        prop::collection::vec(
            (
                prop_oneof![Just(Kind::Folder), Just(Kind::Page), Just(Kind::File)],
                any::<prop::sample::Index>(),
                any::<bool>(),
                prop::collection::btree_set(0..GROUPS, 0..=GROUPS),
            ),
            size,
        )
        .prop_map(|drawn| {
            let mut nodes: Vec<Node> = Vec::new();
            for (kind, at, at_top, wanted) in drawn {
                let folders: Vec<usize> = (0..nodes.len())
                    .filter(|each| nodes[*each].kind == Kind::Folder)
                    .collect();
                let parent =
                    (!at_top && !folders.is_empty()).then(|| folders[at.index(folders.len())]);
                let allowed = allowed_at(&nodes, parent);
                let groups = match allowed {
                    Some(allowed) => wanted.intersection(&allowed).copied().collect(),
                    None => wanted,
                };
                nodes.push(Node {
                    kind,
                    parent,
                    groups,
                });
            }
            nodes
        })
    })
}

/// The groups every restricted folder from `parent` up has; none when none is restricted.
fn allowed_at(nodes: &[Node], parent: Option<usize>) -> Option<BTreeSet<usize>> {
    let mut allowed: Option<BTreeSet<usize>> = None;
    let mut at = parent;
    while let Some(here) = at {
        if !nodes[here].groups.is_empty() {
            allowed = Some(match allowed {
                None => nodes[here].groups.clone(),
                Some(before) => before.intersection(&nodes[here].groups).copied().collect(),
            });
        }
        at = nodes[here].parent;
    }
    allowed
}

/// Whether a reader in `groups` sees node `at`: the rule written plainly, walking up.
pub(super) fn seen(nodes: &[Node], at: usize, groups: &BTreeSet<usize>) -> bool {
    let mut walk = Some(at);
    while let Some(here) = walk {
        if !nodes[here].groups.is_empty() && nodes[here].groups.is_disjoint(groups) {
            return false;
        }
        walk = nodes[here].parent;
    }
    true
}

/// The members of a folder or document that are the same for every reader who sees it.
fn shared(item: &Value) -> Value {
    json!([
        item["id"],
        item["kind"],
        item["name"],
        item["folder"],
        item["version"],
        item["changed_at"],
        item["note"],
        item["page"]["text"],
        item["file"]["name"],
        json!(item["restriction"]["own"].is_object()),
        item["restriction"]["own"]["kept_from_ai"],
        item["restriction"]["restricted_above"],
        item["in_trash"],
    ])
}

/// What a folder (none: the top) holds, as the reader is given it.
async fn listed(
    browser: &mut Browser,
    project: &str,
    folder: Option<&str>,
) -> Result<Vec<Value>, Failure> {
    let path = match folder {
        Some(folder) => format!("{}?folder={folder}&limit=100", documents(project)),
        None => format!("{}?limit=100", documents(project)),
    };
    Ok(ok(&browser.send("GET", &path, None).await?)?["items"]
        .as_array()
        .cloned()
        .unwrap_or_default())
}

/// The status and code of every read of `id`, and of a change on a version that is not stored, for
/// the comparison with an address of nothing.
async fn answers_of(
    browser: &mut Browser,
    project: &str,
    id: &str,
) -> Result<Vec<(StatusCode, String)>, Failure> {
    let base = documents(project);
    let mut answers = Vec::new();
    for path in [
        format!("{base}/{id}"),
        format!("{base}/{id}/versions"),
        format!("{base}?folder={id}"),
    ] {
        let reply = browser.send("GET", &path, None).await?;
        answers.push((reply.status, reply.code().to_owned()));
    }
    let renamed = browser
        .send(
            "PATCH",
            &format!("{base}/{id}"),
            Some(json!({"version": NO_SUCH_VERSION, "name": "Other"})),
        )
        .await?;
    answers.push((renamed.status, renamed.code().to_owned()));
    Ok(answers)
}

/// Creates the tree in a new project as the administrator; the project and each node's address.
async fn create_tree(
    ada: &mut Browser,
    groups: &[GroupId],
    (nodes, round): (&[Node], usize),
) -> Result<(String, Vec<String>), Failure> {
    let short = format!("R{}", char::from(b'A' + u8::try_from(round % 26)?));
    let project = text_in(
        ok(&ada
            .send(
                "POST",
                PROJECTS,
                Some(json!({"short_name": format!("{short}{}", round / 26), "name": short})),
            )
            .await?)?,
        "id",
    )?;
    let mut ids: Vec<String> = Vec::new();
    for (number, node) in nodes.iter().enumerate() {
        let parent = node.parent.map(|parent| ids[parent].clone());
        let name = format!("Node {number}");
        let made = match node.kind {
            Kind::Folder => created(ada, &project, "folder", &name, parent.as_deref()).await?,
            Kind::Page => created(ada, &project, "page", &name, parent.as_deref()).await?,
            Kind::File => ok(&upload(
                ada,
                &project,
                ("folder", parent.as_deref()),
                &format!("{name}.txt"),
                b"Words.",
                None,
            )
            .await?)?
            .clone(),
        };
        let id = text_in(&made, "id")?;
        if !node.groups.is_empty() {
            let chosen: Vec<GroupId> = node.groups.iter().map(|group| groups[*group]).collect();
            let version = made["version"].as_i64().ok_or("no version")?;
            ok(&restrict(ada, &project, &id, version, &chosen, false).await?)?;
        }
        ids.push(id);
    }
    Ok((project, ids))
}

/// A reader: their browser, who they are, and the groups they are in, by number.
pub(super) struct Reader {
    pub(super) browser: Browser,
    id: UserId,
    pub(super) groups: BTreeSet<usize>,
}

/// The version of a folder or document now, as the administrator reads it.
async fn version_now(ada: &mut Browser, project: &str, id: &str) -> Result<i64, Failure> {
    ok(&get(ada, project, id).await?)?["version"]
        .as_i64()
        .ok_or_else(|| "no version".into())
}

/// Takes one step on the tree of `project` and keeps `nodes` (and the readers' groups) as the
/// server now has them.
async fn take_step(
    (site, ada, groups): (&Site<'_>, &mut Browser, &[GroupId]),
    (project, nodes, ids): (&str, &mut [Node], &[String]),
    readers: &mut [Reader],
    step: &Step,
) -> Result<(), Failure> {
    let base = documents(project);
    match step {
        Step::Move(node, folder) => {
            let folder = folder.filter(|folder| nodes[*folder].kind == Kind::Folder);
            if folder.is_some_and(|folder| is_within(nodes, folder, *node)) {
                return Ok(());
            }
            let version = version_now(ada, project, &ids[*node]).await?;
            ok(&ada
                .send(
                    "PATCH",
                    &format!("{base}/{}", ids[*node]),
                    Some(json!({"version": version, "folder": folder.map(|at| ids[at].clone())})),
                )
                .await?)?;
            nodes[*node].parent = folder;
        }
        Step::TrashAndRestore(folder) => {
            if nodes[*folder].kind != Kind::Folder {
                return Ok(());
            }
            let id = &ids[*folder];
            ok(&ada.send("DELETE", &format!("{base}/{id}"), None).await?)?;
            ok(&ada
                .send("POST", &format!("{base}/{id}/restore"), None)
                .await?)?;
        }
        Step::Regroup(node, wanted) => {
            if nodes[*node].groups.is_empty() {
                return Ok(());
            }
            let chosen: BTreeSet<usize> = match allowed_at(nodes, nodes[*node].parent) {
                Some(allowed) => wanted.intersection(&allowed).copied().collect(),
                None => wanted.clone(),
            };
            let ids_of: Vec<GroupId> = chosen.iter().map(|group| groups[*group]).collect();
            let version = version_now(ada, project, &ids[*node]).await?;
            ok(&restrict(ada, project, &ids[*node], version, &ids_of, false).await?)?;
            nodes[*node].groups = chosen;
        }
        Step::Membership(reader, group) => {
            let reader = &mut readers[*reader];
            if reader.groups.remove(group) {
                site.org
                    .remove_from_group(groups[*group], reader.id)
                    .await?;
            } else {
                site.org.add_to_group(groups[*group], reader.id).await?;
                reader.groups.insert(*group);
            }
        }
    }
    Ok(())
}

/// Every answer of one reader against the tree with the hidden nodes taken out.
async fn compare(
    (ada, reader): (&mut Browser, &mut Browser),
    groups: &BTreeSet<usize>,
    (project, nodes, ids): (&str, &[Node], &[String]),
) -> Result<(), Failure> {
    let visible: Vec<bool> = (0..nodes.len()).map(|at| seen(nodes, at, groups)).collect();
    let hidden_ids: BTreeSet<&str> = ids
        .iter()
        .zip(&visible)
        .filter(|(_, seen)| !**seen)
        .map(|(id, _)| id.as_str())
        .collect();
    let folders = std::iter::once(None).chain(
        nodes
            .iter()
            .enumerate()
            .filter(|(at, node)| node.kind == Kind::Folder && visible[*at])
            .map(|(at, _)| Some(ids[at].as_str())),
    );
    for folder in folders {
        let everything = listed(ada, project, folder).await?;
        let expected: Vec<Value> = everything
            .iter()
            .filter(|item| {
                !item["id"]
                    .as_str()
                    .is_some_and(|id| hidden_ids.contains(id))
            })
            .cloned()
            .collect();
        let got = listed(reader, project, folder).await?;
        assert_eq!(got, expected, "the folder {folder:?} for {groups:?}");
    }
    let nothing = answers_of(reader, project, NOWHERE).await?;
    for (at, id) in ids.iter().enumerate() {
        if visible[at] {
            let theirs = ok(&get(reader, project, id).await?)?.clone();
            let all = ok(&get(ada, project, id).await?)?.clone();
            assert_eq!(shared(&theirs), shared(&all), "node {at} for {groups:?}");
            let renamed = reader
                .send(
                    "PATCH",
                    &format!("{}/{id}", documents(project)),
                    Some(json!({"version": NO_SUCH_VERSION, "name": "Other"})),
                )
                .await?;
            assert_eq!(
                renamed.code(),
                "edit.version-changed",
                "node {at} for {groups:?}"
            );
        } else {
            assert_eq!(
                answers_of(reader, project, id).await?,
                nothing,
                "the hidden node {at} for {groups:?}"
            );
        }
    }
    Ok(())
}

/// The organization of the property tests of restricted documents, with Ada signed in: the groups
/// the trees choose from, the readers in their groups, and the random trees with their steps, the
/// deterministic ones and as many fresh ones as `BB_DOC_03_FRESH_CASES` says.
pub(super) struct Forest {
    pub(super) groups: Vec<GroupId>,
    pub(super) readers: Vec<Reader>,
    pub(super) cases: Vec<Case>,
}

impl Forest {
    /// The groups, the readers and the cases, made in the organization of `site`.
    pub(super) async fn start(site: &Site<'_>) -> Result<Self, Failure> {
        let mut groups = Vec::new();
        for number in 0..GROUPS {
            let group = site.org.group(&format!("Group {number}")).await?;
            site.org.add_to_group(group, site.org.admin.id).await?;
            groups.push(group);
        }
        let mut readers = Vec::new();
        for (number, member_of) in READERS.iter().enumerate() {
            let (browser, id) = site
                .person(StartingRole::TeamMember, &format!("reader{number}"))
                .await?;
            for group in *member_of {
                site.org.add_to_group(groups[*group], id).await?;
            }
            readers.push(Reader {
                browser,
                id,
                groups: member_of.iter().copied().collect(),
            });
        }
        let fresh_cases = std::env::var(FRESH_CASES_VARIABLE)
            .ok()
            .and_then(|text| text.parse().ok())
            .unwrap_or(FRESH_CASES);
        let mut fixed = TestRunner::deterministic();
        let mut fresh = TestRunner::default();
        let mut cases = Vec::new();
        for runner in
            std::iter::repeat_n(true, FIXED_CASES).chain(std::iter::repeat_n(false, fresh_cases))
        {
            let runner = if runner { &mut fixed } else { &mut fresh };
            cases.push(
                case()
                    .new_tree(runner)
                    .map_err(|why| why.to_string())?
                    .current(),
            );
        }
        Ok(Self {
            groups,
            readers,
            cases,
        })
    }

    /// The tree of case `round` made in a new project as Ada, with its steps taken: the project,
    /// the nodes as the server now has them, and each node's address (named `Node <number>`).
    pub(super) async fn grow(
        &mut self,
        (site, ada): (&Site<'_>, &mut Browser),
        round: usize,
    ) -> Result<(String, Vec<Node>, Vec<String>), Failure> {
        let Case { mut nodes, steps } = self.cases[round].clone();
        let (project, ids) = create_tree(ada, &self.groups, (&nodes, round)).await?;
        for step in &steps {
            take_step(
                (site, ada, &self.groups),
                (&project, &mut nodes, &ids),
                &mut self.readers,
                step,
            )
            .await
            .map_err(|failure| format!("{failure} at {step:?} in {nodes:?}"))?;
        }
        Ok((project, nodes, ids))
    }
}

/// A rig and an app that take many requests and searches in a minute from one network and one
/// person: the limits of a network and of searches are not what the property tests try.
pub(super) async fn rig_for_many_requests(
    db: &bb_testing::TestDatabase,
) -> Result<(Rig, axum::Router), Failure> {
    let rig = Rig::start_with(db, Tries::Default).await?;
    let limits = LimitsConfig {
        requests_per_minute: u32::MAX,
        searches_per_minute: u32::MAX,
        ..LimitsConfig::default()
    };
    let app = app_with_probe_and_limits(&rig, None, limits);
    Ok((rig, app))
}

#[tokio::test]
async fn doc_03_nothing_tells_of_a_restricted_document() -> TestResult {
    each_database("doc_03_property", async |db| {
        let (rig, app) = rig_for_many_requests(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let mut forest = Forest::start(&site).await?;
        for round in 0..forest.cases.len() {
            let (project, nodes, ids) = forest.grow((&site, &mut ada), round).await?;
            let steps = forest.cases[round].steps.clone();
            for reader in &mut forest.readers {
                compare(
                    (&mut ada, &mut reader.browser),
                    &reader.groups,
                    (&project, &nodes, &ids),
                )
                .await
                .map_err(|failure| format!("{failure} in {nodes:?} after {steps:?}"))?;
            }
        }
        Ok(())
    })
    .await
}
