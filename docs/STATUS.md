# Status: where things stand

The lead updates this file after every step (builder started, report in, review in, merge, decision) and fast-forwards `main`, so a new session started in the master can continue from here. It is the only place for this state; milestone READMEs hold the plan, not the progress. Finished milestones are recorded in their milestone folders and in the Git history.

## Now

- **Milestone:** M11, documents ([roadmap](04-milestones.md#m11--documents), plan in `docs/milestones/M11/`). M10 is done (approved on 2026-12-02, its fixes landed on 2026-12-03).
- **Done:** M0 to M10 (`m0-done` to `m10-done`; M10 tagged on 2026-12-03). Version 0.6.1 (ADR-0040: 167 of 225 features, the patch number rises), GitHub release `v0.6.1` published on 2026-12-03 with six files and one signature. The M10 review page is published (link outside the repository).
- **Wave:** M11 wave 0: WP-01 (the fixes of 2026-12-04) merged (2026-12-04, one fix round). WP-04 (board and dashboards, migration 74) and WP-05 (design leftovers, renumbered to migration 75) merged and pushed (2026-12-04, one full run; the box *My timer* on a phone is no longer held at its first height, fixed after the run). WP-21 (search that stands out, `win3` / `WIN3`, Opus) and WP-20 (wide screens and connecting AI apps, `win2` / `WIN2`, Opus) are merged and pushed (2026-12-05). Two full runs found 21 tests the search work broke, then 24 that wide screens broke. A fix in `win3` (Sonnet) and one more round in `win2` brought them back. The third run was green, apart from 14 tests that passed alone. WP-20 carries the split of the generated message keys into 64 parts. The legend row of WP-21 is merged and pushed (2026-12-05): on the search page and a saved search the legend ends the row of the view options; in a project it ends the row of *New issue*, because at 1280 x 800 it wrapped and pushed the last row of a list out of view. One full run plus reruns of the tests it touched. Lead decisions: a folded head never starts folded and opens again by its button; role names in matrix heads hyphenate, with a mid-word break only as a fallback; the generated message file is split and the size check stays as it is; a low window asks for 8 whole issues; *Show as* shows icons only below 800 px high, with its words for screen readers and as a tip; the button that unfolds a head is an icon named *Show the tools*; the Tab walk of every screen may take 300 steps; the first page is at its size budget (M10-F223). Wave 1 started (2026-12-05), four Opus builders: WP-06 (documents on the server, migration 76) in `win2`, WP-07 (the page editor) in `win3`, WP-08 (the virus check, migration 77) in `win4`, WP-09 (S3-compatible storage, 78 if needed) in `win5`; the document migrations moved up by one, as WP-05 took 75. WP-06 is merged (2026-12-05, no fix round). WP-07 and WP-08 are merged (2026-12-06; clippy, Linux lint, a version on the virus check and the copied test helpers fixed after the first full run), and the full run is green with them. WP-09 (S3-compatible storage, `rusty-s3` and `ureq`, no migration) is merged (2026-12-06, one fix round), and the full run is green with it; wave 1 is done. A test of labels that needs an earlier one is M10-F225. Wave 2 started (2026-12-06), four Opus builders from `main` 5a43c5587: WP-10 (permissions, migration 79) in `win2`, WP-11 (links, mentions, following, ready-made pages, migration 80) in `win3`, WP-12 (document search, migration 81) in `win4`, WP-13 (versions, file locks, keeping and removal, migration 82) in `win5`. WP-03 (speed) moves to the gap between waves 2 and 3: other projects kept the computer busy after wave 1. WP-10, WP-12 and WP-13 are built and reviewed (code review each; security review WP-10 and WP-12; privacy review WP-13) and are in their first fix round; WP-10 lands first, then WP-12 and WP-13 rebase onto its one rule of document sight. WP-10 is merged (2026-12-06; one fix round, a short last commit, and three fixes after the first full run), and the full run is green with it, except a flaky relation-map test (M10-F227). WP-11, WP-12 and WP-13 are merged (2026-12-07; each two fix rounds and a short last commit, then fixes after the full runs: schema and list rules, four Rust tests, the keep-rules page, new visual pictures because the ready-made pages take IDs of the sample); the full run is green with them. Wave 2 is done. For the maintainer at the milestone review: *Delete them* of documents counts only what the administrator sees and only documents unchanged since the cutoff; the version of a ready-made page's DELETE goes in the query. WP-03 (speed, Opus, `win3`, migration 83 if an index is kept) started 2026-12-07 on a quiet computer, alone; WP-03 is merged and pushed (2026-12-10; table-order reads on SQLite 25 to 55 percent faster, no migration). Wave 3 started after it: WP-14 (AI and MCP over documents, `win2`, Opus), WP-15 (documents on screen, `win3`, Opus), WP-16 (files, versions, locks and the trash on screen, `win4`, Sonnet), WP-17 (finding and reaching documents, `win5`, Sonnet, migration 84); all four are merged and pushed (2026-12-13): WP-14 after one fix round (a write guard for the agents' REST routes, a lock guard), WP-15 after three (nested scrolling, the toolbar on narrow screens, the editor drawn before its first frame), WP-17 after two (the greeting shows once on a phone), WP-16 after four (a restriction saved from a stale read, an upload Cancel that did not cancel, a trashed document that looked live, rules said twice, Upload under *+ New*, the lock holder in the tree, finger-sized links). The private-data check reads two pattern files, a shared one and Bugaboo's own, outside the repository. The first-page budget is 270 KB (the maintainer, 2026-12-10). Two small layout shifts when a page editor opens on a phone are M10-F233. Wave 3 is done. Wave 4: WP-18 (pictures and accessibility of the document screens, `win2`, Sonnet) is merged and pushed (2026-12-13, three fix rounds: the page toolbar kept apart from the issue and comment editors, *Mentioned in* with the page's name, the Trash table alone flush, *Show changes* of an issue strikes the words a save replaces, one hook moves a pin; 104 reference pictures). Compare that shows raw Markdown, a cut row in the sidebar and search pieces without headings are M10-F234 to F236. Next: WP-19 (the exit, `win3`, Opus, alone on a quiet computer). Also pushed (2026-12-10): a fix that kept the description editor of one issue when another was opened, so a description could be saved into the wrong issue; serde_json, p521, serde and lettre updated for their advisories; the WebAssembly budget raised to 175 KB (the maintainer, 2026-12-10); two browser tests that depended on the date (calendar scroll, a plan around Christmas). For the maintainer at the milestone review: the undo preview of WP-14 takes 412 ms for 1,000 changes on the test store. For the maintainer at the milestone review: an exact name clash tells of a hidden sibling (accepted, architecture §12); *Delete this version* checks the keep period per version, not per document. To resume a builder of a new session: its folder and branch hold its commits; start a new Opus builder on the same package file, told to read `git log main..WINn` first. The maintainer decided on 2026-12-05: the first-page budget is 265 KB (M10-F223); the S3 store takes no library that brings chrono or humantime (their advisories are not accepted) and sends its requests through `ureq`, with ARCH-HTTP-EDGE allowing it in `bb-files`; WP-09 changes library. WP-03 (speed) waits for a quiet computer, between waves 2 and 3. The maintainer answered M11-Q1 to Q15 all as recommended (2026-12-04); WP-02 recorded them (merged 2026-12-04: ADR-0051, ADR-0052, 13 amendments, glossary, UX §4.8). The maintainer said build WP-20 and WP-21 as recommended (2026-12-04). The slow reads of whole projects are cut in WP-03 (M10-F150 to F153). Open points of the lead: M10-F207 to F209, F215.
- **`main`:** fast-forwarded to the last green `WIN1`.

