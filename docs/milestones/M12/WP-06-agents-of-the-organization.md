# WP-06 — Agents of the organization

**Wave 1 · Folder / branch:** `bugaboo.win4` / `WIN4` · **Model:** Opus (the policy engine)
**Features:** AUTH-08 (owner); AI-37 (several keys in one step, M7-F251). ADR-0029, amendment 2026-12-17; the answer M12-Q5.

## Goal

A program can work with Bugaboo as itself: with one role in chosen projects, keys that run out, and a name in the history, without borrowing a person.

## Where

- **Owns:** the agent of the organization in `bb-core`, `bb-policy` and `crates/bb-app/src/agents/`, migration **87**, its routes and settings, its rows in SEC-MATRIX, the approval of several agent keys in one step.
- **Shared files, one entry each:** as WP-04.
- **Does not touch:** the screens (WP-14), webhooks and imports (WP-08, WP-09), hand-overs and standing rules.

## What is decided

The amendment of ADR-0029 is the decision; what it leaves to this package:

- **One kind of agent with two kinds of owner.** The responsible party becomes a person or the organization, in one type, and every place that asks for the person of an agent says what it does without one. A second table of agents is a finding.
- **The actor of an event** names the agent and no person. *Who answers for it* is empty, and the places that read it (the history, the security log, time entries, *Download my data*) are listed and tested.
- **What it may do** is judged by the evaluation of a role at a place, as for a row of *Who has which role*, less what `Permission::agents_may_hold` refuses. A group lets it pass a restriction and gives it no role.
- **An import's number of changes** is a limit of its own that WP-09 uses; this package gives the place.

## Tasks

1. The acceptance tests.
2. The responsible party; migration 87; the evaluation; its keys, the notice before they run out, the switch.
3. MCP and the API with its key; the runs of its sessions.
4. Approving several keys of one's own agents with one password.
5. SEC-MATRIX.

## Acceptance tests (write first)

Those that the amendment names, on both databases, and `auth_08_nobody_gives_it_a_role_they_could_not_give_a_person`, `auth_08_administrators_hear_before_a_key_runs_out`, `auth_08_a_restricted_issue_is_seen_only_through_its_group` (with WP-04; the later one adds it), `ai_37_several_agent_keys_are_approved_with_one_password_and_logged_one_by_one`.

## Checks

SEC-MATRIX, ARCH-PERMS, ARCH-SETTINGS, ARCH-EVENTS, ARCH-AI-TOOLS, ARCH-DB-PARITY, ARCH-PERSON-REF, ARCH-API-FREEZE, DATA-MIGRATIONS, DATA-MARKS.

## Docs to update

Architecture §7 and §12; the amendment of ADR-0029 where the build made it more exact; user docs.

## Review

Code review with the SSOT/DRY/ODR gate, and a security review: what can a stolen key of such an agent do?

## Personal data

Who made or last changed one.

## Depends on

WP-01. Beside WP-04; both change `bb-policy`, and the later one rebases.
