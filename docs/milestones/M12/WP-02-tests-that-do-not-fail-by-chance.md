# WP-02 — Tests that do not fail by chance

**Wave 0 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Opus (finding causes, concurrency)
**Features:** none (tests of PLAN-02, DOC-02, QRY-04, ISS-16, ISS-17, TAG-02, AI-34). Follow-ups M9-F136, F202, F204, F210, M10-F225, F227, F243.

## Goal

A full run fails only when something is wrong. Each test below fails now and then or only alone; each gets its cause found, written down and removed.

## What is decided

- **Cause first.** Reproduce the failure (repeat the test, with load beside it where the row says so), name the cause, then fix. A longer wait, a retry or a skipped test is no fix. If a cause is not found after an honest search, the row says what was ruled out, and the test stays as it is.
- **M9-F202 comes first, and may be a fault of the program.** *"no column found for name …"* just after a migration points at a connection that still knows the table as it was before; a real server could meet that too. Find out whether a pool that stays open across the migrations can answer so. If it can, fix the program, with a test on both databases. The same for *"the database stayed busy"* when two processes migrate at once.
- **The servers of the phone tests.** In the run of 2026-12-17 twelve servers started at the same moment and took more than 20 seconds to set up their databases, past the limit of 30. The servers of the browser tests start from a database made once and copied, or take turns; measure both and choose the simpler one that holds.
- **M9-F210:** the tests that judge the time limit of a search run without the other tests beside them.
- **M10-F243:** the causes of the three tests that failed in the faster trial come first. The trial itself (answering `/assets/` from the disk) is taken only if WebKit still reads the files from the server in at least one project.
- **M10-F225 and M9-F204:** each test makes what it needs itself. **M10-F227** and **M9-F136** wait for the thing they read.

## Where

- **Owns:** `web/app/e2e/**`, the Playwright configuration and the test harness of the servers, the test harness of `bb-store`; `crates/bb-store/src/migrations/` and the pool of `bb-store` only if M9-F202 is a fault of the program.
- **Does not touch:** the screens and their code (WP-03), what a test proves.

## Acceptance tests

- Each named test passes 20 times in a row, alone and with its file, and the report gives the numbers before and after.
- For M9-F202: a test that fails before the fix and passes after it, if the cause can be forced.
- One whole run of the browser tests and of the Rust tests in this folder, when the lead gives the go.

## Checks

`cargo xtask check staged`, TEST-CONNECTIONS, ARCH-DB-PARITY, META-SUPPRESS.

## Docs to update

The follow-up rows; architecture §11 where a rule of testing changes.

## Review

Code review with the SSOT/DRY/ODR gate: one way to start a server for a test. The reviewer asks of each fix whether it removes the cause or hides it.

## Personal data

None.

## Depends on

Nothing.