## Work packages (M10)

| WP | Name | State | Folder / branch | Notes |
|----|------|-------|-----------------|-------|
| WP-01 | Decision records, words and the answers | done (2026-11-24; one review round) | `win1` / `WIN1` | Wave 0; docs only; ADR-0049, ADR-0050 |
| WP-02 | Releases on the server | merged (2026-11-25; two fix rounds, then one for the upgrade of saved issue pages) | `win2` / `WIN2` | Wave 1; Opus; migration 65 |
| WP-03 | Totals on the server | merged (2026-11-25) | `win3` / `WIN3` | Wave 1; Opus |
| WP-04 | Board and calendar on the server | merged (2026-11-25; one more commit after the review: one way to group a total, the board cursor) | `win4` / `WIN4` | Wave 1; Opus; the board by release waits for WP-07 (M10-F205) |
| WP-05 | The relation map on the server | merged (2026-11-25) | `win5` / `WIN5` | Wave 1; Opus; the screen's points M10-F201 to F203 go to WP-12 |
| WP-06 | Dashboards on the server | merged (2026-11-26; two fix rounds and a short last commit, then one fix for an access key on a share address) | `win3` / `WIN3` | Wave 2; Opus; migration 67; M10-F51 must be done before M10 ends |
| WP-07 | Deadline drivers and releases on the timeline | merged (2026-11-26; one fix round and a short last commit, then one fix for the head of the timeline in a low window) | `win2` / `WIN2` | Wave 2; Opus; migration 70; the bundle kept under its budget without raising it |
| WP-08 | *E-mail me this search* | merged (2026-11-26; three fix rounds: double e-mails, a lost e-mail, then a claim of each due time) | `win4` / `WIN4` | Wave 2; Opus; migration 68 |
| WP-09 | Pinned navigation | merged (2026-11-26; two fix rounds, the dashboard kind after WP-06, then one fix of whose a pin is) | `win5` / `WIN5` | Wave 2; Sonnet; migration 69; dashboard pins show once WP-13 gives dashboards a screen (M10-F86) |
| WP-10 | The board on screen | merged (2026-11-26; fix rounds for the review and the ci, then one for Enter while a card is held) | `win2` / `WIN2` | Wave 3; Opus; the board by release waits for the server (M10-F205) |
| WP-11 | The calendar and the releases on screen | merged (2026-11-26; fix rounds for the review and the ci) | `win3` / `WIN3` | Wave 3; Opus |
| WP-12 | The relation map on screen | merged (2026-11-26; fix rounds for the review and the ci) | `win4` / `WIN4` | Wave 3; Opus |
| WP-13 | Dashboards on screen | merged (2026-11-26; fix rounds for the review and the ci; the features of the first signed-in page put into few files, so WebKit shows it in about 6 s; a page held for good when the pins cannot be read fixed) | `win5` / `WIN5` | Wave 3; Opus; M10-F51 must be done before M10 ends |
| WP-14 | Pictures and accessibility of the new screens | merged (2026-11-27; one fix round: the pictures skipped outside Windows, the weekdays over a month, the steps of the phone calendar, IDs of the sample drawn from its seed) | `win2` / `WIN2` | Wave 4; Opus; 48 reference pictures, TEST-VISUAL |
| — | M10-F51: *Download my data* holds every part of a person's records | merged (2026-11-27; three fix rounds: the finds and open proposals of a rule go with it, the plan counts a part with its record) | `win4` / `WIN4` | Opus; migration 71 |
| WP-15 | Sample part 9, speed on 1 M issues, release 0.6.1, the exit demo | merged (2026-12-02; fixes in the exit: migration 73 for the text index on PostgreSQL, the private files of a data folder for the service, the timeline down to the bottom of its box, the README recordings, the fade of a cut box) | `win3` / `WIN3` | Wave 4; Opus; the release commit waits for the approval |

