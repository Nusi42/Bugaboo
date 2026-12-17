# WP-04 — Restricted issues on the server

**Wave 1 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Opus (the policy engine, a property test of no leak, speed)
**Features:** SEC-05 (owner). ADR-0054, decisions 1 to 7; ADR-0025, amendment 2026-12-17; the answer M12-Q1.

## Goal

An issue can be restricted to chosen groups, and for everybody else nothing anywhere tells that it exists.

## Where

- **Owns:** the rule in `crates/bb-policy/src/issues.rs`, the condition in `crates/bb-store/src/sight.rs`, migration **85** (the groups of a restricted issue), the use cases and routes of the restriction, the permission *Restrict issues*, the issue rows of SEC-MATRIX.
- **Shared files, one entry each:** `migrations/mod.rs` and `list.rs`, `router.rs`, `catalogue.rs` and `starting.rs` of `bb-policy`, `messages/en.json`, the matrix's route table.
- **Does not touch:** the screens (WP-12); *See as …* (WP-11).

## What is decided

ADR-0054 is the decision; what it leaves to this package:

- **One way to restrict.** The record of a restriction, its groups, their most and *a group in use cannot be deleted* are shared with documents (`bb_core::document_restriction`): the shared part gets a name that fits both, and a copy for issues is a finding. `groups_allowed_at` and `may_restrict` stay with documents, because nothing above an issue limits its groups (ADR-0054, decision 5).
- **Who reads without the condition.** List every read of the table of issues in `bb-store` and every port that answers one issue by its ID, and write down for each whether it goes through `sight_condition` or why it need not (a job, a count for the server). The list goes into the report for the security review.
- **What waits.** Notifications, e-mails, digests and e-mailed searches judge sight when they are sent.
- **Speed.** Measure on 1 M issues before the push, when the lead gives the go: the searches of `tools/checks/perf-bench.toml` with no restriction, and with 1 in 100 issues restricted. A search that gets slower by more than a tenth is reported with its plan before anything else is built on it.

## Tasks

1. The acceptance tests, the property test first.
2. The shared restriction, the rule, the condition, migration 85 on both databases.
3. Setting, taking away, lifting; while reporting; parts; the events and the security log; *Never sent to AI*.
4. Every read of the list above; the matrix.
5. The measurement.

## Acceptance tests (write first)

Those that ADR-0054 names for decisions 1 to 7, on both databases. `sec_05_nothing_tells_of_a_restricted_issue` makes random projects, parts, relations, groups and readers, and compares list, groups, totals, board, timeline, calendar, map, releases, dashboards, history, files, links of documents, Quick search, suggestions of the search bar, notifications, e-mails, exports and the AI tools with the same world without the hidden issues.

## Checks

SEC-MATRIX (grown), ARCH-AUTHZ-ONLY, ARCH-API-OUT, ARCH-API-FREEZE, ARCH-PERMS, ARCH-NO-COUNTERS, ARCH-DB-PARITY, ARCH-EVENTS, DATA-MIGRATIONS, DATA-MARKS, PERF-N1.

## Docs to update

Architecture §7 (*Visibility*, the condition) and §12 (the proofs of its row, as built); ADR-0054 where the build made it more exact; user docs.

## Review

Code review with the SSOT/DRY/ODR gate, and a security review that looks for a read without the condition.

## Personal data

A restriction names groups; who set it is in the event and the security log.

## Depends on

WP-01.
