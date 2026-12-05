# WP-05 — Leftovers of the views that need a design

**Wave 0 · Folder / branch:** `bugaboo.win5` / `WIN5` · **Model:** Opus (a migration, a new read of permissions, a layout step, a change of a check)
**Features:** PLAN-13 (plan warnings), PLAN-06 (the card), ISS-16 (the relation map), QRY-06 (saved searches and their views). Follow-ups M10-F61, F66, F94, F111, F203, F207.

## Goal

Six points of M10 that need more than a small fix are finished: an accepted plan warning remembers its cause; the sentence of *Cannot fit* reads right on the due day; a person who may change layouts in one project gets *Customize › Card* on that project's board; the words of the map's lines no longer meet; *Kinds shown* are kept with a saved search; TXT-TERMS knows where a term of the glossary applies.

## Where

- **Owns:** migration **74** (`m0074_view_options_and_accepted_causes.rs`: the options of the view *Map* in a saved search, and the cause of an accepted warning), `crates/bb-core/src/saved_search.rs` (the options of *Map*), the accepted warnings of the plan (`crates/bb-core/src/plan/`, `crates/bb-app/src/plan/`), the sentence of *Cannot fit* in `messages/en.json`, a read of the person's permissions in the projects of a search (`crates/bb-app/src/access/`, a route under `/api/v1/me/`), the layout of the map (`web/app/src/features/relation-map/`), `xtask/src/checks/txt_terms*` and `tools/checks/terms-exemptions.toml`, `docs/glossary.md` (the form of an entry's bracket, if the check needs one).
- **Does not touch:** documents; the board read (WP-03); the board's *Customize* switch (WP-04).

## What is decided

- **F61, the cause of an accepted warning.** *Keep and accept* is kept for each issue, kind and cause: a *Delay* after an issue it waits for and a *Delay* after the date of its release are two causes, so accepting one fades only that one. Accepted warnings stored before migration 74 keep their meaning for every cause they faded (the migration writes one row for each cause), so nothing reappears after the upgrade.
- **F66, *Cannot fit* on the due day.** When the issue's due date is the very day what it waits for ends, the sentence says that no day is left: "WEB-284 is due on 14 Nov, the same day what it waits for ends, so no day is left for it." The words are a message of their own; the warning's rule does not change.
- **F94, *Customize › Card* for a project's permission.** The board reads, once, the person's permissions in the projects its search covers (a new read under `/api/v1/me/`, answering only the person's own permissions, never anybody else's, PRIV-13), and offers *Customize › Card* when the person may *Manage issue types, kinds of relation and layouts* in the project of the card's layout. The read is the one the documents' screens use too (WP-15), so it is written once.
- **F111, the words of the lines kept apart.** The layout of the map gains one step after the curves are placed: a word whose box meets another word or crosses another line near the middle slides along its own curve to the nearest free place, the same for the same answer; the picture never moves after it is drawn (`expectStill`), and the reference pictures of TEST-VISUAL are made again and reviewed.
- **F203, *Kinds shown* with a saved search.** The view *Map* gets its options in the saved search (ADR-0034, amendment 2026-11-24, item 1): the kinds shown and the steps away, written when the search is saved, read when it opens; an address that names other kinds wins for that visit, as for the other views. Round trip on both databases.
- **F207, a term that applies in one place.** A row of the glossary may say where its *Don't say* applies (for "state": the status of an issue), and TXT-TERMS reads that from the glossary instead of the six exemptions in `terms-exemptions.toml`, which go. No path of the code is written into the glossary: the bracket names a kind of place (for example `(in UI, for issues)`), and the check maps that kind to what it reads, in one table of the check with its examples.

## Tasks

1. Write the acceptance tests below.
2. Migration 75 on both databases, with the upgrade test of the accepted warnings.
3. The six points, one commit each; user docs where people see a change.
4. TXT-TERMS: the new bracket, its table, its bad and good examples in `tools/checks/fixtures/TXT-TERMS/`, the exemptions removed.

## Acceptance tests (write first)

- `plan_13_accepting_a_delay_after_a_release_keeps_the_delay_after_an_issue` and `plan_13_an_accepted_warning_stored_before_the_upgrade_stays_accepted_for_every_cause` (both databases).
- `plan_13_cannot_fit_on_the_due_day_says_no_day_is_left` (the message, from the plan's warning).
- `plan_06_a_person_who_manages_layouts_in_one_project_gets_customize_card_there` (e2e) and the server test that the read answers only the person's own permissions, for every starting role (SEC-MATRIX row).
- `iss_16 the words of two lines that cross never meet` (component test of the layout on generated maps: no two word boxes overlap; the same picture for the same answer) and `expectStill` on the map.
- `qry_06_the_kinds_shown_are_kept_with_a_saved_map` (both databases, round trip) and the e2e of opening a saved map.
- TXT-TERMS fixtures: "state" of an issue in the catalogue (bad), "state" of a release (good, without an exemption).

## Checks

DATA-MIGRATIONS, ARCH-DB-PARITY, ARCH-API-FREEZE, SEC-MATRIX, TXT-TERMS, META-CHECKS, TEST-VISUAL, THEME-ONLY.

## Docs to update

ADR-0034 (the options of *Map*), ADR-0043 (the cause of an accepted warning), architecture §10 (TXT-TERMS), the glossary's rule 4 if the bracket gains a form; the follow-up rows of M10 named above.

## Review

Code review with the SSOT/DRY/ODR gate: one read of the person's permissions per project for every screen that needs it; one table that maps a bracket to places; the options of *Map* in the record of the other views. Security review of the new read (it says nothing of other people and nothing of projects the person does not see).

## Personal data

None new.

## Depends on

Nothing. Runs beside WP-01, WP-03 and WP-04.