## Work packages (M9)

| WP | Name | State | Folder / branch | Notes |
|----|------|-------|-----------------|-------|
| WP-01 | Decision records, words, the UX gaps, the maintainer's answers | done (2026-11-18) | `win1` / `WIN1` (written in `win2`) | Wave 0; docs only |
| WP-02 | Backup, and restore from the command line | merged (2026-11-19, two fix rounds; the second builder took over for the fixes) | `win2` / `WIN2` | Wave 1; Opus; migration 54; rebases onto WP-03's links |
| WP-03 | The walk of a person's data, and *Download my data* | merged (2026-11-19; person links three fix rounds, *Download my data* two more; four Opus builders in turn) | `win3` / `WIN3` | Wave 1; Opus; migration 55; its person links land first |
| WP-04 | Keep and delete rules on the server | merged (2026-11-19, three fix rounds; landed with WP-03 in one run) | `win4` / `WIN4` | Wave 1; Opus; migration 56; rebases onto WP-03's links |
| WP-05 | The parts list, the notices and the VEX statements | merged (2026-11-18, two fix rounds; Sonnet) | `win5` / `WIN5` | Wave 1; Sonnet |
| WP-06 | *Switch off* and *Remove a person* on the server | merged (*Switch off* and the removal plan 2026-11-19, three fix rounds; the removal itself 2026-11-20) | `win3` / `WIN3` | Wave 2; Opus; migration 57 |
| WP-07 | Upgrades: a backup before migrating, the way back, the upgrade test | merged (2026-11-19, two fix rounds; a second builder took over for the fixes) | `win2` / `WIN2` | Wave 2; Opus |
| WP-08 | Signed releases, updates, the support period, vulnerability handling, secure defaults | merged (2026-11-19, two fix rounds; new installations start with AI apps and agents off, migration 59 keeps old ones on) | `win5` / `WIN5` | Wave 2; Opus |
| WP-09 | Correct your own data, and corrections by administrators | merged (2026-11-19, two fix rounds; a second builder took over for the fixes; first-page budget raised to 260 KB by the maintainer) | `win4` / `WIN4` | Wave 2; Opus; migration 58 |
| WP-10 | The privacy screens | merged (2026-11-20; one fix round, then a rebase onto the operations screens; open points M9-F91 to F93) | `win3` / `WIN3` | Wave 3; Opus |
| WP-11 | The operations screens: *Backups* and *About* | merged (2026-11-20; two fix rounds, then three for the ci: the settings lists, one scroll box, the parts list in the debug build) | `win2` / `WIN2` | Wave 3; Sonnet |
| WP-12 | *Support access* | moved to M14 (2026-11-18) | — | Draft kept in the M9 folder |
| WP-13 | Run as a service, proven on clean systems | merged (2026-11-22; one fix round; also keys without a passphrase, the real public keys, the WSL distribution of the release build, and no Windows code signing for 0.6.0, M9-F126) | `win4` / `WIN4` | Wave 3; Opus |
| WP-14 | The accessibility pass, the EN 301 549 report, the statement | merged (2026-11-22; one fix round; open points M9-F130 to F136) | `win3` / `WIN3` | Wave 4; Opus |
| WP-15 | Sample part 8, the long run, speed, the release candidate, the exit demo | code merged (2026-11-23): the sample part 8, the long run with a backup in the middle, the exit demo, the release notes; its measurements on 1 M issues found that backups through the page, the removal of a person and the walk of a person's data do not scale (M9-F144, F145, F51); their fixes are merged (2026-11-23) and measured (2026-11-24, architecture §11); the release candidate 0.6.0-rc.1 is built, signed and tried out (2026-11-24); next: the exit | `win2` / `WIN2` | Wave 4; Opus; measures alone on a quiet computer |
| WP-16 | Agents that wait for work, hand over and undo | merged (2026-11-20; two fix rounds, a second builder for the history of an agent and a third for the fixes) | `win4` / `WIN4` | Added 2026-11-19 from a tester's report; Opus; migration 62 |
| WP-17 | Several agents at once, and requests for agents by a program | merged (2026-11-20; one fix round) | `win5` / `WIN5` | Added 2026-11-19 from a tester's report; Opus; migration 61 |

