# WP-03 — Lighter reads of whole projects

**Wave 0 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (speed diagnosis on 1 M issues, query plans on two databases)
**Features:** PERF-01 (the budgets), QRY-08 (totals), PLAN-06 (the board), ISS-08 (the counts of releases), CFG-03 (the boxes that add up). Follow-ups M10-F150, F151, F152, F153, accepted by the maintainer as known gaps on 2026-11-28 "to be cut lightly in M11"; with them F52, F53, F104 and F126 where the same read decides.

## Goal

The reads that go through every row of a big project (about 245,000 issues) get lighter where a light change does it: the board of the biggest project, the totals by a field and of *Time spent*, the time totals of a project, the counts of the page *Releases*. Each known gap of `[known_gaps]` shrinks toward its budget or stays as it is; none grows, and nothing else gets slower.

## Where

- **Owns:** the statements of the board read (`crates/bb-store/src/` board and cells), of the totals (`bb-store::search`, `search::spent`), of the counts of releases, and the indexes a measurement justifies (a migration whose number the lead gives out); `tools/checks/perf-bench.toml` (`[known_gaps]` limits lowered where a cut holds); architecture §11 (*Speed on 1 M issues*, the numbers and what was tried).
- **Does not touch:** the meaning of any answer (same rows, same order, same totals on both databases), the budgets (only the maintainer changes a budget), screens other than *Show more* if F95 needs it (WP-04 owns that).

## What is decided

- **Light means:** a change of a statement, a covering index whose effect on the text searches is measured (migrations 23, 36, 53 and the try of migration 73 found that an index with the ID stops the four text searches on SQLite), kept counts only where the count is of what every reader sees (never a count of a project that a reader with fewer rights would be given, PRIV-13). No new cache layer, no change of what an answer holds, no budget changed.
- **Measured before and after,** alone on a quiet computer when the lead gives the go ("bench only when quiet"), on both 1 M datasets, three runs in a row: `board-biggest-project`, `totals-by-priority-biggest-project`, `totals-time-spent-biggest-project`, `project-time-totals`, `release-counts-of-a-project`, the ready-made boxes of `dashboard-box-*`, and every scenario of `search-text-*` and `search-groups-*` that an index could change. A change that makes one of them slower is not kept, as in WP-15 of M10.
- **What is kept is written down:** each kept change with its numbers, each try that was not kept with its reason, in architecture §11, as the tries of M10 are.
- **The follow-ups that wait on this read** (F52, F53, F104, F126) are closed when the cut brings their scenarios within budget, and moved on with a sentence otherwise.

## Tasks

1. Read the plans of the four statements on both databases (`EXPLAIN QUERY PLAN`, `EXPLAIN (ANALYZE, BUFFERS)`), with the numbers of M10 as the start.
2. Write the acceptance tests below.
3. Try the light changes one at a time; measure each; keep only what helps without harm.
4. Lower the limits of `[known_gaps]` that a kept change beats; update architecture §11 and the follow-up rows.

## Acceptance tests (write first)

- The answers do not change: `qry_08_the_totals_of_the_biggest_project_are_the_same_after_the_cut` and `plan_06_the_board_of_a_project_is_the_same_after_the_cut` (both databases, on a generated project with hidden issues and fields: the same cells, counts and sums as the statements of M10).
- PERF-N1: the board, the totals and the counts make the same number of statements as before.
- PERF-BENCH: the scenarios above, with their known-gap limits; a lowered limit is the test that the cut holds.

## Checks

PERF-BENCH, PERF-N1, ARCH-DB-PARITY, DATA-MIGRATIONS (if an index is kept), ARCH-NO-COUNTERS, PRIV-13 tests.

## Docs to update

Architecture §11 (the numbers, what was kept, what was tried); `tools/checks/perf-bench.toml`; the follow-up rows of M10 named above.

## Review

Code review with the SSOT/DRY/ODR gate (one statement for each total, as today; no second way to count). The lead reads the numbers of each run against the ones before.

## Personal data

None.

## Depends on

Nothing for the code. Its measurements wait for a quiet computer: no other folder builds or tests meanwhile. The final numbers are measured again at the exit (WP-19).
