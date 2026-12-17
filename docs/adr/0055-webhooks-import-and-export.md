# ADR-0055: Webhooks, import and export, and what the API promises

Status: **Accepted** · 2026-12-17 · refines NTF-03, NTF-04, NTF-05, [ADR-0007](0007-event-log.md), [ADR-0008](0008-api-first.md) and [ADR-0029](0029-ai-agents.md); the answers to M12-Q6 to M12-Q8 of [the M12 plan](../milestones/M12/README.md)

## Context

Other programs need to hear of changes, to work with issues, and to take data in and out. The outbox (ADR-0007) already feeds the history and the notifications. The API has a description made from the code and has not changed its meaning since it was frozen. What is missing is a way to be told, a way for files, and words for the authors of programs.

A webhook is a server that calls an address somebody typed in. That is a way to leak data and a way to reach into the organization's own network.

## Decision

### Webhooks

1. **Who and as whom.** Webhooks belong to the organization and are made by people with *Change organization settings*. Each runs as an agent of the organization (ADR-0029, amendment 2026-12-17) and sends only what that agent may read at the moment of sending. It needs no key of the agent; it stops while the agent is paused or stopped or *Agents of the organization* is off, not when a key runs out. Enforced by: ARCH-PERMS, SEC-MATRIX; the test `ntf_03_a_webhook_sends_nothing_its_agent_may_not_read`.
2. **What it hears.** The kinds of events chosen for it, and optionally one saved search: an event counts when its issue matches after the change. Enforced by: the test `ntf_03_a_webhook_hears_only_its_events_and_its_search`.
3. **What it sends.** JSON: an ID of the delivery, the kind of event, the moment, the project, the issue with its address, and the changed fields before and after. Names of people are left out, as *a person*, unless the administrator switches on *Send names of people* for that webhook. Long text is cut at 10,000 characters and says so. Enforced by: ARCH-API-OUT; the test `ntf_03_names_of_people_are_sent_only_when_switched_on`.
4. **Signed.** Each webhook has its own random key, shown once. The headers carry the moment and an HMAC-SHA256 of the moment, the ID and the body. The page *API* shows how to check it and asks receivers to refuse a moment older than five minutes. A new key can be made; the old one signs beside it for 24 hours. Enforced by: SEC-SECRETS; the test `ntf_03_a_signature_agrees_with_one_made_by_another_program`.
5. **Where it may go.** HTTPS with a valid certificate. Plain HTTP, and addresses of the organization's own network, only when the administrator allows them for that webhook. Never a link-local, unspecified or cloud metadata address. The rule is the one of the AI provider (ADR-0013), in one place for both, judged on the address the name resolves to at each call, and the call goes to exactly that address. No redirect is followed. Of the answer only the status is kept. Enforced by: the test `ntf_03_an_address_that_resolves_to_the_metadata_service_is_not_called`; review (one rule of outside addresses).
6. **When it fails.** Every answer but a 2xx within 10 seconds is a failure. A delivery is tried again after growing pauses for 24 hours. The order of deliveries is not promised; the ID and the moment let a receiver sort and drop doubles. A webhook with no success for three days is switched off and the administrators are told. A list shows the deliveries of the last 7 days with kind, issue, status and tries, without the content, and *Send again*; the issue is named only to a reader who sees it, otherwise the row says *an issue*. Enforced by: ARCH-EVENTS; the tests `ntf_03_a_failed_delivery_is_tried_again_and_ends_after_a_day` and `ntf_03_a_webhook_that_never_works_is_switched_off_and_told`.

### The API

7. **The promise.** Within `/api/v1` nothing is renamed, removed or tightened; routes and optional members are added, and a program ignores members it does not know. The page *API*, served by Bugaboo itself, says this, how to get a key, the limits, the errors and the signature of webhooks, and lists the routes from the description. No outside page and no published client package. Enforced by: ARCH-API-FREEZE, DOC-GENERATED.

### Import and export

8. **Import of a CSV file** needs *Import issues* in the project. The file holds at most 10,000 rows and 20 MB. The person pairs columns with fields; a row with an issue ID changes that issue, every other row makes one. A preview judges every row as the change itself would, names each problem with its row, and changes nothing. Unknown labels and choices are, as the person decides once, left out or made (which needs the right to make them). People are matched by their e-mail address, left empty when nobody fits, and the answer never says whether an address belongs to somebody the importer may not see. Enforced by: ARCH-PERMS, SEC-MATRIX; the tests `ntf_05_the_preview_names_every_problem_and_changes_nothing` and `ntf_05_an_import_tells_nothing_of_people_the_importer_cannot_see`.
9. **An import is one run** of the changes of many issues that exist (M3): a job that goes on after a restart, tells its progress, sends no notification for each issue, and is undone in one step. A program imports through the same routes as an agent of the organization with *Import issues*. Enforced by: ARCH-EVENTS; the test `ntf_05_an_import_is_undone_in_one_step`.
10. **Export of a list as CSV** gives the rows and columns the reader sees, at most 50,000 rows, to everybody who may see the list. A value that a spreadsheet would run as a formula gets a leading apostrophe, which the import takes away again. Enforced by: SEC-MATRIX; the tests `ntf_05_a_value_that_looks_like_a_formula_is_made_harmless` and `ntf_05_an_exported_list_imports_unchanged`.
11. **Export of a project** needs *Export a project*: one ZIP with JSON for each kind of record, the files and the documents with their versions, described by a schema inside it. It is made by a job, holds only what the person may see, carries the marks of text written with AI (COMP-09), is ready for 7 days for that person alone, and asks the person to confirm themselves, as *Download my data* does (ADR-0053, decision 10 for a person without a password). Working hours and time entries of others follow *Who sees people* and the permissions of time. Enforced by: ARCH-PERMS, SEC-MATRIX; the test `ntf_05_a_project_export_holds_only_what_the_person_sees`.
12. **Written down.** Every export and import is in the security log with who, what and how many rows. Enforced by: ARCH-EVENTS.

## Consequences

- The rule of outside addresses moves out of the AI part, so both use one.
- A receiver can get a delivery twice and out of order. Promising more would need a queue that stops behind one slow receiver.
- The library `csv` reads and writes the files; spreadsheets save in many small variants, which hand-written code gets wrong.
- Reading a project ZIP in again is M14.

## Alternatives considered

- **A webhook that sends only a note and an address** (M12-Q6, option a): safest, and useless to most receivers, which cannot ask back. Rejected.
- **Webhooks run as the person who made them:** they would stop, or send less, when that person leaves. Rejected.
- **Following redirects:** a checked address could send the call anywhere. Rejected.
- **A published client package:** one more thing to keep in step; the description makes one in any language. Not now.

## Enforced by

SEC-MATRIX, SEC-SECRETS, ARCH-PERMS, ARCH-EVENTS, ARCH-API-OUT, ARCH-API-FREEZE, DOC-GENERATED, DATA-MARKS; review (one rule of outside addresses). The package that builds webhooks adds a check of its own that holds their security tests by name, and names it here.

<!-- COMP-10 checked: nothing here ranks, evaluates or assigns people. -->