## Work packages (M8)

| WP | Name | State | Folder / branch | Notes |
|----|------|-------|-----------------|-------|
| WP-01 | Decision records, words, the UX gaps, the maintainer's answers | done (2026-11-11) | `win1` / `WIN1` | Wave 0; docs only |
| WP-02 | A full run that is green, and the two small screen gaps of M7 | merged (2026-11-11, one fix round; one known failure left, M8-F10) | `win2` / `WIN2` | Wave 0; runs alone on a quiet computer |
| WP-03 | Dates and dependencies on the server | merged (2026-11-12, two fix rounds) | `win3` / `WIN3` | Wave 1; migration 49; starts once WP-02 is merged |
| WP-04 | Work times on the server | merged (2026-11-12, three fix rounds) | `win4` / `WIN4` | Wave 1; migration 50; privacy review |
| WP-05 | Own themes on the server | merged (2026-11-12, two fix rounds) | `win5` / `WIN5` | Wave 1; migration 51; security review |
| WP-06 | The plan on the server | merged (two fix rounds) | `win3` / `WIN3` | Wave 2; migration 52; privacy review |
| WP-07 | Work times and the time factor on screen | merged (two fix rounds; the time factor after WP-06 with one more) | `win4` / `WIN4` | Wave 2; lands after WP-06 |
| WP-08 | The theme editor | merged (two fix rounds and a small last commit) | `win5` / `WIN5` | Wave 2; security review |
| WP-09 | The timeline on a computer | merged (four fix rounds) | `win3` / `WIN3` | Wave 3 |
| WP-10 | People and warnings on the timeline, and the phone timeline | merged (eight fix rounds) | `win2` / `WIN2` | Wave 3 |
| WP-13 | Nothing moves under the cursor | first part merged (2026-11-14, many fix rounds); the folding head of the issue page and the list merged (2026-11-15, three fix rounds); the folding head of settings pages and the timeline merged (2026-11-15, four fix rounds); dragging under a folded head, the rows left in the table and M8-F128, F129 merged (2026-11-15, three fix rounds); the pass of first reads merged (2026-11-15, three fix rounds), so WP-13 is merged | `win5` / `WIN5` | Before the exit; the maintainer's report of 2026-11-13 |
| WP-11 | Touch everywhere | merged (three fix rounds) | `win4` / `WIN4` | Wave 3 |
| WP-12 | Sample part 7, the timeline under load, speed, the exit demo | merged (2026-11-16; Sonnet built the first part and stopped halfway in its fix round, two Opus builders finished it in four fix rounds); the speed measurement on a quiet computer is left for the exit | `win2` / `WIN2` | Wave 4 |

