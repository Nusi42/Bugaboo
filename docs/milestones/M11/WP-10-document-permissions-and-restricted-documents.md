# WP-10 — Document permissions and restricted documents

**Wave 2 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Opus (the policy engine, a property test of no leak, the permission matrix)
**Features:** DOC-03 (owner). ADR-0051 (WP-02), ADR-0004, ADR-0025; answers M11-Q1, Q2. Follow-up M10-F206.

## Goal

Documents follow the permissions of their project, and a folder or a document can be *Restricted* to chosen groups: only people in one of them, who also hold the permission in the project, see it and what is inside. A restriction narrows only. Everywhere a document could show (the tree, a page, a file, a version, a link on an issue, a chip, a search hit, an answer of the assistant) one rule decides, and outside the groups nothing tells that it exists.

## Where

- **Owns:** the rule of sight of a document in `crates/bb-policy/` (step 9 of the evaluation, *Visibility*, grows by documents: architecture §7) and its SQL condition in `bb-store` (one condition, as `sight_condition` is for issues), the restriction of a folder and a document in `crates/bb-app/src/documents/` (set, change, remove; inherited by what is inside), migration **78** (`m0078_restricted_documents.rs`: the groups of a restricted folder or document), the route of *Restricted*, SEC-MATRIX's document rows and its new property tests (`crates/bb-server/src/tests/matrix/`), the leftover of M10-F206 (the matrix counts only the answers that are allowed as allowed; a `request.invalid` built wrong is fixed in the matrix, a route that needs a decision gets one).
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, `router.rs`, the matrix's route table, `messages/en.json`.
- **Does not touch:** the screens (WP-16 draws *Restricted*), restricted issues (SEC-05, M12; the same rule is written so that issues can use it, but no issue is restricted).

## What is decided

- **Narrow only** (M11-Q1, answered 2026-12-04). A document is seen when the person holds *See documents* in its project and, for every restricted folder above it and for the document itself, is in one of its groups. Changing, deleting and managing versions need their permission and the same sight. Nothing on a folder gives more than the project.
- **Inherited:** a restriction on a folder holds for everything inside, at any depth; a sub-folder may be restricted further (its groups must be among the groups of the folder above, or the restriction is refused with the reason). Moving a document into a restricted folder makes it restricted; moving it out keeps its own restriction only.
- **Who sets it** (M11-Q2, answered 2026-12-04): a person who may *Decide who has which role* in the project, and who sees the folder. Setting it is an event; removing the last group removes the restriction. The security log records it.
- **One rule, everywhere:** the tree, a page, a file and its download, a version, a link of a document and an issue, a chip, the search, the tools of AI and the walk of *Download my data* call the one condition; a reviewer finds no second. An answer never holds a count, a name, a path or a gap that tells of a hidden document: a folder lists what the reader sees, the next folder of a path the reader cannot see ends the path at the project's *Documents*, and an address of a hidden document answers `resource.not-found`, as for one that does not exist.
- **The assistant** is given only what the asking person sees, and never a document of a project kept from AI (ADR-0013); a restricted folder may also be kept from AI by the setting that exists for projects (AI-03), as its own choice on the window *Restricted*.

## Tasks

1. Write the acceptance tests below, the property tests first.
2. The rule in `bb-policy` and its condition in `bb-store`; migration 78 on both databases.
3. Every read of documents through it (WP-06's routes; WP-11 and WP-12 rebase on it).
4. The route of *Restricted*; the events and the security log.
5. SEC-MATRIX: the document rows, the outsider and the member of a restricted folder; M10-F206.
6. Architecture §7 (*Visibility*, the condition), §12; ADR-0051 *Enforced by* lines.

## Acceptance tests (write first)

- `doc_03_nothing_tells_of_a_restricted_document` (property test, both databases: random trees with random restrictions and random readers; the tree, pages, files, versions, links, chips and search answer exactly as for the tree with the hidden documents taken out).
- `doc_03_a_restriction_narrows_and_never_gives_more_than_the_project`.
- `doc_03_a_sub_folder_may_narrow_its_folders_groups_and_not_widen_them`.
- `doc_03_moving_a_document_into_a_restricted_folder_restricts_it`.
- `doc_03_only_a_person_who_decides_roles_sets_a_restriction_and_the_log_records_it`.
- `doc_03_a_hidden_document_answers_not_found_as_one_that_does_not_exist` (every route).
- `doc_03_a_restricted_folder_kept_from_ai_is_never_given_to_the_assistant`.
- SEC-MATRIX: every document route for nobody, each starting role, the leads of the parent and of a sibling, *No access*, an access key, an outsider and a member of a restricted folder; `sec-matrix-record.txt` grows.
- M10-F206: a test that a route answering `request.invalid` for a role is not counted as allowed.

## Checks

SEC-MATRIX (grown), ARCH-AUTHZ-ONLY, ARCH-API-OUT, ARCH-PERMS, ARCH-NO-COUNTERS, ARCH-DB-PARITY, DATA-MIGRATIONS, DATA-MARKS, ARCH-EVENTS, PERF-N1 (a folder's read with restrictions makes a fixed number of statements).

## Docs to update

Architecture §7 and §12; ADR-0051; ADR-0004 if the evaluation's step changes in words; the follow-up row M10-F206.

## Review

Code review with the SSOT/DRY/ODR gate: one condition of sight for documents, used by every read. Security review before the merge: a reader outside the groups reads every answer; the property tests are run with a fixed seed and many random ones.

## Personal data

A restriction names groups, not people; who set it is in the event and the security log.

## Depends on

WP-06 merged. WP-11, WP-12, WP-13 and WP-14 read documents through this rule; the one that lands first of them before it rebases onto it.
