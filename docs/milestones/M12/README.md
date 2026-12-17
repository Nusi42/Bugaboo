# M12 — Teams, integrations and AI 1.0: work packages

Goal, features and exit demo: see [04-milestones.md](../../04-milestones.md) (M12). Rules: "Working in a folder", "Life of a work package", "Definition of done" and "The lead's routine" in [04-milestones.md](../../04-milestones.md), the [coding standards](../../coding-standards.md) (the SSOT/DRY/ODR review gate first), the [glossary](../../glossary.md).

Points accepted for later: [follow-ups](follow-ups.md).

**Decided (2026-12-17): the maintainer took every recommendation below.** Nothing is cut up front; M12-Q15 is the order of cuts if wave 3 runs late. A package file is written before its wave starts.

**Goal:** Bugaboo fits into an organization that already has its own accounts, programs and rules. People sign in with their company account, and their groups come with them. A single issue can be closed to everybody outside chosen groups, and nothing anywhere tells that it exists. Other programs are told of changes by signed webhooks, work through the API as agents of the organization, and lists and projects go in and out as files. An administrator can look at Bugaboo as somebody else sees it, reads on one page what is set up weakly, and has backups that are of no use to a thief. The assistant turns a sentence into a search, sums up a long issue, writes a bug report from a pasted error and suggests fields, inside a budget.

M12 starts from M11 (`m11-done`, version 0.7.0; API v1 frozen at `m4-done`: new routes and optional members are additions, nothing is renamed, removed or tightened). What exists:

- **A rule of groups for documents.** *Restricted* narrows a folder or a document to chosen groups (ADR-0051, decisions 6 and 7), judged in `bb-policy` and in one condition of `bb-store`, and was written so that issues can use it. Issues have one condition of sight of their own (`sight_condition`), which every read of issues uses.
- **Signing in** with a password, a passkey and two-step codes; sessions, access keys, and an OAuth 2.1 server for AI apps (ADR-0042). No outside account can sign in. The plan names `openidconnect` (architecture §9); it is not installed.
- **Agents with one responsible person** (ADR-0029). Decision 10 already says what an agent of the organization is: the same model, the organization responsible, a role instead of a person's rights.
- **Events with an outbox** (ADR-0007), read by the history, the notifications and the search. Webhooks are to read it the same way (ADR-0033). Outside addresses are checked by one rule for the AI provider (`bb_core::ai::address`), which refuses link-local and cloud metadata addresses.
- **The API is nearly done.** `GET /api/v1/openapi.json` serves the OpenAPI 3.1 description of every route, made from the code, and the browser uses the client generated from it. What NTF-04 lacks is what another program's author needs: pages that say how to start, and what will not change.
- **The assistant answers typed questions** and proposes changes. The provider tells the tokens of each call; nothing stores or adds them. Questions are limited per minute and person, not by cost.
- ***Connected apps*** lists what each app may do and when it was last used, with *Take back*. Every sign-in of an app asks again.
- **Backups** are one file, sealed with the keys of the installation and not encrypted. A restore on another computer needs the key files already (ADR-0046).
- **Migrations up to 84**; decision records up to ADR-0052.