## Work packages (M6)

| WP | Name | State | Folder / branch | Notes |
|----|------|-------|-----------------|-------|
| WP-01 | Decision records, words, the security chapter, the UX gaps, the maintainer's answers | merged (written in `win5`, reviewed three times) | `win1` / `WIN1` | Wave 1; must be merged before wave 2 starts |
| WP-02 | Theme files like the sister project | merged (one fix round) | `win2` / `WIN2` | Wave 1; first code package, merged first |
| WP-03 | Dates, the time of day and the person's day | merged (one fix round) | `win3` / `WIN3` | Wave 1 |
| WP-04 | Speed edges and quiet upkeep | merged (one fix round) | `win4` / `WIN4` | Wave 1 |
| WP-05 | Time on issues on the server | merged (four fix rounds) | `win2` / `WIN2` | Wave 2 |
| WP-06 | Working hours on the server | merged (three fix rounds) | `win3` / `WIN3` | Wave 2 |
| WP-07 | Estimates and totals | merged (six fix rounds) | `win4` / `WIN4` | Wave 2 |
| WP-08 | The maintainer's decisions on settings screens, label squares and IDs | merged (three fix rounds) | `win5` / `WIN5` | Wave 2 |
| WP-09 | The timer and the work day on screen | merged (five fix rounds) | `win2` / `WIN2` | Wave 3 |
| WP-10 | The timesheet | merged (five fix rounds) | `win3` / `WIN3` | Wave 3 |
| WP-11 | The settings of working hours and time | merged (four fix rounds) | `win4` / `WIN4` | Wave 3 |
| WP-12 | Sample part 5, timers under load, speed, the exit demo | merged (four fix rounds; the time totals of a project are a known gap, M6-F186) | `win2` / `WIN2` | Wave 4 |
| WP-13 | The time fields in layouts and an estimate when an issue is made | merged (four fix rounds; the board card waits for a board, M6-F160) | `win3` / `WIN3` | Wave 4 |
| WP-14 | Numbered choices: *Cost center* as number and name | merged (four fix rounds; the first page made 3 KB smaller to fit its budget) | `win4` / `WIN4` | Wave 4 |

