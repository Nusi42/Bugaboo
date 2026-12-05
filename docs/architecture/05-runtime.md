# Runtime

How the parts work together in the most important situations.

## Reading an issue

```mermaid
sequenceDiagram
  participant B as Browser
  participant A as bb-api
  participant U as bb-app
  participant P as bb-policy
  participant S as bb-store
  B->>A: GET /api/v1/issues/WEB-142?fields=title,status,priority
  A->>A: session → actor (or 404-style error)
  A->>U: get_issue(actor, WEB-142, fields)
  U->>P: may actor view WEB-142?
  P-->>U: yes + field mask
  U->>S: load issue (only requested ∩ visible fields)
  S-->>U: row
  U-->>A: Authorized<IssueView>
  A-->>B: 200 JSON + ETag (hidden fields never serialized)
```

If the actor may not see the issue, the answer is the same "not found" as for an issue that doesn't exist (SEC-MATRIX).

## Searching

```mermaid
sequenceDiagram
  participant B as Browser (Simple or Advanced search)
  participant A as bb-api
  participant Q as bb-searchlang
  participant P as bb-policy
  participant S as bb-store
  B->>A: search text or syntax tree
  A->>P: readable fields of the actor
  A->>Q: parse + check against catalogue
  Q-->>A: syntax tree, or "There is no field called …"
  A->>P: visibility predicates (projects, restricted issues)
  A->>S: compile tree + predicates → one SQL query
  S-->>A: page of rows + next cursor
  A-->>B: rows (only requested ∩ visible fields)
```

- Sorting, grouping and totals are only allowed on readable fields.
- Every query has a time limit, a page-size cap and a complexity limit.
- The browser runs the **same parser** (WebAssembly) for instant feedback; the server's answer is the one that counts.

## Changing something

```mermaid
sequenceDiagram
  participant B as Browser
  participant A as bb-api
  participant U as bb-app
  participant P as bb-policy
  participant S as bb-store
  participant O as Outbox consumers
  B->>A: POST change status (version in the body)
  A->>U: change_status(actor, cmd)
  U->>P: may actor make this status change? (who can do it, only if …)
  U->>S: BEGIN · check version · apply · "must be filled in" rules
  U->>S: append domain event (+ outbox row) · COMMIT
  U-->>A: Authorized<IssueView>
  A-->>B: 200 (or 409 "Ben changed this a moment ago")
  S-->>O: outbox → history, notifications, webhooks, security log, search index, live updates
```

- **Optimistic locking:** every entity has a version, and every change sends the version it read in its body (`version`, ARCH-VERSIONED). A stale version gives the plain-language conflict message and, with it, who changed the record, when, which fields and the values now (ADR-0019 amendment M3); the browser writes the sentence from them.
- **"Then automatically …"** actions run as part of the same use case, as the same actor.
- **Consumers** filter by the **receiver's** permissions before sending anything (e-mail, webhook, live update).

## The assistant proposes, the person decides

```mermaid
sequenceDiagram
  participant B as Browser
  participant U as bb-app assistant
  participant C as Context builder
  participant L as AI provider
  B->>U: "Summarize the comments on WEB-142" (a typed question)
  U->>C: collect context as the actor
  C->>C: drop hidden fields and fields excluded from AI · fence untrusted text
  U->>L: prompt + tool list (read tools run, write tools return proposals)
  L-->>U: answer + proposed change (priority → Critical)
  U-->>B: answer (labelled AI) + proposal card
  B->>U: Apply
  U->>U: normal change_status / update path as the actor, marked "via assistant"
```

The conversation lives in the open panel only and is not stored on the server (M7-Q6); each tool call is logged without its content (§7, *AI*).

Outside AI apps (MCP) use the same tools through `bb-mcp`. A call runs as the person narrowed by the app's grant or key (*See only* or *See and change*, ADR-0042); a tool that changes something runs directly only with *See and change*, and every change of the session belongs to one run.

## An agent works on a handed-over issue

