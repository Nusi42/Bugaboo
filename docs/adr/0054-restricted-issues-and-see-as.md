# ADR-0054: Restricted issues, and looking at Bugaboo as somebody else

Status: **Accepted** · 2026-12-17 · refines SEC-05, SEC-07, PRIV-10, PRIV-13, [ADR-0004](0004-authorization.md) and [ADR-0025](0025-roles-groups-and-assignments.md); the answers to M12-Q1 and M12-Q11 of [the M12 plan](../milestones/M12/README.md)

## Context

A report of a security hole, a complaint about a person or a contract may stand in a project that many people see. SEC-05 closes such an issue to all but chosen groups. [ADR-0051](0051-documents.md) decided the same for documents and built the rule so that issues can use it. An issue shows in far more places than a document: lists, the board, the timeline, the calendar, the map, totals, releases, history, notifications, e-mails, exports, the assistant.

SEC-07 lets administrators look at Bugaboo as a person or a role sees it, to check what they set up. That is useful for exactly such restrictions, and it is also a way to look over somebody's shoulder.

## Decision

### Restricted issues

1. ***Restricted* narrows only.** An issue may be restricted to chosen groups. A person sees it when they see it without the restriction (the project, and *See issues* or having reported it) **and** are in one of its groups. Nobody is an exception: not the person who reported it, not the people it is assigned to, not an administrator. Enforced by: SEC-MATRIX; the test `sec_05_a_restriction_narrows_and_never_gives_more`.
2. **Who sets it.** The permission *Restrict issues* sets a restriction and takes groups away from one, also while an issue is being reported. Adding a group or lifting the restriction shows the issue to more people and needs *Decide who has which role*. Taking the last group away is lifting, and swapping a group is adding one. An undo that adds a group or lifts needs the same right, and is otherwise skipped with the reason. Both need sight of the issue. Whoever would lose sight of it by their own change is told first. Enforced by: ARCH-PERMS, ARCH-EVENTS (each change is in the history and the security log); the test `sec_05_opening_an_issue_to_more_people_needs_the_right_to_decide_roles` (with the last group and an undo).
3. **One condition of sight.** The restriction is a part of the one condition of sight of issues (`sight_condition` in `bb-store`, `sees_issue` in `bb-policy`). No read checks it beside them. Enforced by: SEC-MATRIX with the property test `sec_05_nothing_tells_of_a_restricted_issue`, which compares every answer with the answer of a world without the hidden issues; review (a second check of a restriction is a finding).
4. **Nothing tells of a hidden issue.** Its ID answers like one that does not exist. A chip is plain text, a relation, a parent and a part are left out, a total does not count it, a file of it is not found, and nobody is told of it in a notification or an e-mail, also not in one that waits to be sent when the restriction is set. With counting issue IDs (ADR-0021) the gap in the numbers stays, as for an issue in the trash; the window of the restriction says so. Enforced by: SEC-MATRIX, ARCH-NO-COUNTERS; the test `sec_05_an_e_mail_that_waits_is_not_sent_to_somebody_outside`.
5. **Parts of a restricted issue.** A new part starts with the groups of its parent; until it is created, whoever makes it may only take groups away, and not the last one, unless they may decide roles (decision 3). Nothing above an issue limits its groups later. Restricting an issue that has parts asks whether those the person sees follow; parts they do not see are neither counted nor changed. A part is not restricted by its parent on its own: a part that can be seen while its parent cannot shows no parent. Enforced by: SEC-MATRIX; the tests `sec_05_a_new_part_starts_with_the_groups_of_its_parent` and `sec_05_parts_the_person_does_not_see_are_not_counted`.
6. **People.** Only somebody who sees the issue can be assigned or mentioned with effect. Restricting an issue keeps the people it is assigned to as they are; those outside the groups no longer see it, and the window names them before. *Download my data* holds the texts a person wrote in an issue they no longer see, without its ID, its state or anything others wrote, also when they reported it. Enforced by: the test `sec_05_only_people_who_see_the_issue_are_offered`, `priv_03_download_my_data_tells_only_the_persons_own_texts_of_a_hidden_issue`.
7. **AI.** A restricted issue may be kept from AI (*Never sent to AI*, AI-03), as a restricted folder can. Otherwise the assistant and AI apps read it with the rights of their person. Enforced by: ARCH-AI-TOOLS, TEST-PROMPT-INJECTION; the test `sec_05_an_issue_kept_from_ai_is_never_given_to_a_tool`.

### See as …

8. **A role or a person, to look only.** The permission *See as someone else* (starting role *Administrator*; no key, no app and no agent holds it) opens a view that shows Bugaboo as a role in a project, or as a person, sees it. Every request of the view that would change something is refused by the server, in one place, before the use case runs. Enforced by: SEC-MATRIX (every changing route is refused in the view), ARCH-PERMS.
9. **Never more than both may see.** What the view shows is what the chosen person or role may see **and** the viewer may see. The frame says: *"Things you may not see yourself are left out."* It names no number of them. Enforced by: SEC-MATRIX; the property test `sec_07_the_view_shows_at_most_what_both_may_see`.
10. **What is private stays private.** Never shown: notifications, drafts, private saved searches and dashboards, pins, *Recently opened*, working hours and own time entries, questions to the assistant, sign-in data and *My settings* of the person. The view shows the page as it is for a person who has none of these. Enforced by: SEC-MATRIX; the test `sec_07_nothing_private_to_the_person_is_shown`.
11. **It is told and written down.** Looking as a person needs a reason, at most 200 characters. The person gets a notification with who looked, when and why; it cannot be switched off. The security log has the start and the end. The view of a role needs no reason and tells nobody. A view ends after 30 minutes or with the session. Enforced by: ARCH-EVENTS; the test `sec_07_the_person_is_told_who_looked_and_why`.

## Consequences

- An administrator outside the groups cannot find a restricted issue, and sees only in the security log that an issue was restricted, by its internal ID and the names of its groups, without its title. When the last member of its groups leaves, an administrator puts somebody into the group.
- A group that restricts issues cannot be deleted, as for documents, until no restriction names it.
- Every read of issues gains a condition. It costs something on a million issues, and it is measured before anything stands on it.
- *Check access* names the restriction as a reason only to somebody who sees the issue.

## Alternatives considered

- **The reporter and the assigned people always see it** (M12-Q1, option b): friendlier, and a second rule beside the one of documents, with an assignment that silently opens an issue. Rejected.
- **A project for secret things:** works today, and tears the issue away from its board, release and parts. It stays possible.
- **A view as a role only** (M12-Q11, option b): does not answer *"why does Ben not see this?"*. Rejected.
- **A view that tells nobody:** the security log alone protects nobody who cannot read it. Rejected.

## Enforced by

SEC-MATRIX, ARCH-PERMS, ARCH-EVENTS, ARCH-NO-COUNTERS, ARCH-AI-TOOLS, TEST-PROMPT-INJECTION, PERF-BENCH; review (one condition of sight; one place that refuses changes in the view).

<!-- COMP-10 checked: nothing here ranks, evaluates or assigns people. -->