## Resuming a package marked "building" in a new session

Builder agents belong to the session that started them; a new session finds none running. For each package marked *building*:

1. `git fetch origin` in `bugaboo.win1`, then `git log --oneline main..origin/WINn`: are there pushed commits?
2. In `bugaboo.winN`: `git status --short` and `git log --oneline origin/WINn..WINn`: uncommitted or unpushed work?
3. If the work looks complete: run `cargo xtask check all` and `cargo xtask ci` in that folder, then start a reviewer. If it is partial: start a new builder in the same folder with the work package, telling it to continue from the existing commits and files.

## Open findings

Recorded with their target package in the follow-up tables of the milestone folders, for example [`milestones/M1/follow-ups.md`](milestones/M1/follow-ups.md) and [`milestones/M0/follow-ups.md`](milestones/M0/follow-ups.md).

## Open questions

- **Done on 2026-11-21:** *Windows Sandbox* is switched on (M9-Q17), and the Linux release build has a WSL distribution to run in.
- **At the exit of M9:** signing and publishing 0.6.0. There is no pass with a screen reader by a person before the first release (the maintainer, 2026-11-21): the accessibility statement says the screens passed the automated checks and were not yet tried with a screen reader.
- **Linux:** `cargo xtask ci` runs on Windows and in the WSL distribution of this computer (Ubuntu, without systemd), against both databases; the static Linux program is built there. A Linux service manager is proven in M9 in a throwaway WSL distribution with systemd (WP-13). The old question of M1 (no Linux installed) is closed.

## Next action

M10 wave 2 is merged. Next: start wave 3 (WP-10 to WP-13, the screens), each builder on the last `WIN1`. Release builds now rename the folders of the build computer and refuse a file that names one (SEC-BUILD-PATHS); the files of 0.6.0 were built again from their tag that way and replaced on the release (2026-11-26). The open points of M10 are in [`milestones/M10/follow-ups.md`](milestones/M10/follow-ups.md). Open points of M9 that wait for later packages: M9-F135, F136, F142, F143, F160, F161, F200 to F204, F209, F210.

The repository is public on GitHub, with GitHub Actions switched off and private reporting of security problems switched on (`SECURITY.md`). Before the push, every folder moved onto the one rewrite of the history; the old history is kept outside the repository. The push of a whole history reads every version of every file, so one old made-up example that a later rule reads as a profile path is listed as an old version in `tools/checks/private-exemptions.toml`.

## Decisions that still bind

Product