```mermaid
sequenceDiagram
  participant P as Person (browser)
  participant W as bb-app agent work
  participant A as Agent (outside, MCP)
  participant R as Tool registry
  participant S as RunStore
  P->>W: Hand over WEB-142 to Fixer (brief, what it may do, budget)
  W-->>A: changes since: WEB-142 handed over
  A->>R: take WEB-142 (with its version)
  R->>W: start an attempt as the agent (person ∩ work ∩ limits)
  W->>S: open run (Attempt, Fixer of Ada)
  A->>R: ask "Which browsers?"
  R->>W: Waiting for you · notify Ada
  P->>W: answer (joins the brief)
  A->>R: change_status / add_comment (preview first, then for real)
  R->>R: judged as the agent, marked "Written by an agent"
  A->>R: attach Check "tests" passed · report "ready"
  W->>S: close run
  W-->>P: Ready for review
  P->>W: Throw away
  W->>S: preview undo, then undo (skips what somebody changed since)
```

*Accept* ends the hand-over and moves the status to the one the reviewer picks (the workflow's proposal first); *Send back* starts a new attempt with the note in the brief. A standing rule runs the same way from its matches (`agents.rule-matches`), with proposals by default.

## Editing long text (edit locks, ADR-0019)

```mermaid
sequenceDiagram
  participant A as Ana's browser
  participant S as Server
  participant B as Ben's browser
  A->>S: first keystroke in Description → take lock (POST /edit-locks)
  S-->>A: lock token (60 s lease)
  loop every 15 s while editing
    A->>S: heartbeat (renews lease) + private draft; the answer carries the notes of others
  end
  B->>S: open WEB-142
  S-->>B: "Ana is editing the description" (read-only for Ben)
  A->>S: save (text + lock token + base version)
  S-->>A: saved, new version → "Saved"
  S-->>S: lock released
  Note over A,S: If heartbeats stop (tab closed, network lost), the lease runs out and the lock frees itself.<br/>A save with an expired or taken-over token is refused; Ana's text stays as her draft with "Compare and save".
```

- **Short values** use only the version check (no lock).
- **One mechanism for any record:** a lock and a draft are about one *part* of a record named by its kind and ID (`EntityRef`), so issues, comments and documents use the same routes (`/edit-locks`, `/drafts`). A kind of record says where it sits, which version it has and what a person needs to change it by implementing `EditableRecords`; the kinds `bb-app` keeps itself (project, issue, comment, layout, field, label, tag, …) are built in, and a program adds none of them: `EditableRecords` is for the kinds a later package brings. The lease and the heartbeat are the state of an open editor and write no domain event; *Edit anyway*, *Ask … to finish* and an administrator's release are facts others can learn from, so they are commands with an event, and the release is also in the security log. Expired lock rows are deleted when the next lock is taken; a draft is kept 30 days after its last change and deleted by the job `editing.purge-drafts` (and ignored when older). Enforced by: TEST-EDIT-LOCKS.
- **Notes at the next heartbeat:** *Ask … to finish* and *Edit anyway* leave a note for the person who was editing; the heartbeat hands it over once. The heartbeat keeps the text so far as the person's draft also when the lock is gone, and a refused save keeps its text as the draft: nothing typed is dropped. Enforced by: TEST-EDIT-LOCKS.
- **Saving long text** goes through `Ctx::save_text`: inside the change that writes the record it checks the lock token, runs the write (which checks the version) and lets go of the lock and the draft; a refusal is `edit.lock-lost`, `edit.taken-over` or the structured `edit.version-changed`. Enforced by: ARCH-VERSIONED, TEST-EDIT-LOCKS.
- **The page editor** (DOC-01, ADR-0011 and ADR-0009 amendments 2026-12-04) sits on the same controller of long text (`web/app/src/shared/editing/long-text.ts`): `@bugaboo/editor` takes the page's Markdown and gives Markdown after every change (`onText`), and knows no route; the lock is taken on the first change by the controller, as for a description. The editor opens a page through `bb-markdown` in WebAssembly (`bb-wasm-editor`, loaded with the editor's chunk): the Markdown becomes the editor's document, every change is written back as Markdown in the one normal form, and a page changed back gives the very text it started from, so the controller sees no change and takes no lock. A page the editor cannot hold whole (raw HTML, a footnote, a heading of level 5) opens as its Markdown in a plain box with the sentence why. Issue IDs typed or pasted become chips at once; their status and title come from a reader the screen gives (`ChipReader`), for the reader of the page.
- **Confirmed saves:** the browser shows changes at once as *Saving…*, then *Saved* when the server confirms, or a plain explanation (conflict, lock lost, offline) that keeps the person's text.
- **Checking versions:** every 30 s and on focus, the browser asks (`POST /versions/check`, up to 50 records) for the current versions of what's on screen; a newer version by someone else shows *"Ben changed this after you"*.

