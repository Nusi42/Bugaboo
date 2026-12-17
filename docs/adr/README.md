# Architecture decision records

Each file records one decision: context, decision, consequences, alternatives. New decisions get the next number; changed decisions get a new record that supersedes the old one.

| ADR | Decision |
|-----|----------|
| [0001](0001-modular-monolith.md) | Modular monolith in one binary |
| [0002](0002-http-stack.md) | HTTP stack: Tokio, axum, rustls |
| [0003](0003-databases.md) | Databases: SQLite by default, PostgreSQL optional |
| [0004](0004-authorization.md) | Authorization: one policy engine and Authorized<T> |
| [0005](0005-search-language.md) | Search language: one Rust crate, also in the browser |
| [0006](0006-own-field-storage.md) | Own fields stored in a typed value table |
| [0007](0007-event-log.md) | Event log and outbox as the single source of change |
| [0008](0008-api-first.md) | API first: OpenAPI from Rust, TypeScript client generated |
| [0009](0009-frontend-stack.md) | Browser app: React 19, Vite, TanStack, React Aria |
| [0010](0010-design-tokens.md) | Styling through design tokens only (the styling part is replaced by 0026) |
| [0011](0011-markdown.md) | One Markdown renderer for server and browser |
| [0012](0012-sold-and-served.md) | One binary for sold and served |
| [0013](0013-ai.md) | AI: one provider interface, one tool registry, no decisions about people |
| [0014](0014-tooling.md) | One check runner for hooks, agents and CI |
| [0015](0015-personal-data-marks.md) | Personal-data marks drive GDPR features |
| [0016](0016-full-text-search.md) | Full-text search inside the database |
| [0017](0017-background-jobs.md) | Background jobs stored in the database |
| [0018](0018-settings-registry.md) | One settings registry drives storage, API and dialogs |
| [0019](0019-edit-locks.md) | Edit locks and confirmed saves |
| [0020](0020-architecture-checks.md) | Architecture is checked by many small checks, and the checks are checked |
| [0021](0021-issue-ids.md) | Issue IDs, counting or random |
| [0022](0022-who-sees-people.md) | Who sees people is part of the permission model |
| [0023](0023-dev-ports-and-test-setup.md) | Development ports and test setup |
| [0024](0024-master-repo-and-work-folders.md) | Master repository in a synced folder, work folders outside it |
| [0025](0025-roles-groups-and-assignments.md) | Roles, groups and assignments on the project tree |
| [0026](0026-one-theme-file.md) | One theme file for everything about how the app looks |
| [0027](0027-layouts-and-rules-per-issue-type.md) | Layouts, rules per issue type and the starting workflow |
| [0028](0028-message-parts.md) | The message catalog is split into parts; the first page loads one |
| [0029](0029-ai-agents.md) | AI agents: apps that act for a person, and agents that work on their own |
| [0030](0030-planning-with-people.md) | Planning with people: who works on a bar, away times, time factors and plan warnings |
| [0031](0031-workflows.md) | Workflows: statuses as data, one judge for a status change |
| [0032](0032-files.md) | Files: stored by content, checked from their content, previews in a separate process |
| [0033](0033-notifications-and-e-mail.md) | Notifications and e-mail: an outbox reader that checks again before it tells anyone |
| [0034](0034-saved-searches.md) | Saved searches: owned by one person, shared without giving anyone more |
| [0035](0035-time-on-issues-and-working-hours.md) | Time on issues and working hours: two records kept apart, one timer on the server, rules as data, no scores |
| [0036](0036-license.md) | License: AGPL-3.0-or-later, other terms from the maintainer, a contributor agreement |
| [0037](0037-no-hosted-ci.md) | No hosted CI; verification is local |
| [0038](0038-public-identity-and-commit-messages.md) | Public identity and plain commit messages |
| [0039](0039-explicit-master-and-publishing-from-it.md) | Explicit master configuration; only the master publishes |
| [0040](0040-version-numbers.md) | Version numbers follow the plan: 0.9.0 is feature complete |
| [0041](0041-linear-history.md) | Branches are rebased, never merged: `main` is a straight line |
| [0042](0042-mcp-server-and-how-ai-apps-sign-in.md) | The MCP server and how AI apps sign in: OAuth 2.1 with PKCE inside Bugaboo, scopes that only narrow, the consent step |
| [0043](0043-dates-and-dependencies.md) | Dates and dependencies: *Start date* and *Due date*, the date effect of a kind of relation, a warning instead of a push |
| [0044](0044-download-my-data-and-remove-a-person.md) | *Download my data* and *Remove a person*: one walk of a person's data, *Switch off* before removal, the tombstone with one legal-hold name, the replay list (accepted) |
| [0045](0045-keep-and-delete-rules.md) | Keep and delete rules: what Bugaboo deletes by itself and what only an administrator deletes, one list, deleting in steps (accepted) |
| [0046](0046-backups-restore-and-upgrades.md) | Backups, restore and upgrades: one file without keys, copies while people work, a new anchor after a restore, a backup before migrating (accepted) |
| [0047](0047-releases-signatures-parts-list-and-support.md) | Releases: signatures with our own key, the parts list from the lockfiles, the support period, vulnerability handling (accepted) |
| [0048](0048-support-access-with-the-customers-approval.md) | Support access with the customer's approval: nothing by default, a time-limited account, every request in the security log (accepted in part: decision 1 now, the rest in M14) |
| [0049](0049-releases.md) | Releases of a project: offered in its sub-projects, *Planned*, *Released* and *Retired*, *Found in release* and *Planned for release*, *Manage releases* (accepted) |
| [0050](0050-dashboards-and-totals.md) | Dashboards and totals: boxes that read a search as the viewer, shared like saved searches, *Home* as the person's own dashboard, no box ranks people (accepted) |
| [0051](0051-documents.md) | Documents: folders, pages and files of one project, a random address, four permissions, *Restricted* that only narrows, links both ways, ready-made pages, file locks, a keep period per project (accepted) |
| [0052](0052-virus-checks-and-s3-compatible-storage.md) | Virus checks and S3-compatible storage: no file given before its check, fail closed, ClamAV by its own protocol; a second store on `object_store`, every file read back checked, backups with every file (accepted) |
| [0053](0053-company-sign-in.md) | Company sign-in: one OpenID Connect provider, accounts linked on purpose and never by an equal e-mail address, paired groups that follow the provider, administrators keep their own way in (accepted) |
| [0054](0054-restricted-issues-and-see-as.md) | Restricted issues: chosen groups only, one condition of sight; *See as …*: to look only, never more than both may see, told to the person (accepted) |
| [0055](0055-webhooks-import-and-export.md) | Webhooks run as an agent of the organization, signed, with one rule of outside addresses; import as one run; export of a list and a project; what the API promises (accepted) |

## Template

```markdown
# ADR-NNNN: Title

Status: Proposed · date

## Context
## Decision
## Consequences
## Alternatives considered
## Enforced by

<!-- If the decision touches AI: check it against COMP-10 (no AI that ranks, evaluates or assigns people; no mood analysis). -->
<!-- If it adds a dependency: add the third-party register entry. If it stores data: add personal-data marks. -->
```