Decided already: ADR-0004 (authorization; what goes out follows the receiver's rights), ADR-0007, ADR-0013, ADR-0025, ADR-0029, ADR-0042, ADR-0046, ADR-0051; COMP-10 (AI never decides about people); ADR-0040 (version numbers: M12 done makes 194 of 225 features, `floor(9 × 194 / 225) = 7`, so the release at the exit is **0.7.1**).

**Decided by the rules, not asked** (the lead):

- **One condition of sight for issues.** A restriction is one more part of `sight_condition`, never a check beside it, so the list, the board, the timeline, the calendar, the map, totals, dashboards, search, history, e-mail, exports, webhooks, the assistant and MCP follow together.
- **Nothing tells of a restricted issue:** no gap, count, name, "1 hidden issue" or other time of an answer by design. Its readable ID answers like one that does not exist. With random issue IDs, the start of every organization (ADR-0021), a missing ID tells nothing; in a project that chose counting IDs a hidden issue leaves the same gap as one in the trash, and the window of the restriction says so.
- **Outgoing calls use one rule of addresses,** the one of the AI provider, moved to a place both use: never link-local or metadata addresses, judged on the address the name resolves to at the moment of the call, and no redirect is followed.
- **Every secret** (the client secret of the company sign-in, the signing key of a webhook, the key of backups) is a stored secret like the mail password, never answered again (SEC-16).
- **The assistant never suggests a person** (COMP-10), also not among the suggested fields, and no page ranks people by their use of AI (PRIV-09).
- **What the assistant writes is marked** *Written with the assistant*, and nothing is saved before the person says so.
- **Nothing moves under the cursor** (UX design §6.4): an answer of the assistant, a suggestion and a result of an import get their room before they arrive.
- The release 0.7.1 gets the long run of ten people, this time with documents in it (M10-F238).

## Waves

M12 runs in **six waves**, at most four builders at once in `bugaboo.win2` to `bugaboo.win5`.

- **Wave 0 (with the maintainer's go):** the lead's records and words (WP-01), and two packages that depend on no answer: tests that do not fail by chance (WP-02) and small leftovers of the screens (WP-03).
- **Wave 1 (four side by side, after WP-01):** the foundations: restricted issues (WP-04), company sign-in (WP-05), agents of the organization (WP-06), encrypted backups (WP-07).
- **Wave 2 (four side by side):** what stands on them: webhooks (WP-08), import and export (WP-09), the assistant's new work and its budget (WP-10), *See as …* and the safety check (WP-11).
- **Wave 3 (four side by side):** the screens (WP-12 to WP-15).
- **Wave 4 (two side by side):** the second set of tools for AI apps with the rest of *Connected apps* (WP-16); pictures and accessibility (WP-17, lands last).
- **Wave 5 (one):** the exit (WP-18). Its measurements run alone on a quiet computer.

| Wave | WP | Name | Model | Folder / branch | Features (owner in **bold**) | Depends on |
|------|----|------|-------|-----------------|------------------------------|------------|
| 0 | [WP-01](WP-01-decision-records-words-and-answers.md) | Decision records, words, the UX gaps, the maintainer's answers | Opus (lead) | `bugaboo.win1` / `WIN1` | all of M12, as docs | the answers |
| 0 | [WP-02](WP-02-tests-that-do-not-fail-by-chance.md) | Tests that do not fail by chance | Opus | `bugaboo.win2` / `WIN2` | none (tests) | nothing |
| 0 | [WP-03](WP-03-small-leftovers-of-the-screens.md) | Small leftovers of the screens | Sonnet | `bugaboo.win3` / `WIN3` | PLAN-06, DOC-01, DOC-07, CFG-05 (fixes) | nothing |
| 1 | [WP-04](WP-04-restricted-issues-on-the-server.md) | Restricted issues on the server | Opus | `bugaboo.win2` / `WIN2` | **SEC-05** | WP-01 |
| 1 | [WP-05](WP-05-company-sign-in-on-the-server.md) | Company sign-in on the server | Opus | `bugaboo.win3` / `WIN3` | **AUTH-04** | WP-01 |
| 1 | [WP-06](WP-06-agents-of-the-organization.md) | Agents of the organization | Opus | `bugaboo.win4` / `WIN4` | **AUTH-08** | WP-01 |
| 1 | [WP-07](WP-07-encrypted-backups.md) | Encrypted backups | Opus | `bugaboo.win5` / `WIN5` | **SEC-20**, PRIV-10 | WP-01 |
| 2 | WP-08 | Webhooks | Opus | `bugaboo.win2` / `WIN2` | **NTF-03** | WP-04, WP-06 |
| 2 | WP-09 | CSV in and out, a project as JSON | Opus | `bugaboo.win3` / `WIN3` | **NTF-05** | WP-04, WP-06 |
| 2 | WP-10 | The assistant: searches, summaries, reports, suggestions, budgets | Opus | `bugaboo.win4` / `WIN4` | **AI-06**, **AI-11**, **AI-12**, **AI-13**, **AI-14**, **QRY-09** | WP-04 |
| 2 | WP-11 | *See as …* and the safety check on the server | Opus | `bugaboo.win5` / `WIN5` | **SEC-07**, **SEC-19** | WP-04, WP-05, WP-07 |
| 3 | WP-12 | Restricted issues and *See as …* on screen | Opus | `bugaboo.win2` / `WIN2` | SEC-05, SEC-07 (screens) | WP-04, WP-11 |
| 3 | WP-13 | Company sign-in, the safety check and backups on screen | Sonnet | `bugaboo.win3` / `WIN3` | AUTH-04, SEC-19, SEC-20 (screens) | WP-05, WP-07, WP-11 |
| 3 | WP-14 | Webhooks, agents of the organization, import, export and the API pages on screen | Sonnet | `bugaboo.win4` / `WIN4` | **NTF-04**; NTF-03, NTF-05, AUTH-08 (screens) | WP-06, WP-08, WP-09 |
| 3 | WP-15 | The assistant's buttons and budgets on screen | Opus | `bugaboo.win5` / `WIN5` | AI-06, AI-11 to AI-14, QRY-09 (screens) | WP-10 |
| 4 | WP-16 | More tools for AI apps, and the rest of *Connected apps* | Opus | `bugaboo.win2` / `WIN2` | **AI-24**, AI-21, AI-35, AI-38 | WP-10 |
| 4 | WP-17 | Pictures and accessibility of the new screens | Sonnet | `bugaboo.win3` / `WIN3` | all screens of M12 | wave 3, WP-16's screens |
| 5 | WP-18 | Sample part 11, load, speed, the release 0.7.1, the exit demo | Opus | `bugaboo.win4` / `WIN4` | all of M12 | everything |

## The packages in short

- **WP-01 (lead, docs only):** the answers, each written where it belongs. New decision records: **ADR-0053** *Company sign-in*, **ADR-0054** *Restricted issues and See as …*, **ADR-0055** *Webhooks, import and export*. Amendments: ADR-0013 (budgets, the four new uses), ADR-0025 (the new permissions), ADR-0029 (agents of the organization as built), ADR-0042 (the remembered consent), ADR-0044 and ADR-0045 (the new records of a person and their periods), ADR-0046 (encryption). Architecture §12 (the threats of M12 and *Personal data in M12*), the glossary, the frames the UX design lacks.
- **WP-02 (tests):** the tests that fail now and then and pass alone: M9-F202 (migrations on SQLite; also a question of the program, not only of the test), M9-F136, F204, F210, M10-F225, F227, F243, and the twelve phone tests whose servers start at the same moment. Each gets its cause written down; no longer wait without one.
- **WP-03 (fixes):** M10-F120 (totals in a board column), F221, F232 and F235 (the sidebar), F237 (the row of a locked file), F239 (*Save* in the note of an edit lock), F240 (the gap above a page on a phone), F244 (the settings keys of the browser), M8-F237 (a goal named *Other*).
- **WP-04 (SEC-05; M12-Q1):** the restriction of an issue in `bb-policy` and in the one condition of sight; setting, changing and lifting it; the events and the security log; *Never sent to AI* for a restriction; every read of issues tested with the property test of documents (the answer equals that of a world without the hidden issues).
- **WP-05 (AUTH-04; M12-Q2 to Q4):** OpenID Connect with PKCE, state and nonce; the link between an account and its company account; mapped groups; *Company account only*; what happens when the provider does not answer; a fake provider for the tests.
- **WP-06 (AUTH-08; M12-Q5):** the agent without a person: its role and places, its keys, who may make and stop one, how it shows in the history; several keys approved in one step (M7-F251).
- **WP-07 (SEC-20; M12-Q13):** the archive encrypted as a stream; keys, rotation, restore and the upgrade from old backups; `bugaboo backup` uses the folder of the settings and the rotation sees every backup (M10-F242's rule stays; M10-F246).
- **WP-08 (NTF-03; M12-Q6):** webhooks read the outbox, filter by event and saved search, judge as their agent, sign, send, try again and stop; the deliveries of the last days; *Send a test*.
- **WP-09 (NTF-05; M12-Q8):** reading a CSV file with its preview and its mapping; the job that creates or changes issues as one run that can be undone; a list as CSV; a project as one ZIP.
- **WP-10 (AI; M12-Q9, Q10):** one count of tokens and cost for every call of the provider; the budgets; the four uses, each with its own instructions, its limit of text and its rows in the prompt-injection tests.
- **WP-11 (SEC-07, SEC-19; M12-Q11, Q12):** the read-only view as another person or role; the list of checks with their reasons.
- **WP-12 to WP-15 (screens):** as the UX design draws them in §4.3, §4.4, §4.12 and §5; every new screen on a computer and a phone.
- **WP-16 (AI-24; M12-Q14):** tools that list issue types and statuses, run and list saved searches, read and change relations, read the parent and the parts of an issue, and tell of new comments and files (M7-F22, F45, F82, F247, F248, F249); *Throw away* also takes back comments, descriptions, relations, labels and tags (M7-F60, F250); the remembered consent and the use of each app.
- **WP-17:** TEST-VISUAL and TEST-A11Y grow by the screens of M12 in the four themes.
- **WP-18 (exit):** the sample organization with a company sign-in (the fake provider), a restricted issue, a webhook and an import; documents in the load driver (M10-F238); the cost of the larger condition of sight on 1 M issues; the long run; the exit demo.

**Why this order:** the condition of sight changes first, because webhooks, exports, the assistant and *See as …* all read through it, and a second change of it later would mean testing all of them twice. Agents of the organization come before webhooks and imports, which run as them. The screens draw routes that answer. The tools for AI apps wait for the budget, which counts the assistant's calls of the same registry.

**Migrations given out:** 85 (WP-04), 86 (WP-05), 87 (WP-06), 88 (WP-07, only if needed), 89 (WP-08), 90 (WP-09), 91 (WP-10), 92 (WP-11, only if needed), 93 (WP-16).

**New dependencies:** `openidconnect` (WP-05, M12-Q3), `aead-stream` (WP-07; the chained encryption that left the crate `aead`), `csv` (WP-09). Each is judged by coding-standards §5 before it is added; a package that finds it needs another stops and asks.

**Not taken into M12:** the slow reads of the biggest projects (M10-F150 to F153, F104), which need counts that are kept instead of made, a change of its own; M10-F205, F231, F234, F124, F128 (M13) and the rest of the open rows, which wait for the package that touches their place.

## Checks added or grown in M12

- **SEC-MATRIX, restricted issues** (WP-04): every route that answers issues, for a person inside and outside the groups, on both databases, beside the property test `sec_05_nothing_tells_of_a_restricted_issue`.
- **SEC-MATRIX, *See as …*** (WP-11): every route that changes something is refused in the view, and every answer holds at most what both people may read.
- **A new check for the security tests of webhooks** (WP-08): the signature against vectors made once by another program, a changed body, an old moment, an address that resolves elsewhere at the call.
- **TEST-PROMPT-INJECTION** (WP-10, WP-16): pasted text, comments and file names that try to steer each new use.
- **ARCH-PERMS, ARCH-SETTINGS, ARCH-EVENTS, DATA-MARKS, DATA-MIGRATIONS** grow with the new entries.

## Questions

Each question has its options and the lead's recommendation with the reason. "All as recommended" answers every one.

**M12-Q1: Who sees a restricted issue, and who may restrict one?** SEC-05: "limit single issues (for example, a vulnerability report) to chosen groups".

- Options for who sees it: (a) only people in one of the chosen groups, as for documents; (b) also the person who reported it and the people it is assigned to, whatever their groups.
- **Recommendation:** (a), the same rule as for documents, so there is one rule to learn and to test. Whoever restricts an issue and is in none of the groups is told that they will lose sight of it. Only people who see the issue can be assigned or mentioned. A new permission *Restrict issues* (Administrator, Project lead, Team member) closes an issue, also while reporting it. Opening it to more people needs *Decide who has which role*, because that shows it to somebody. A part made under a restricted issue starts with the same groups.
- **Answer (2026-12-17):** as recommended: (a), only the chosen groups.

**M12-Q2: Who gets in with a company account?** AUTH-04 names Entra ID, Google, Keycloak and Authentik.

- Options: (a) everybody the provider lets in gets an account at once; (b) only people who were invited or have an account; (c) (b) at the start, and a switch for (a).
- **Recommendation:** (c), with one provider for each installation. The switch *Let new people in* is off at the start; with it on, a new person gets the groups the provider names and nothing else. An account that exists is linked when its person signs in the old way once and chooses *Link my company account*, or through an invitation. It is never linked by an equal e-mail address alone, because whoever can choose their address at the provider could take over the account.
- **Answer (2026-12-17):** as recommended: (c), one provider, *Let new people in* off at the start.

**M12-Q3: How far do we trust the provider?** Its groups can give rights here, and the library brings its own weight.

- **Recommendation, groups:** an administrator pairs groups of the provider with groups of Bugaboo. The provider then decides who is in a paired group, checked at every sign-in, and Bugaboo shows the group as read-only. A group that gives a role which manages people, roles or settings may be paired only after a warning and the administrator's password. At least one administrator always keeps a sign-in of Bugaboo's own.
- **Recommendation, library:** `openidconnect`, as the tech stack says, and not our own code: checking a signed sign-in is where home-made code fails. It brings `rsa` 0.9 with the known advisory RUSTSEC-2023-0071, which has no fixed version. The maintainer accepted that advisory for passkeys; the reason is the same here, because Bugaboo only checks signatures and holds no private RSA key. **Saying yes here extends that acceptance to this library.**
- **Answer (2026-12-17):** as recommended: paired groups follow the provider; `openidconnect`, with RUSTSEC-2023-0071 accepted for it too.

**M12-Q4: Do passwords and second steps stay?**

- **Recommendation:** both ways stay side by side at the start. A switch *Company account only* takes passwords and passkeys away from everybody except administrators, who keep them for the day the provider does not answer. A second step of Bugaboo's own is asked after a company sign-in only where a rule requires one, unless an administrator says that the provider asks for it. A person removed at the provider loses the way in at their next sign-in: with a company account a session therefore ends after 12 hours at most, and *Switch off* still ends everything at once.
- **Answer (2026-12-17):** as recommended: both ways stay, *Company account only* as a switch, sessions of a company account end after 12 hours at most.

**M12-Q5: What may an agent of the organization do?** ADR-0029, decision 10: the organization responsible, a role instead of a person's rights.

- **Recommendation:** an administrator makes one, gives it a name, one role and the projects where the role counts. It never holds a permission that manages people, roles or settings, as no agent does. It works only through keys that run out (90 days, at most a year), the administrators are told 14 days before, and every change says *by Importer (agent of the organization)*. Nobody signs in as one. It sees a restricted issue only when its role's place and one of its groups allow it, so it may be in a group.
- **Answer (2026-12-17):** as recommended: one role and chosen projects, keys that run out, nothing that manages people, roles or settings.

**M12-Q6: What does a webhook send, and where to?** NTF-03: "HMAC-signed, filtered by event and search".

- Options: (a) a short note: what happened, when, which issue, and its address, so the receiver asks the API for more; (b) the changed values too.
- **Recommendation:** (b), but only what its agent may read, without the names of people unless the administrator switches them on for that webhook. Most receivers (a chat, a build server) cannot ask back. Signed with a key of its own for each webhook, with the moment inside the signature against replays. HTTPS only; plain HTTP and addresses of the own network only where the administrator allows that webhook it. A failed delivery is tried again for 24 hours; after three days without one that worked the webhook is switched off and the administrators are told. Deliveries are kept for 7 days, without their content. Only people with *Change organization settings* make webhooks.
- **Answer (2026-12-17):** as recommended: (b), the changed values its agent may read, names of people only when switched on.

**M12-Q7: What is still missing from the API?** NTF-04 exists for the most part.

- **Recommendation:** a page *API* for authors of programs, served by Bugaboo itself: how to get a key, three examples to copy, limits, errors, how to check a webhook's signature, and the list of routes made from the description. The promise in writing: within v1 nothing is renamed or taken away. No page of an outside company and no published client package now; the description is enough to make one in any language.
- **Answer (2026-12-17):** as recommended: a page *API* served by Bugaboo, the promise for v1 in writing, no published client package.

**M12-Q8: What can be imported and exported?** NTF-05: "CSV import/export, and full JSON export of a project".

- **Recommendation, import:** a CSV file of at most 10,000 rows creates issues or changes the ones named by their ID. The person pairs columns with fields, sees a preview with every problem by row, and decides once for all unknown labels and choices (*leave out* or *make them*). People are matched by e-mail address and left empty when nobody fits. Nothing is imported until the person says so; the whole import is one run that can be undone. It needs a new permission *Import issues* (Administrator, Project lead).
- **Recommendation, export:** a list as CSV, with its columns and everything the reader sees (at most 50,000 rows), for everybody who sees the list. A whole project as one ZIP of JSON and files, documents with their versions included, needs a new permission *Export a project* (Administrator, Project lead) and holds only what that person sees. Both are written to the security log. Values that a spreadsheet would run as a formula are made harmless. Reading such a ZIP in again is M14 (moving between installations).
- **Answer (2026-12-17):** as recommended: import by CSV as one run that can be undone; a list as CSV; a project as one ZIP; the permissions *Import issues* and *Export a project*.

**M12-Q9: What does the budget of the assistant count, and who sees it?** AI-06: "Usage limits and cost budgets per user and per instance".

- **Recommendation:** a budget for each calendar month, for the organization and for each person, counted in money when the administrator enters the provider's two prices, otherwise in tokens. No budget is set at the start, but the use is counted from the first day. At 80 percent the administrators are told; at the limit the assistant says so and stops until the next month or a higher limit. Agents and AI apps that people connect are paid elsewhere and are not counted. Each person sees their own use; administrators see the sum, and of a single person only that the limit is reached, so that the page never becomes a list of who uses AI how much. Counts are kept for 13 months, those of a person for 3.
- **Answer (2026-12-17):** as recommended: a budget for each month, for the organization and each person; no list of who uses AI how much.

**M12-Q10: When does the assistant speak up?** AI-11 to AI-14.

- Options: (a) only when the person clicks; (b) suggestions and summaries appear by themselves.
- **Recommendation:** (a). Every call costs money and sends text to the provider, so a click decides it. *Ask in your own words* shows the search it made, which can be changed and runs only after *Use this search*. *Summarize* on an issue and *What changed since my last visit* name the comments they rest on and are not stored. *Write it up for me* fills a new issue to check before creating. *Suggest fields* offers type, labels and priority with ✓ and ✕, never a person.
- **Answer (2026-12-17):** as recommended: (a), only when the person clicks.

**M12-Q11: What does *See as …* show of a person, and do they learn of it?** SEC-07: "admins view Bugaboo exactly as a chosen person or role sees it (read-only, recorded in the security log)".

- Options: (a) a role and a person; (b) only a role.
- **Recommendation:** (a), with three borders. It shows what the person may see of projects, issues, documents and settings, never what is private to them: notifications, drafts, private saved searches and dashboards, their working hours, their questions to the assistant. It never shows the administrator something they may not see themselves; the frame says that something may be left out. The person is told that it was used and by whom, and it needs a reason, which is in the security log; the view ends after 30 minutes. In Germany a silent look over the shoulder would be a matter for the works council. It needs a new permission *See as someone else* (Administrator).
- **Answer (2026-12-17):** as recommended: (a), a role and a person, with the three borders; the person is told.

**M12-Q12: What does the safety check do?** SEC-19 names four checks.

- **Recommendation:** a page under *Organization settings › System* that lists what is fine, what to look at and what is urgent, each with one sentence why and a link to the setting. At the start: no HTTPS beyond the own computer, no backup in the last days, backups not encrypted or keys never exported, administrators without a second step, only one administrator, an outside AI provider, plain HTTP webhooks, agents and keys that nobody used for 90 days, signing up open to all, the virus check off or silent, an old version. It changes nothing by itself. Administrators are told when something new becomes urgent. A point can be accepted with a reason; it then stays listed as accepted.
- **Answer (2026-12-17):** as recommended: the page with its list of checks; it changes nothing by itself.

**M12-Q13: Are backups encrypted from the start, and with what?** SEC-20. This is the one answer that can lose data.

- Options: (a) with the keys of the installation, which a restore needs already; (b) with a passphrase the administrator types; (c) as (a), but switched on by the administrator.
- **Recommendation:** (a) for new installations, (c) for those that exist. A passphrase cannot be typed at three in the night, when the backup runs. **The price:** whoever loses the key files (`bugaboo keys export`) loses the backups too; today they lose only the stored secrets. So the page *Backups* keeps saying that the keys were not exported until they are, the first steps ask for it, and an existing installation is switched only by a person who has confirmed that the export is kept somewhere else. Old backups can still be restored.
- **Answer (2026-12-17):** as recommended: (a) for new installations, (c) for those that exist, after a confirmed export of the keys.

**M12-Q14: When does Bugaboo remember an app's consent?** AI-24.

- **Recommendation:** an app that signs in again with the same address and asks for the same or less is let in without the question for 90 days after the person allowed it; anything more asks again, and *Take back* forgets it. *Connected apps* shows, for the last 30 days, how often each app read and changed something and the last ten changes with *Undo*.
- **Answer (2026-12-17):** as recommended: remembered for 90 days for the same or less.

**M12-Q15: What is cut if M12 is too big?** Sixteen features, eighteen packages.

- **Recommendation:** no cut up front. If wave 3 runs late, cut in this order: (1) changing existing issues by import, keeping new ones; (2) accepting a point of the safety check; (3) *What changed since my last visit*. The features stay whole without them.
- **Answer (2026-12-17):** as recommended: no cut up front; the order above if wave 3 runs late.

**M12-Q16: What stays out of M12?**

- **Recommendation:** the list below.
- **Answer (2026-12-17):** as recommended: the list below stays out.

## What stays out of M12 (M12-Q16)

- **SAML, and accounts made or removed by the provider on its own** (SCIM). OpenID Connect covers the four providers the plan names.
- **More than one company provider** in one installation.
- **Webhooks that a project lead makes,** and ready-made connections to single chat or build programs.
- **Reading a project ZIP in again,** and importing from other trackers by their own formats (M14 and later). Their CSV files can be read.
- **Finding duplicates and writing release notes by AI** (AI-15, AI-16, later).
- **Agents that Bugaboo runs itself** (M7-Q10).
- **Restricting a whole project's issues by a rule;** a project of its own does that.
- **Encrypting the database itself** (the second half of SEC-20, later).

## What the maintainer still does

- **Before wave 1:** answer M12-Q1 to Q16. Done 2026-12-17: every recommendation taken.
- **During wave 3:** look at the first pictures of the new screens when the lead posts them.
- **At the exit:** try the demo, approve on the review page; the lead then signs and publishes 0.7.1.

## Risks

- **A way around the restriction.** An issue shows in about thirty places. One condition of sight and one property test over all of them; the security review looks for a read that does not use it.
- **Being locked out by the provider.** A wrong setting or a provider that does not answer must never close the only door. Administrators keep their own sign-in, and *Company account only* can be switched on only by somebody who has just signed in with a company account.
- **Bugaboo as a tool against the own network.** Webhooks call addresses that people type in. One rule of addresses, judged at each call, no redirects, and an answer of which only the status is kept.
- **A lost key is a lost backup** (M12-Q13).
- **Text that steers the assistant.** A pasted log is written by anybody. Each new use gets no tool that changes something, and its result waits for a click.
- **Speed.** One more part in the condition of sight touches every search. WP-04 measures it on 1 M issues before anything is built on it.
- **Size.** The cuts of M12-Q15 are ready.