## Working hours

The decisions are [ADR-0035](../adr/0035-time-on-issues-and-working-hours.md), decisions 5 to 8; this is how a work day moves through the server (`bb-app::working_hours`, the rules in `bb_core::working_time`).

1. *Start work day* creates a work-day record for the person's day of now (the person, the start, the time zone of the person), or reopens that day with a new period when it was ended already (ADR-0035, decision 5). If the person's last work day was never ended, the browser first asks when it ended, and that answer is a change of a past day (step 4) before the new day starts.
2. *Start break*, *End break* and *End work day* add to the same record; the timesheet's *Work day* rows take the same values typed later. Every change is a command with a version and an event (ARCH-VERSIONED, ARCH-EVENTS).
3. In the same change, the **working-time rules** of the organization (the numbers of its preset, from the settings registry) are checked for the day and the days next to it. Broken rules become warnings stored with the day; nothing is blocked.
4. A change that asks for a **reason** (ADR-0035, decision 7) carries it; the event keeps the old values and the reason, and when the person who changes it is not the person of the day, the notifications reader tells that person (ADR-0033).
5. The page *Working hours of others* reads another person's days only for a holder of *See working hours of others*, as *Totals only* allows (ADR-0035, decision 8); a change there needs *Change working hours of others* and goes through steps 2 to 4.
6. Nothing deletes a work day by itself. After the keep period an administrator deletes old work days from the settings page, with their breaks and the events of their changes (ADR-0035, decision 7).

## Work times

The decisions are [ADR-0030](../adr/0030-planning-with-people.md), decision 2 and its amendment M8; this is how the work times of a person move through the server (`bb-app::work_times`, the rules in `bb_core::work_times` and the public holidays in `bb_core::holidays`).

1. A person reads and enters their own usual work days, work hours and away times; nobody else's access key reaches them. Another person's are read as *Who sees people* allows for the kind *Work times* (*Hidden* answers like a person that does not exist) and show an away time only as *Away* with its days: no note, no reason (the record has none) and nobody who entered it.
2. Somebody with *Enter work times for others* enters and changes usual work days, work hours and away times of others, never reads or writes the note, and the person hears of it through the reader of the outbox (ADR-0033, amendment M8). The events never hold a note.
3. A share is set on *Project members* by somebody who decides who has which role in the project. It counts as nothing while the person has no role there and counts again when a role comes back; nothing deletes it.
4. The plan reads work times only through `Ctx::work_minutes`, which asks the port `WorkTimesStore` for the records of the people and the days once and works the minutes out with `bb_core::work_times::minutes_on`: usual work days times work hours times the share, minus away times and the public holidays of the person's setting *Holidays*.
5. The daily job `work-times.delete-old-away-times` deletes each away time with its note, the events of its changes and the notifications about it one year after its last day. Shares and work hours are deleted only by `delete_work_times_in`, which *Remove a person* calls inside the change that ends the membership.

## Removing a person (GDPR)

1. An admin chooses *Remove a person*. `bb-app::privacy` builds a **plan** from the personal-data marks: what will be deleted now, what will be anonymized, what must be kept by law and until when (DATA-MARKS; legal keep periods: review (compliance.md lists them)).
2. The admin confirms. A background job runs the plan in steps; each step is idempotent and logged.
3. The person's name becomes *Former user K7Q2* everywhere (a tombstone record replaces the user). Records under a legal hold are deleted by the normal deletion schedule.

## Live updates (built last)

The outbox feeds a small in-memory hub. Each open browser tab holds one Server-Sent Events connection and subscribes to what is on screen. Every event is checked against the subscriber's permissions, then sent as a small "this changed" note; the browser refetches only what it shows.