- Time and working hours (M6): theme files whose tokens may name tokens (Q1); *Time of day* in *Region* (Q2); *Activity* and *Cost center* as starter own fields (Q3); *Book time* (Q4); the timer (Q5); *Time left* and totals over visible issues only (Q6); *Billable* off at the start (Q7); the Germany preset with the two details of ArbZG §4 (Q8); past days with a reason, and nights (Q9); the role *HR* that nobody holds at the start, and *Totals only* (Q10); 2 years for work days (Q11); the exit demo with four more steps (Q12); what stays out (Q13). WP-01 writes each answer where it belongs.
- Fonts and themes follow the sister project: no font files shipped, its system font stacks word for word, a base theme file plus one file per built-in theme that only sets colors (`extends="default"`).
- Screens: a phone opens an issue as its full page (the side panel is for computers); on a phone list, *Group by* and *Spacing* move into the *Filters* sheet and the color legend opens from a *Key* button; the app's bar is hidden on the phone issue page; a group opens as a page like a person and a role; one pattern for *Who sees people* and *Field permissions*; label squares may use looser colors; the sidebar is shorter in a small window.
- Dates and clock follow the person's *Region* (one form per person); an issue ID is always in the code font.
- The search language accepts and shows glossary words with spaces and display case (`status group is not Done`, `priority is High`); the old forms keep working. It is a WebAssembly module of its own with a budget of at most 100 KB (ADR-0005, amendment M5, decision 7).
- The verb for something new is *Create* everywhere; code names that differ from the glossary were renamed before the API freeze.
- API v1 is frozen at `m4-done`: ARCH-API-FREEZE compares every later copy with the one at the tag.
- The *Window size* button is the way for screen-reader users to resize a dialog until the resize keys are tested with a screen reader.
- The first-page budget (PERF-04, 250 KB Brotli) stays; the message catalog is split by area, and each lazy area brings its own texts.
- People on the timeline (ADR-0030, M8: PLAN-10 to PLAN-15): the person on each bar and rows per person; away times with no reason stored (others see only *Away*), usual work days, public holidays; plan by effort; plan warnings with a person's choice of what to do; a time factor per issue for its assigned person that goes back to ×1 when the person changes; work hours per day and a share in the project per person (PLAN-15); the assigned person may always set the time factor as their own estimate.
- AI agents (ADR-0029, M7): two ways in, an AI app acting for a person and agents that work on their own, each with one responsible person and never more than that person's rights. Work comes only by *Hand over* (issues by ID) or a *Standing rule* (a saved search, proposals or a few named fields, runs out). Agents are never assigned; agent work is its own record with attempts, questions and a review (*Accept, Send back, Throw away*); every attempt is one run that can be undone. One person may drive several agents (*My agents*). Bugaboo does not run agents.
- The UX concept: controls 36 px with a mouse and 44 px with touch; short values save in place with Undo, long texts keep Edit and Save; rows tinted by status group and edged by priority; forms open as windows.
- Organization and permissions: a project lead may pick from every person and group in the organization when giving roles; *Sign out everywhere* also ends a person's access keys and a password change does not; keys can never invite people or change roles; changing a short name needs Change project settings plus the right to make projects at that level; JSON above 1 KiB is compressed except secret answers.
- Edit locks cover only the long text; stopping someone else's run of many changes needs *Manage people*; renewing issue IDs counts the version up but does not change *Updated*.
- A text whose part is not loaded (ADR-0028) throws in development and tests; in production it logs once and shows nothing.

Engineering

- SSOT, ODR and DRY are a mandatory review gate for all existing and new code (coding-standards §1). Every fix round gets its own gate check by a reviewer with a fresh context.
- The wording of history, notifications and e-mails lives once, in Rust that builds for wasm32 (the server for e-mails, the browser through `bb-wasm`). Dates, numbers and time zones stay in two implementations, held together by test vectors generated from Rust; this exception is recorded in an ADR and extends to the synchronous TypeScript `listText`, `durationText` and `ownValueText`. Short e-mails do not name the project.
- Code never writes down a path of the system; it asks the operating system (coding-standards §2, "No fixed paths", LINT-PATHS).
- Nothing is written outside a work folder; logs, scripts, pictures and programs go into its ignored `.work/`. A builder writes its commit message into a file in `.work/`.
- A screen package's report names the pictures it looked at; a branch with a red test is not pushed.
- A speed number counts only on a dataset made by the code that is measured, and the benchmarks run by hand at each milestone exit, on a quiet computer, are the check of it (there is no scheduled nightly run; the maintainer, 2026-11-11). A font named in the theme must be on the computer or shipped. One fix round per gate finding, and a docs-only round is read before the merge. A browser test waits for what it depends on before it stops the page's clock or reads in a second window (architecture §11).
- Links to published pages count as private: they are kept outside the repository (coding-standards §2), and the docs name the page instead. No private information in Git (CLAUDE.md); the agent memory lives in `.claude/memory/`.
- CSRF is a session-bound token (server-derived from the session, sent in `__Host-bb_csrf`, echoed as `x-csrf-token`, compared in constant time) plus an `Origin` / `Sec-Fetch-Site` check that fails closed.
- Security log entries are signed with a separate, non-rotating log key and anchored in an append-only file outside the database; the person in an entry is personal data (basis: legitimate interest, Art. 6(1)(f) with Art. 32).
- All UI theming lives in `design/theme.kdl` (KDL), compiled at build time.
- `webauthn-rs` 0.6.2 (pure Rust, MPL-2.0, free; M1-F36 done). RUSTSEC-2023-0071 stays an accepted risk.
- The check runner runs the selected checks side by side; META-SPEED times the same function.
- Playwright run by hand serves `web/app/dist`: run `npm run build` first (`cargo xtask ci` builds it as step 1).
