---
name: quiet-during-full-ci
description: "While the lead's full ci runs, builders also hold full Rust test suites and check all, not only browser tests"
metadata:
  type: feedback
---

While the lead's full ci runs, tell every builder to hold browser tests AND full Rust test suites (workspace nextest with the databases) and `cargo xtask check all`. Editing, single unit tests and `cargo check` are fine.

**Why:** on 2026-12-04 four builders ran full Rust suites and builds during the lead's ci; 394 e2e tests failed, 367 with "The server did not answer within 30000 ms" and the rest with 503 too slow — load only, a whole e2e run lost.

**How to apply:** send the hold message to every running builder before starting `ci-by-hand.sh`, naming all three kinds of run; send the go when the e2e step ends. Related: [[bench-only-when-quiet]], [[restart-ci-after-memory-stop]].
