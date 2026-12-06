//! The property test of restricted documents (DOC-03, PRIV-13, SEC-MATRIX; ADR-0051, decision 7),
//! on SQLite and PostgreSQL: random trees of folders, pages and files with random restrictions,
//! read by people in random groups. Every answer a reader gets is the answer for the tree with the
//! hidden folders and documents taken out: each folder lists exactly what the administrator, who
//! sees everything, finds there minus what is hidden, in the same order and with the same values;
//! each seen folder or document reads the same; and every route that names a hidden one answers
//! as for an address that names nothing.
//!
//! The deterministic cases run on every build; a few more with a fresh seed each time. Names are
//! unique among all siblings, so a person who may change documents could learn of a hidden name by
//! typing it exactly (`document.name-taken`); that edge is accepted and written down in
//! architecture §12 (*Documents*), and the test does not try names.

use std::collections::BTreeSet;

use axum::http::StatusCode;
use bb_app::access::StartingRole;
use bb_core::id::GroupId;
use bb_testing::{Failure, TestResult, each_database};
use proptest::prelude::*;
use proptest::strategy::ValueTree as _;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use super::documents_http::{created, documents, get, upload};
use super::documents_restricted_http::restrict;
use super::http::{Browser, rig_and_app};
use super::issues_site::{PROJECTS, Site, ok, text_in};

/// How many groups the trees choose from.
const GROUPS: usize = 3;
/// How many trees each database gets from the fixed seed, and how many from a fresh one.
const FIXED_CASES: usize = 6;
const FRESH_CASES: usize = 2;
/// An address no folder or document has.
const NOWHERE: &str = "ZZZZZZZZ";
/// The groups each reader is in, by number.
const READERS: [&[usize]; 4] = [&[], &[0], &[1], &[0, 2]];

/// What a node of a random tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Folder,
    Page,
    File,
}

/// One node: what it is, the earlier node it sits in (a folder, or the top), and the groups it is
/// restricted to (none: not restricted).
#[derive(Clone, Debug)]
struct Node {
    kind: Kind,
    parent: Option<usize>,
    groups: BTreeSet<usize>,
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
fn seen(nodes: &[Node], at: usize, groups: &BTreeSet<usize>) -> bool {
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

/// The status and code of every read of `id`, for the comparison with an address of nothing.
async fn reads_of(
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
    let nothing = reads_of(reader, project, NOWHERE).await?;
    for (at, id) in ids.iter().enumerate() {
        if visible[at] {
            let theirs = ok(&get(reader, project, id).await?)?.clone();
            let all = ok(&get(ada, project, id).await?)?.clone();
            assert_eq!(shared(&theirs), shared(&all), "node {at} for {groups:?}");
        } else {
            assert_eq!(
                reads_of(reader, project, id).await?,
                nothing,
                "the hidden node {at} for {groups:?}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn doc_03_nothing_tells_of_a_restricted_document() -> TestResult {
    each_database("doc_03_property", async |db| {
        let (rig, app) = rig_and_app(db).await?;
        let (site, mut ada) = Site::start(&rig, &app).await?;
        let mut groups = Vec::new();
        for number in 0..GROUPS {
            let group = site.org.group(&format!("Group {number}")).await?;
            site.org.add_to_group(group, site.org.admin.id).await?;
            groups.push(group);
        }
        let mut readers = Vec::new();
        for (number, member_of) in READERS.iter().enumerate() {
            let (browser, id) = site
                .person(StartingRole::Viewer, &format!("reader{number}"))
                .await?;
            for group in *member_of {
                site.org.add_to_group(groups[*group], id).await?;
            }
            readers.push((browser, member_of.iter().copied().collect::<BTreeSet<_>>()));
        }
        let mut fixed = TestRunner::deterministic();
        let mut fresh = TestRunner::default();
        let mut cases = Vec::new();
        for _ in 0..FIXED_CASES {
            cases.push(
                tree()
                    .new_tree(&mut fixed)
                    .map_err(|why| why.to_string())?
                    .current(),
            );
        }
        for _ in 0..FRESH_CASES {
            cases.push(
                tree()
                    .new_tree(&mut fresh)
                    .map_err(|why| why.to_string())?
                    .current(),
            );
        }
        for (round, nodes) in cases.iter().enumerate() {
            let (project, ids) = create_tree(&mut ada, &groups, (nodes, round)).await?;
            for (reader, member_of) in &mut readers {
                compare((&mut ada, reader), member_of, (&project, nodes, &ids))
                    .await
                    .map_err(|failure| format!("{failure} in the tree {nodes:?}"))?;
            }
        }
        Ok(())
    })
    .await
}
