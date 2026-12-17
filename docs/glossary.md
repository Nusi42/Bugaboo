# Glossary — Bugaboo Words

Status: **Draft for review** · This file is the **single source of truth for naming**.

Rules:

1. **Plain language always.** Write for someone less technical than the average person.
   Use a technical word only if it is genuinely common outside software tools (for example
   *issue*, *workflow*, *dashboard*, *passkey*).
2. **Don't copy other vendors' naming.** Bugaboo has its own, plain vocabulary.
3. **The UI, user docs, API names and code all use these words.** A new concept gets an
   entry here *before* it is named anywhere else.
4. The "Don't say" column feeds the terminology check in the hooks
   (coding-standards §7). Those words fail the check when they appear in the message catalog,
   in the user docs or in API names (paths, schema names, property names, enum values, operation IDs, parameter names); a word inside a
   longer word does not count. A bracket at the end of a cell says where an entry applies:
   `(in UI)` and its kind are checked, the others (`(as object)`) are left to review. A bracket may
   also name the kinds of thing the word is right for, after `right for`
   (`state (in UI, right for releases, agents and apps)`): the check still reads the word
   everywhere and leaves out only the places of those kinds, which the table of the check
   (`xtask/src/checks/txt_terms/places.rs`) names; the glossary names no path of the code, and a
   kind the table does not know fails. Code names
   (the types, functions, constants, modules, enum variants, files and folders that Rust and
   TypeScript declare here, and the message keys) are read for an entry only when its bracket says
   `code` (`(in UI and code)`), because most entries are ordinary words of programming (*state*,
   *token*, *link*) that are right in code; a name is cut into words (`ManyChangeRun` reads *many
   change run*). A word that is right in another sense gets a reason in
   `tools/checks/terms-exemptions.toml`. Enforced by: TXT-TERMS.

---

## Work items

| Say (UI term)            | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Issue**                | Anything being tracked: a bug, a task, an idea                     | ticket, work item                  |
| **Issue ID**             | The readable ID of an issue: the project's short name plus a counting number (`WEB-142`) or a random code (`WEB-K7Q2X`), chosen per project | issue key, ticket number (in UI and code) |
| **Counting / Random IDs**| The two ways a project gives out issue IDs. Random IDs don't reveal how many issues exist | sequence, auto-increment (in UI) |
| **Sub-project**          | A project inside another project; it inherits settings and permissions unless changed | child project, component, space |
| **Short name**           | The letters that start a project's issue IDs and its address (`WEB`, `/p/WEB`): 2 to 10 capital letters or digits, starting with a letter, unique in the organization. It can be changed; the old one keeps working and stays with the project | project key |
| **Top level**            | Where a project that is inside no other project sits               | root project (in UI)               |
| **Move** (a project)     | Put a project inside another one, or at the top level. Before it happens, Bugaboo says who gains or loses access | re-parent, reparent (in UI) |
| **Overview** (of a project) | The page of a project at `/p/WEB`: its name, short name, where it sits and its sub-projects | dashboard (for this page), home of a project |
| **Preview** (of a text)  | How a description, a comment or a long text will look once it is saved: the *Preview* tab next to the text box of the editor. It is made by the same program that shows the saved text, so it is what others will see. Not the *Preview* of a move | live view, render |
| **Preview** (of a move)  | What Bugaboo shows before a move happens: a sentence on top that says how many people change, then, grouped by person, who gains or loses access or changes role and which fields and people information change for whom, ten people at a time with *Show all*. The move asks for the version of the preview that was read | dry run, simulation, impact analysis |
| **Preview** (of a change to many issues) | What Bugaboo shows before a rename, a combination or a change to ticked issues happens: a sentence on top (*118 issues will change, 2 will be skipped*), then each issue with what happens to it, ten at a time with *Show all*; an issue that is left alone says why. Made with the one component of the long preview | dry run, simulation |
| **Stopped** (a change to many issues) | The state of a change that goes on in the background and was ended before its last issue: by the person who asked, by somebody who manages people (the permission *Manage people* covers the things another person started), or because the person signed out everywhere or changed their password. What was changed stays, the rest is left alone. The answer of stopping holds the state only, never the counts | cancelled, aborted |
| **Where you are**        | The line at the top that names the page you are on and the pages above it (*ACME › Website › Project settings*). It names only what you may see | breadcrumb (in UI) |
| **Issue type**           | What kind of issue it is. Defaults: *Bug, Task, Feature, Goal*     | —                                  |
| **Offered in**           | Where an issue type or a label group is offered: lines for the whole organization or a project (and the projects inside it); a project follows the one above it until it has a line of its own. A project that does not offer a type does not show it in *New issue*; issues keep the type they have | enabled for, available in (as UI label) |
| **Goal**                 | A big piece of work that groups other issues under it              | epic, initiative, story            |
| **Sub-issue / parent**   | An issue that belongs under another one                            | sub-task, child story              |
| **Related issues**       | Issues connected to this one                                       | issue links (as UI label)          |
| **Relation**             | One connection between two issues                                  | link, edge |
| **Kind of relation**     | What the connection means. Each kind has a name for both directions: *blocks* / *is blocked by*, *duplicate of* / *has duplicate*, *causes* / *is caused by*, *related to* | link type |
| **Date effect**          | What a kind of relation does to dates on the timeline: none, or *Must finish first*. The starting kind *blocks* has *Must finish first*, and an organization may give it to one other kind (ADR-0043) | dependency type, link behaviour (in UI) |
| **Dependency**           | A relation whose kind has a date effect. The timeline draws it as an arrow from the issue that must finish first to the one that waits; the issue page and the relation map show the same relation | predecessor, successor (in UI) |
| **Relation map**         | A picture of everything connected to an issue, step by step, in columns by steps away: the same answer always gives the same picture, and nothing moves by itself (ADR-0009, amendment 2026-11-24) | graph, network, link cloud, dependency graph |
| **Kinds shown**          | The chips above the relation map that choose which kinds of relation it walks and draws; *part of* (the sub-issues) is one of them. Not *Follow*, which is hearing of changes to an issue | follow (on the map), link types, relation filter (in UI) |
| **Start from here**    | On the relation map: make the issue you point at the start of the map, so the steps away count from it | center (on the map), focus (on the map), Put in the middle, re-center, re-root (in UI) |
| **Steps away**           | How many relations lie between two issues on the map: 1, 2, 3 or *Everything*, which is 5, the limit of the search language; a map holds at most 200 issues | depth, hops, degrees               |
| **Assigned to**          | Who is working on it                                               | assignee (in UI and code)          |
| **Reported by**          | Who created it                                                     | reporter                           |
| **Follow / followers**   | Get notified about changes to an issue or document                 | watch, watchers                    |
| **Release**              | A planned version of the product, e.g. *2.4*: made in one project and offered in it and its sub-projects (ADR-0049). Not a release of Bugaboo itself | fix version, version (as object)   |
| **Found in release**     | The releases where a bug was seen; an issue can name several        | affects version                    |
| **Planned for release**  | The one release that should contain the fix or feature             | fix version, target version        |
| **Release date**         | The planned day of a release: a calendar date with no time of day. A release with one stands on the timeline as a diamond and on the calendar as a mark | due date (for a release), ship date, launch date (in UI) |
| **Released on**          | The day a release was marked *Released*, kept beside its *Release date* | shipped on, go-live date (in UI) |
| **Planned** / **Released** / **Retired** (a release) | The three states of a release: *Planned* when it is made; *Released* once it is out (the day is kept as *Released on*); *Retired* when it is no longer offered for new choices, while the issues that name it keep it (ADR-0049) | archived, unreleased, shipped (in UI) |
| **Manage releases**      | The permission to make, rename, date, mark and retire the releases of a project, and to delete one that no issue names | manage versions, release admin (in UI) |
| **Start date**           | The built-in field with the first day of work on an issue: a calendar date, with no time of day (ADR-0043) | begin date, kick-off (in UI) |
| **Due date**             | The built-in field with the day an issue should be done: a calendar date, with no time of day. Nothing moves it but a person or a tool that sets it; on the timeline a goal's due date is a diamond (ADR-0043) | target date, deadline date (in UI) |
| **Visibility**           | Who may see a single issue, folder or document. *Restricted* issues, folders and documents are visible only to chosen groups (documents from M11, ADR-0051; issues from M12, ADR-0054) | issue security level |
| **Tags**                 | Free words anyone can add (`login`, `slow`)                        | —                                  |
| **Labels**               | A fixed list of words managed by admins                            | components                         |
| **Fields**               | The pieces of information on an issue. *Own fields* are those an organization adds | custom field (UI), attribute |
| **Choice**               | One of the values a *Pick one* or *Pick several* field offers (*Critical*, *Major*), with its color and icon | enum value, list item (in UI) |
| **Choice colors**        | The twelve colors a choice, a label or a tag can have, by their plain names: *Pink, Blue, Green, Orange, Purple, Teal, Coral, Yellow, Sky blue, Lime, Gray, Sand*. Each reads well in every theme and is told apart from the others at a glance | category color, color 1 (in UI) |
| **Combine with another choice** | Move every issue from one choice, tag or label to another, then retire the first one | merge (in UI) |
| **Retire**               | Stop offering a choice, label, issue type, field, kind of relation or release for new issues while old issues keep it | archive, deprecate (in UI) |
| **Look** (of a field)    | How a field's value is shown: *Badge, Pill, Plain text, Progress bar, Avatar* | display style, renderer |
| **Label group**          | A named group of labels (*area*, *platform*); a bare *Group* always means people | category (for labels) |
| **Label group to pick one from** | A label group of which an issue can have only one label (*area: login* or *area: billing*); the screens say *Pick one* on its switch | pick one group, exclusive group, mutually exclusive |
| **Comment**              | What people write under an issue; it can be changed later, and its earlier versions are kept | note (for this), reply |
| **Mention**              | Naming a person, group or role in a text with `@`, so they find it under *Mentions* | ping, tag (for people) |
| **History** (of an issue) | The comments and changes of an issue in time order, with the tabs *Everything · Comments · Changes*; changes to fields you can't see are left out | activity (for this), audit log (in UI), timeline (for this) |
| **Change many issues**   | Select several issues and change them together, after a preview that says what happens to each one | bulk, bulk edit, mass update (in UI and code) |
| **Add a field**          | The quiet line on an issue that offers the fields you may fill in that are still empty | — |

## Statuses and workflows

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Status**               | Where an issue stands right now (*Open*, *Fixing*, *Testing*, *Done*) | state (in UI, right for releases, agents and apps) |
| **State** (of a release, of agent work, of an agent) | Where a release (*Planned*, *Released*, *Retired*), a piece of agent work (*Waiting for you* and the others) or an agent (*active*, *paused*, *stopped*) stands, and whether a hand-over, a standing rule or a proposal of agent work is still open or has ended. Only for these; where an issue stands is its *Status*, and the row of *Status* names these places as the ones where the word is right | — |
| **Status group**         | Every status belongs to one of: *In progress*, *Not started*, *Done* (the order a list shows its groups in; sorting and comparing use another, see architecture 04 *search*) | status category, To Do         |
| **Workflow**             | The statuses an issue type can have and the allowed changes between them | —                            |
| **Status change**        | Moving an issue from one status to another                         | transition                         |
| **Who can do it**        | Rule: which people may make a status change                        | condition                          |
| **Only if …**            | Rule: something that must be true first                            | condition                          |
| **Must be filled in**    | Rule: fields that need a value first. The box is named *Customer (required)*, and a refusal says *Must be filled in* at that box | validator                          |
| **Ask for**              | Fields shown in a small form during the status change              | transition screen                  |
| **Starting workflow** (docs only, before M4) | The workflow every issue type used before M4: *Open*, *In progress*, *Done*, and any status can follow any other. Since M4 the UI says *starter workflow*: the workflows that come with Bugaboo, such as *Simple* | default workflow (in UI) |
| **Starter workflows**    | The workflows a new organization starts with, as copies it may change: *Simple*, *Bug* (with *Testing* and *Won't fix*) and *Development* (with *In review* and *Testing*) | template, scheme (in UI) |
| **Publish** (a workflow) | Make the changed workflow count; until then the changes are a draft only the editor sees | deploy, activate (in UI) |
| **Try it** (a workflow)  | Pick an issue and a person and see which status changes they would get, and why | simulate, dry run (in UI) |
| **Then automatically …** | Actions that run after the change (assign, notify, fill a field)   | post-function                      |
| **Automations** (later)  | Rules that run on a schedule or event                              | —                                  |

## Finding and showing issues

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Search**               | Finding issues. *Simple search* uses filter buttons; *Advanced search* is typed text | query (in UI)    |
| **Filter**               | One condition in a search, shown as a button (`Status: not Done`)  | clause, predicate (in UI)          |
| **Words box**            | The box first in every search bar that finds issues by the words of their title and description (`title contains "…" or description contains "…"`) | keyword search, full-text box (in UI) |
| **Found** (letters)      | The letters of a result that match what was typed, marked in the one color that means it (UX R4) | search hit (in UI) |
| **Saved search**         | A search plus how its results are shown, saved under a name        | view, filter (as saved object)     |
| **Save search**          | Keep the search you have open, with its columns and order, under a name | save view, save filter      |
| **Save a copy**          | Keep an open saved search as a new one of your own, private at first; in the theme editor, keep a theme as a new own theme to change | clone, fork (in UI)               |
| **Share** (a saved search) | The window that chooses the groups and projects a saved search is shared with; each person still sees only what they may see | —                                |
| **Share searches**       | The permission to share saved searches with a group or a project    | —                                  |
| **Mine** / **Shared with me** | The two lists of *Saved searches*: the ones you made, and the ones others shared with you | owned, inbox (in UI) |
| **Group by**             | Show the results of a search in groups, one per value of a field; an issue with several values (labels, tags, people) stands in the group of each, one without a value in *None* | aggregate, bucket |
| **Search language**      | The text you type in Advanced search                               | any "xQL" name                     |
| **Show as**              | How results are shown: *List*, *Board*, *Timeline*, *Calendar*, *Map* | view type                       |
| **Board**                | Issues as cards in columns: by status at the start (statuses of the same name merged across workflows), by status group, or by a choice field | kanban (in UI), agile board        |
| **Card** (on a board)    | One issue on a board: its Issue ID, its title and at most four fields, which the layout *Card* chooses (ADR-0027) | tile, ticket card (in UI) |
| **Move to …**            | On a card: the typed way to put it in another column, the same status change or change of a field as a drag | transition to, move card (in UI) |
| **Rows** (on a board)    | Splitting a board horizontally by a field                          | swimlanes                          |
| **Card limit**           | Maximum cards a column should hold. Going over turns the column's title orange (*4 of 3*); nothing is refused | WIP limit                          |
| **Timeline**             | The Gantt chart (UI tab name; help text says "Gantt chart")        | roadmap                            |
| **Calendar**             | Issues shown on a month or week calendar by one date field: *Due date* at the start, or the one *Dates from* chooses | agenda (as tab name)               |
| **Dates from**           | The option of a timeline or a calendar that chooses the date fields its issues stand on: *Start date* and *Due date* at the start, or own date fields | date source, date mapping (in UI) |
| **Change due date …**    | On the calendar: the typed way to move an issue to another day, the same change as a drag | move date, drag date (in UI) |
| **Only this project**    | The choice on a project's views that leaves out its sub-projects: it writes `project is WEB` into the search instead of `project within WEB`. In *Who has which role* the same words say where a role counts | exclude sub-projects, hide sub-projects (in UI) |
| **Totals**               | The count and the sums of a search (*Estimated time*, *Time left*, *Time spent*, own number fields), for each group and for all; only of the issues and values you may see (ADR-0050) | rollup, summary row (in UI) |
| **Map**                  | *Show as* option that draws search results and their relations     | graph view                         |
| **Must finish first**    | The date effect of a dependency: the issue that waits can't start until the other one ends. A move that breaks it shows the plan warning *Delay* and moves nothing else (ADR-0043). The other effects, *start together*, *finish together* and *finish when it starts*, come in V1 | finish-to-start, FS, SS, FF, SF (in UI) |
| **Plan by effort**       | Let the timeline work out a bar's length from its estimate, its time factor and the person's work days, away times and public holidays | auto-schedule, resource levelling (in UI) |
| **Time factor**          | A value on an issue, for its person on the bar: how much longer or shorter than the estimate it will take them (*×1.5*). That person may always set it, also as *Takes me …*; the issue shows who set it. It goes back to ×1 when the first assigned person changes. It can be read like any field, but no search filters, sorts or groups by it, no total uses it, and AI never sets it (ADR-0030, amendment M8) | velocity, performance factor, speed factor (in UI) |
| **Takes me …**           | The way to give the time factor as a length (*Takes me 10 days*): Bugaboo works out the factor from the estimate. The issue then says whose estimate it is (*Lea's own estimate*, *set by Ada Brandt*) | my velocity, my estimate factor (in UI) |
| **Plan warnings**        | What the timeline points out: *Away*, *Not enough days*, *Delay*, *Too much at once*, *Loop*, *Cannot fit*, and for a person the reader does not see *Days without work* instead of *Away* and *Too much at once*, each with what can be done | clashes, overallocation (in UI) |
| **Move it after / Make it longer / Give it to someone else…** | The ways out of a plan warning, each a person's choice: move the issue (and the ones that wait for it, after a preview) to start after the one before it; give the bar the days it needs, which moves its due date only when the person confirms the new one; or open the usual person picker, which suggests nobody | auto-fix, reassign (in UI) |
| **Keep and accept**      | The answer to a plan warning that leaves the plan as it is; the warning stays, faded | ignore, dismiss (in UI) |
| **Deadline drivers**     | The chain of issues that sets an end date (of a goal, a release or the view); any delay on it moves the end. Worked out only over the issues you see | critical path (in UI)             |
| **Loop** (a plan warning) | Issues that wait for each other, stored before loops were refused, so none of them can start; its way out is *Open the relation* | cycle, circular dependency (in UI) |
| **Cannot fit** (a plan warning) | An issue is due before the issues it waits for can end; its ways out are *Make it longer* and *Keep and accept* | infeasible, impossible dependency (in UI) |
| **Milestone**            | An important date on the timeline: the due date of a goal or the *Release date* of a release, drawn as a diamond (ADR-0043, ADR-0049) | —                                  |
| **Set dates… / Add dependency…** | The typed ways to do what a drag on the timeline does: give a bar its start and due date, or connect it to another issue. On a bar's card and in its menu, and on a phone, where nothing is dragged | reschedule, link issues (in UI) |
| **Person on the bar**    | The first person in *Assigned to*: their work times shape the bar, and the time factor is theirs. *Group by person* shows the bar in the row of every assigned person, with a mark in the others' rows (ADR-0030, amendment M8) | bar owner (in UI) |
| **Dashboard**            | A page of boxes showing searches, numbers and charts. Made by one person, private at first, shared like a saved search; *Home* is your own (ADR-0050) | cockpit, portal (in UI) |
| **Box** (on a dashboard) | One part of a dashboard that reads a search as the person who looks at it. Its kinds: *Search results*, *Numbers and chart*, *Time totals*, *Small timeline*, *My timer*, *Recent changes* | widget, gadget, portlet (in UI) |
| **Add box**              | The button of a dashboard that offers the ready-made boxes and the kinds of box, each with a preview | add widget (in UI) |
| **Ready-made box**       | A box that Bugaboo offers ready to use (*Open bugs by priority*, *My time this week*), from one list | default widget, stock widget (in UI) |
| **Change** (a dashboard) | Placing, resizing and removing the boxes of a dashboard you made (*Move*, *Resize*, *Remove*, also by keys); on *Home* it is *Customize* | edit mode, design mode (in UI) |
| **Small timeline**       | The box that shows the timeline of a search, one page, with nothing dragged | Gantt snippet, mini Gantt (in UI) |
| **Recent changes**       | The box with the newest changes to the issues a search finds, as the history writes them; never the work of one person | activity feed, activity stream (in UI) |
| **Share dashboards**     | The permission to share dashboards with a group or a project       | publish dashboard (in UI)          |
| **Pinned** / **Pin to sidebar** / **Unpin** | Your own short list in the sidebar, in your order: the projects, saved searches, dashboards, folders, pages and files you pinned with *Pin to sidebar*, at most 30 (ADR-0050, decision 12) | favorites, starred (in UI) |
| **Recently opened**      | The fixed block of *Home* with the last issues and documents you opened, your own | history (for this) |
| **E-mail me this search** | Getting a saved search by e-mail, on the weekdays and at the hour you choose, sent only to you | subscribe (in UI) |
| **E-mailed search**      | One saved search that you get by e-mail; your list of them is in *Notification settings* | subscription, mail schedule (in UI) |
| **Quick search**         | The search box for everything, `Ctrl+K`                            | command palette, omnibox           |
| **Focus view**           | An open item takes the main area; the menu shrinks to icons and a slim list stays on the left | full-screen mode, detail view |
| **Side panel**           | A panel next to a list in which a simple item opens, so the list stays in view | drawer, flyout, split view |

## Time

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Timer**                | Start/stop clock on an issue. One per person, kept on the server, so every device shows the same one and closing the browser does not stop it | stopwatch                          |
| **Time entry**           | A recorded amount of time on an issue                              | worklog                            |
| **Length**               | How long a time entry, an estimate or a timer is, in whole minutes; typed as `1:30`, `1.5` or `90m` and written in the form each screen uses (UX §4.9) | —                                  |
| **Estimated time**       | How long it was expected to take                                   | original estimate                  |
| **Time left**            | How long it still needs                                            | remaining estimate                 |
| **Time spent**           | Total of all time entries                                          | logged work                        |
| **Timesheet**            | Your week in a grid: the *Work day* rows (start, end, breaks) and your time on issues, one row per issue | —                                  |
| **Working hours**        | When you worked on a day: start, end and breaks. Separate from time on issues | attendance, time clock     |
| **Work day**             | One day of working hours                                           | shift (unless the organization works in shifts) |
| **Start work day / End work day** | Buttons that record when work starts and ends             | clock in, clock out, punch in      |
| **Break**                | A pause that doesn't count as working time                         | —                                  |
| **Working-time rules**   | Legal limits checked on working hours (for example at most 10 hours a day) | compliance engine        |
| **Activity**             | What kind of work a time entry was: *Development, Testing, Documentation, Meetings, Support* | work type, category, task type |
| **Cost center**          | The accounting unit that pays for the work (Kostenstelle)          | cost object, account code          |
| **Defaults for time booked on this issue** | The group of an issue's details with its values of the fields of time entries, such as *Activity* and *Cost center*: every time entry booked on the issue starts with them. They are not shown as fields of the issue, so no form or layout places them | issue accounting fields, time fields of the issue (in UI) |
| **Switch issue**         | Start the timer on another issue while one runs: the time so far is saved on the first issue, with its defaults, without a window | swap timer, change task (in UI) |
| **Change start time**    | Set when the running timer started; the bounds are in ADR-0035, decision 3 | edit timer, adjust timer (in UI) |
| **Throw away** (of a timer) | Stop the timer without saving any time                          | discard, cancel timer (in UI)      |
| **Add time**             | Book a time entry by hand, with a date and a length, without a timer | log time, log work, manual entry (in UI) |
| **Book time**            | The project permission to book your own time on an issue you can see, and to change and delete your own time entries | log time (in UI) |
| **Billable**             | A mark on a time entry: time that can be charged to a customer. Shown only after an administrator switches it on | chargeable, invoiceable (in UI) |
| **Booked on issues**     | The line of the timesheet with the time you booked on issues each day | logged (in UI)                  |
| **Working hours not booked on issues** | The line of the timesheet with your working hours minus the time booked on issues each day, so gaps are easy to spot | idle time, unaccounted time, productivity, overtime score (in UI) |
| **Preset** (of the working-time rules) | A ready set of working-time rules an organization starts from: *Germany* (the German Working Hours Act) or *No rules*. Administrators may change each number | compliance profile (in UI) |
| **Reason** (for a change of a past day) | What a person writes, in their own words, when they change a work day that is past; it stays in the history of the day with the old value | justification (in UI) |

## Documents

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Documents**            | A project's folders, pages and files; a folder or document may be *Restricted* (ADR-0051) | space, wiki, library               |
| **Page**                 | A document written in Bugaboo                                      | article                            |
| **File**                 | An uploaded document (PDF, image …)                                | asset, blob (in UI)                |
| **Upload**               | Put a file into Bugaboo: drag it in, paste it or choose it; an interrupted upload goes on where it stopped | — |
| **Files** (on an issue)  | The block of an issue's attachments, with a preview of each image and PDF | attachments panel (in UI) |
| **Preview** (of a file)  | The small picture Bugaboo makes of an image or the first page of a PDF; other files have none and are only downloaded | thumbnail (in UI) |
| **Download**             | Save a copy of a file on your device; Bugaboo never opens other files inside the page | — |
| **Attachment**           | A file added to an issue or comment                                | —                                  |
| **Version**              | A saved state of a page or file: each save of a page and each upload of a file, with its author, time and *Change note* | revision                           |
| **Lock for editing**     | Stop others from changing a file while you work on it outside Bugaboo; it holds until you upload a new version or *Unlock*, at most 7 days | check out / check in               |
| **… is editing**         | Shown when someone else is changing a long text right now (*"Ana is editing the description"*); the screens and the user docs never say *lock* for it | locked by, checked out by |
| **Edit anyway**          | Take over a long text someone else is editing; they keep their unsaved text | force unlock, steal lock |
| **Saving… / Saved / Not saved yet** | The three save states shown next to a change            | syncing, persisted, dirty          |
| **Compare and save**     | See your text next to the newer version, then choose what to keep  | merge conflict, resolve conflict   |
| **Draft**                | Text you have written but not saved yet. Bugaboo keeps it privately, in your browser and on the server, until you save or throw it away, at most 30 days | autosave (as a noun), unsaved changes |
| **Ask … to finish**      | Ask the person who is editing a text to save it, so you can edit it | request unlock |
| **Keep Ben's / Use mine** | The two answers when somebody changed a short value (a status, a person, a date) just before you did | resolve conflict |
| **Show changes**         | See what somebody changed in a text after you opened it              | diff (in UI)                       |
| **Trash**                | Deleted items, restorable for a while                              | recycle bin                        |
| **Folder** (of documents) | A named place in a project's *Documents* that holds pages, files and other folders | space, directory (in UI) |
| **Ready-made page**      | A page to start a new page from, such as *Specification*, *Runbook*, *Meeting notes* or *Release checklist*; the organization changes the list in *Organization settings › Work › Ready-made pages* | template (in UI), blueprint |
| **Change note**          | The short sentence a person may write when saving a page or uploading a file, kept with the version | commit message, check-in comment |
| **Compare** (of versions) | See what differs between two versions of a page (the words) or of a file (side by side) | diff (in UI) |
| **Restore** (of a version) | Make a new version from an old one; nothing is lost              | roll back, revert (in UI)          |
| **Delete this version**  | Delete one older version of a document for good, with *Manage versions*; never the newest, never inside the project's keep period | purge, prune (in UI) |
| **Unlock** / **Keep it locked** | End your own *Lock for editing* (or, with *Delete documents*, somebody else's); keep it after uploading a new version | check in, release the lock (in UI) |
| **Restricted** (of a folder or document) | Seen only by the chosen groups, among the people who may see the project's documents; it narrows and never gives more (*Visibility*) | private, secret (for this) |
| **Restricted** (of an issue) | Seen only by the chosen groups, also not by the person who reported it when they are in none of them (ADR-0054) | confidential, security level (in UI) |
| **Restrict issues** | The permission to close an issue to all but chosen groups | — |
| **Mentioned in**         | The link a page makes to an issue it names, shown on the issue's *Documents* | backlink (in UI), reference (for this) |
| **Link a document** / **Link an issue** | Connect a document and an issue by hand                 | attach a document (for this)       |
| **Related issues** (on a page) | The issues a page names or is linked to, as the reader may see them | — |
| **Search documents**     | Find words in the names, pages and files of documents              | wiki search, full-text search (in UI) |
| **Waiting for its check** / **Held back** | A file not yet checked by the *Virus check*, which nobody can get; a file the check found harmful, which nobody can get | quarantined, infected (in UI) |
| **See documents** / **Change documents** / **Delete documents** / **Manage versions** | The four permissions of documents (ADR-0025, amendment 2026-12-04) | read, write, admin (for these) |

## People and access

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Group**                | A set of people                                                    | team (as object)                   |
| **Role**                 | A named set of permissions, given to people or groups for the whole organization or on a project. Every organization starts with *Administrator, Project lead, Team member, Contributor, Viewer, Guest, HR* | — |
| **Starting role**        | One of the seven roles every organization starts with. It is a copy that can be renamed, changed or deleted | built-in role, default role, system role, predefined role (in UI) |
| **Reset to the starting permissions** | Give a starting role back the permissions it had at the start | factory reset, restore defaults (in UI) |
| **Who has which role**   | The list, for the whole organization or one project, of the people and groups and their role there. Rows from a parent project say so (*from ACME*) | role assignments, access control list, ACL (in UI) |
| **Where it counts**      | Where a role given to someone applies: *Whole organization*, *Only this project*, or *This project and its sub-projects* | global, subtree, recursive (in UI) |
| **No access**            | Set on a project for a person or group: they see and can do nothing in this project and its sub-projects, whatever role they have from higher up or through a group there. A role given on a sub-project lower down still counts there | deny, denied (in UI) |
| **Used by**              | On a group or a role: where it is given (*Used for the whole organization and in 4 projects you can see*). It counts only what the viewer may see | usage, references, dependents (in UI) |
| **The role that takes its place** | When a role that somebody has is deleted: the role everybody with it gets instead, in the same place and with the same reach. In the API and the code: `replacement` | reassign, migrate (in UI) |
| **Permission**           | One thing a role allows                                            | grant, capability (in UI)          |
| **Hidden / Can see / Can change** | The three levels of field permissions                     | none / read / write (in UI)        |
| **Check access**         | See what someone can do in a project, and why, in sentences (*"Ana is in the group Backend, which has the role Team member in ACME"*) | effective permissions |
| **See as …**             | Look at Bugaboo as another person or role sees it                  | impersonate, preview as            |
| **See as someone else** | The permission to use *See as …* | — |
| **Agent**                | An account that works on its own and is not a person: an AI app or a script. It has one responsible person and can do at most what that person can; an *agent of the organization* has a role instead. Shown as *"Fixer, agent of Ada Brandt"* | bot, bot account, service account, AI worker (in UI) |
| **Agent key**            | The access key an agent signs in with; it belongs to the agent and always runs out | bot token, service token (in UI) |
| **Create agents that work for you** | The permission to create agents of your own                 | — |
| **Agent of the organization** | An agent that belongs to the organization and to no person: it has one role in chosen projects and works for a webhook, an import or a program (ADR-0029) | system bot (in UI) |
| **Access key**           | A secret for scripts and apps to sign in as you. It can do at most what you can, and it always runs out | personal access token, PAT |
| **See only / See and change / Everything I can do** | The three choices of what an access key may do; single permissions sit under *More options* | read-only, read-write, full access (in UI) |
| **Connected apps**       | Apps you allowed to use your account, including AI apps            | OAuth clients                      |
| **Remember this app** | The choice, when an app asks to use your account, that it may sign in again for 90 days without asking | trusted client (in UI) |
| **Company account** | The account a person has at work, which Bugaboo can accept for signing in | SSO identity, federated account (in UI) |
| **Company sign-in** | Signing in with the company account; the topic of *Organization settings* where it is set up | SSO, OIDC, single sign-on (in UI) |
| **Link my company account** | Ties your company account to your account here, once | account federation (in UI) |
| **Paired group** | A group here whose people are decided by a group of the company sign-in | mapped group, synced group (in UI) |
| **Let new people in** | The switch that gives an account to everybody who arrives with a company account | just-in-time provisioning, auto-provisioning (in UI) |
| **Company account only** | The switch that takes passwords and passkeys from everybody but administrators | enforced SSO (in UI) |
| **Webhook** | An address of another program that Bugaboo tells of changes, each message signed | outgoing hook (in UI) |
| **Delivery** | One message of a webhook, with its result | — |
| **Signing key** | The secret a webhook's messages are signed with, so the receiver knows they come from here | HMAC secret (in UI) |
| **Import** | Make or change issues from a CSV file, after a preview | bulk upload, ingest (in UI) |
| **Export** | Save a list as a CSV file, or a whole project as one ZIP file | — |
| **Import issues** / **Export a project** | The permissions for the two | — |
| **Connect an AI app**    | The topic of *My settings* that shows the address of Bugaboo for AI apps (its public address and `/mcp`) and what to type in Claude Code, Claude Desktop and other apps | MCP setup, MCP endpoint (in UI) |
| **Show the tools**       | The button at the end of the folded line at the top of a list, an issue or a settings page, which opens again what folded away while the page scrolled (the toolbar, the search, the options) | expand header (in UI) |
| **Sign in / Sign out**   | Open or end your use of Bugaboo with your password or a passkey    | log in, log out, login, logout     |
| **Sign out everywhere**  | End all your sessions at once, this one included                   | revoke all tokens, global logout   |
| **Session**              | One place where you're signed in, for example one browser. *Where you're signed in* lists them and lets you end any | login session, token (in UI) |
| **Where you're signed in** | The list of your sessions, with the browser, the system and when each was last used | active sessions, devices, logins |
| **Sign up**              | Ask for your own account without an invitation, when an administrator allows it and e-mail is on: an e-mail with a link goes to your address, and opening it lets you choose your name and password | register, registration, self-service signup |
| **Invitation**           | A link an administrator creates so that one person can create their account; it works once and runs out after 7 days | invite code, signup token |
| **Password again**       | The second box of a new password, which must match the first       | confirm password, repeat password  |
| **Passkey**              | A way to sign in with your device (fingerprint, face or screen lock) instead of typing a password; can also be the second step | security key, WebAuthn, FIDO (in UI) |
| **Code app**             | An app on your phone that shows a new six-digit code every 30 seconds; the first kind of second step | authenticator, authenticator app, OTP app, TOTP (in UI) |
| **Second step**          | The check after the password: a code from the code app, a backup code or a passkey | verification step, challenge, factor |
| **Public address**       | The web address people type to reach Bugaboo, set by the person who runs the server; passkeys belong to its host name | public URL, base URL, external URL |
| **Two-step sign-in**     | A second check after the password (code app or passkey)            | MFA, 2FA, TOTP (in UI)             |
| **Backup codes**         | One-time codes for when the second step is not available           | recovery codes                     |
| **Setup code**           | The one-time code printed by the server for first setup            | setup token                        |
| **Security log**         | The record of who changed what, which cannot be altered            | audit trail                        |
| **Download my data**     | Get a copy of everything Bugaboo stores about you                  | data subject access request, DSAR  |
| **Remove a person**      | Delete someone's account for good; they are shown as *Former user* from then on. The work days kept by law keep the name for the people who may see working hours, until an administrator deletes them (ADR-0035, decision 7; ADR-0044) | anonymize, pseudonymize (in UI) |
| **Former user**          | How a removed person is shown everywhere after *Remove a person*: *Former user* and a random code of four signs (*Former user K7Q2*), the same in every place, so their work still reads | deleted user, anonymous user, ghost user |
| **Switch off** / **Switch on** (a person) | End a person's sign-in at once (their sessions, access keys, connected apps and agents stop) while every record of theirs stays; *Switch on* gives the sign-in back. A person is switched off before *Remove a person* | deactivate, suspend, disable (in UI) |
| **Download someone's data** | The permission to make the file of *Download my data* for another person; the person is told and the security log records it | — |
| **Standing** (of a person) | Where a person stands: *active*, *switched off* or *removed*. The word *status* belongs to issues | status, state (of a person) |
| **Remove people**        | The permission to use *Remove a person* | — |
| **Data exports**         | The page that lists every file of *Download my data* that was made, by whom and for whom, and where an administrator makes one for somebody else | data dump (in UI) |
| **Who sees people**      | Per role and per kind of people information: show people's *Names*, only their *Role* ("Someone (Team member)"), or nothing (*Hidden*: "Someone") | identity masking, pseudonymization (in UI) |
| **Kind of people information** | One of the places a person can be shown: *Assigned to, Reported by, Last changed by*, comment and history authors, *"… is editing"*, followers, time entries, mentions, pictures of people, *Project members*, *Work times* | identity field, people field (in UI) |
| **Away**                 | A stretch of whole or half days on which a person does not work. Bugaboo stores no reason; others see only *Away* | absent, absence, out of office, sick, on leave (in UI) |
| **Away times**           | A person's away stretches                                | absences, leave calendar (in UI) |
| **Afternoon only** / **Morning only** | How the first day of an away time (away from the afternoon on) and its last day (away until noon) are half days; every other day of it is whole | half-day leave, AM/PM (in UI) |
| **Work times**           | A person's usual work days, work hours, shares in projects, away times and choice of *Holidays*; also the page *My settings › Work times* and the kind of people information that says who may see them | availability, capacity (in UI) |
| **Enter work times for others** | The permission to enter usual work days, work hours and away times for other people | — |
| **Working hours of others** | The page that shows one other person's working hours at a time: a person picker, then their week, read only or with *Change*. Only for people with *See working hours of others* | attendance report, team hours, staff hours, timesheets of others (in UI) |
| **See working hours of others** | The organization permission to see other people's working hours. Nobody has it at the start, also not *Administrator* | — |
| **Change working hours of others** | The organization permission to change other people's work days; when a change asks for a reason and who is told is in ADR-0035, decision 7 | — |
| **Totals only**          | An organization setting: *Working hours of others* shows each person's week total only (what it hides and that it turns changes off: ADR-0035, decision 8) | aggregate mode (in UI) |
| **HR**                   | The starting role with *See working hours of others* and *Change working hours of others*. Nobody has it at the start; an administrator gives it, usually to a group such as *Payroll* | human resources, personnel (as the role) |
| **Usual work days**      | The days of the week a person normally works, for example Monday to Thursday | work pattern, schedule (in UI) |
| **Work hours**           | How many hours a person works on a usual work day, from their work contract | capacity, FTE (in UI) |
| **Share in the project** | How much of a person's work hours belong to one project, for example 60 %; 100 % at the start. Set on *Project members* by somebody with *Decide who has which role* there | allocation, utilization (in UI) |
| **Public holidays**      | Days nobody works where a person works. Bugaboo works them out itself, for Germany and each of its 16 federal states (ADR-0030, amendment M8) | bank holidays (in UI) |
| **Holidays** (the setting) | Which public holidays count for a person: *None*, *Germany* or one of the 16 states. Chosen in *My settings › Work times*; until then the organization's choice counts. Not part of *Region*, which is about how dates and numbers are written | holiday calendar, holiday region (in UI) |
| **Project members**      | The kind of people information for lists of who works in a project; also the page *Project settings › Project members*, where the shares are set. People who manage people or roles always see the names there | roster, participants (in UI) |
| **Someone**              | Shown instead of a name when the viewer may not see who it was    | anonymous, redacted                |
| **Keep and delete rules**| How long each kind of data is kept at least (its *keep period*), and what happens then: Bugaboo deletes it by itself (technical data such as IP addresses, sessions, notifications, the trash), or an administrator deletes it (business records: work days and time entries) (ADR-0045) | retention policy                |
| **Keep period**          | How long one kind of data is kept at least; after it, Bugaboo deletes it by itself or an administrator deletes it, as *Keep and delete rules* say for that kind | retention period, retention time |

## Settings and appearance

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **My settings**          | Personal preferences                                               | profile settings, preferences      |
| **Profile**              | The page *My settings › Profile*, where a person changes their own name at once and their own e-mail address through a link sent to the new address | account page, personal details (in UI) |
| **Project settings**     | Settings of one project                                            | project admin                      |
| **Organization settings**| Settings for the whole Bugaboo server                              | admin console, instance settings   |
| **Virus check**          | The organization setting that has every new file checked by a ClamAV scanner before anybody gets it | malware scanning hook, antivirus (in UI) |
| **Safety check** | The page of *Organization settings* that lists what is fine, what to look at and what is urgent, and why | security audit, compliance score (in UI) |
| **Accept** (of a point of the safety check) | Say, with a reason, that a point is known and stays as it is | suppress, waive (in UI) |
| **File storage**: **This computer** / **S3-compatible storage** | Where Bugaboo keeps its files: the data folder, or a storage service that speaks S3 | blob store, object store (in UI) |
| **Move files**           | Copy every file from one file storage to the other and check each copy (`bugaboo files move`) | migrate (in UI) |
| **Server status**        | Whether the Bugaboo server is running and healthy: its database, its certificate, its security log (the route `/api/v1/status`; not the status of an issue) | health page, health check page     |
| **Backup**               | One file that holds the organization's data and its attached files at one moment, made by hand or every day; it holds no keys | snapshot (in UI) |
| **Encrypted backup** | A backup that opens only with the key files of this installation; whoever loses them loses the backup | — |
| **Restore a backup**     | Put the data of a backup back in place of what is there now; Bugaboo first makes a backup of the present | roll back, rollback (in UI) |
| **Upgrade**              | Start a newer version of Bugaboo on the data of an older one: it makes a backup first, then changes the database, and puts the backup back and stops when a change fails | migration (in UI) |
| **About**                | The page that says which version of Bugaboo runs, until when it gets security fixes, and the licenses and parts list of what is inside | — |
| **Support period**       | How long a release of Bugaboo gets security fixes, shown on *About* and on the release page | end of life, EOL, LTS (in UI) |
| **Parts list**           | The machine-readable list of every part inside a release of Bugaboo, with versions and licenses, in the CycloneDX and SPDX formats (a software bill of materials) | SBOM, bill of materials (in UI) |
| **Support access**       | (From M14, with the served model.) A time-limited account an administrator makes for one named supporter from outside the organization, with a role they choose and two-step sign-in; every request of it is in the security log, and it ends by itself or with *End now* | operator access, emergency access, break-glass access (in UI) |
| **Reset to default**     | Take away the value set at this level, so the value from above counts again; also for a workflow or a layout that a place has of its own (it goes back to the one that counts there without its own) | clear override, use the inherited … again (in UI) |
| **Default value**        | The value a setting has until somebody sets one at a level: the line under a setting says *Default value* when none is set; *Reset to default* brings it back | standard value, Bugaboo's standard value (in UI) |
| **Set by your organization** | Shown on a setting an administrator locked: it can't be changed here, and the line says why | enforced (in UI) |
| **Layout**               | Which fields appear where: on the *issue page*, in the *new-issue form*, on a *card* of a board (at most four fields) | screen, screen scheme      |
| **Section**              | A titled group of fields in a layout; sections with the same *tab* are shown together under it | panel, block (in a layout) |
| **Spacing**              | How close together things are on screen: *Comfortable* or *Compact*. A setting of the person (*My settings › Appearance*) that every screen follows; a list or a saved search has none of its own | density (in UI) |
| **Less motion**          | Fewer moving effects on screen                                     | reduced motion (in UI)             |
| **Larger text**          | All text a step bigger                                             | zoom, font scale (in UI)           |
| **Swipe** (on a row)     | A finger moved sideways over a row of a list on a phone: it brings in one or two actions at the edge it moves away from (*Follow*, *Change status or priority…*). Each of them is in the row's *More* too, so nothing needs a swipe; a row that shows all its actions as buttons has no swipe | swipe-to-action, gesture menu (in UI) |
| **Zoom** (of the timeline) | How many days one column of the timeline holds: *Days*, *Weeks*, *Months* or *Quarters*. It changes the span the screen shows, never the size of text (that is *Larger text*) | —                                  |
| **Zoom** (of the relation map) | How large the picture of the relation map is drawn, as a percentage; *Fit* makes the whole map fit its box. It changes only the picture, never the size of text (that is *Larger text*) | —                                  |
| **Window**               | Where a form opens on a computer: it can be minimized, maximized, resized; on a phone it is a full screen | modal, popup (in UI) |
| **Minimize**             | Park a window as a bar at the bottom of the page; its draft waits there | — |
| **Maximize**             | Let a window fill the whole page, the menu included                | full screen (for a window)         |
| **Restore down**         | Give a maximized window its earlier size again                     | — |
| **Window size**          | The button in the title bar of a window with *Wider*, *Narrower*, *Taller* and *Shorter*, for people who cannot drag | resize handle menu |
| **Legend**               | The small list beside the list of issues: what the color of a row and its left edge mean; on a phone, and beside an open issue, it opens from a *Legend* button | key to colors, color guide |
| **Details**              | The name-and-value rows of an issue: who it is assigned to, its priority and the other fields | fields panel, attributes |
| **Not scheduled yet**    | The tray beside the timeline with the issues that have no dates yet | backlog (on the timeline)          |
| **Appearance**           | The choices about how Bugaboo looks: theme, *Spacing* (*Comfortable* or *Compact*), *Larger text* and *Less motion* | display settings |
| **Keyboard shortcuts**   | Keys that do something faster; every shortcut also has a button, and a person can choose their own keys | hotkeys, keybindings |
| **Region**               | The choices about where you are: time zone, date format, *Time of day*, number format and first day of the week | locale, localization, i18n (in UI) |
| **Time of day**          | The choice in *Region* of how a time is written: *24-hour (14:30)* or *12-hour (2:30 PM)*. Its default follows the date format | time format, clock format, AM/PM (in UI) |
| **Start page**           | The page Bugaboo opens after you sign in                           | landing page, home screen (in UI)  |
| **Sign-in rules**        | The organization settings for how long people stay signed in and who must use two-step sign-in | authentication policy, session policy (in UI) |
| **and**                  | The word between two names in a text for people (*Roles and permissions*, *E-mail and notifications*): never the sign & | & (in UI, a check refuses it) |
| **Create**               | The verb for bringing something new into Bugaboo, on every button and form. A button that opens a form says *Create an issue*, *Create a project*; the button that sends the form says *Create the issue*, *Create the project*, *Create the issue and start another* | made (in UI), making (in UI), make, add new (in UI and code) |
| **Undo**                 | Taking back what was just done; offered for 10 seconds after an action that can be reversed | revert, rollback (in UI) |
| **Theme**                | Colors and fonts. Built in: *Daylight* and *Paper* (light), *Dusk* and *Midnight* (dark); an organization and each person may add own themes. *Match my device* uses your light or dark choice depending on the device setting | skin |
| **Own theme**            | A theme an organization or a person makes in the theme editor. It starts from one built-in theme and keeps only what it changes: colors, the shadow, the corners and a choice among the built-in fonts. *For everyone* (made by an administrator in *Look › Themes*, offered to everyone) or *Personal* (made in *My settings*, seen only by its maker) | custom theme, user theme (in UI) |
| **Theme editor**         | The page that changes an own theme: color groups with plain names, a live preview of real screens, and the readability of each pair | theme builder, theme designer (in UI) |
| **Readability** (of a color pair) | How easy a text or line is to see on its background, rated *Easy*, *OK* or *Hard to read*. A theme for everyone can't be saved while a pair is *Hard to read*; a personal one can, with a warning | contrast ratio, contrast score (in UI) |
| **Shadow** (of a theme)  | The shade under a raised box, such as a card. An own theme may give it one or two layers, each moved *Sideways* and *Downwards*, with a *Softness*, a *Size* and a color | drop shadow (in UI) |
| **Self-hosted**          | Bugaboo running on the customer's own server                       | on-prem, on-premises, enterprise edition |
| **Hosted by Bugaboo**    | Bugaboo running for the customer on our servers in the EU          | SaaS, cloud edition                |
| **Notifications**        | Messages about things you follow or that involve you               | inbox, alerts                      |
| **Mark as read**         | Take a notification off the unread ones                            | dismiss, acknowledge (in UI)       |
| **Customize**            | On *Notifications*: opens *Notification settings*. On a workflow or a layout: create a copy for this place that you can change. On a list: choose its columns. On a board: choose its columns, rows and card limits; *Customize › Card* opens the layout *Card*. On *Home*: change its boxes | subscription settings (in UI) |
| **Notification settings** | The page under *My settings* where you choose, for each kind of event, whether you hear of it in the app, by e-mail, in both or not at all | subscriptions, alert settings (in UI) |
| **Mail server**          | The organization's server Bugaboo sends e-mails through; e-mail is off until an administrator enters it | SMTP relay (in UI) |
| **E-mail and notifications** | The organization settings page where an administrator enters the mail server, sends a test e-mail and switches e-mail on | mail settings, SMTP (in UI) |
| **Test e-mail**          | One e-mail that an administrator sends to themselves (*Send me a test e-mail*) to see that the mail server works | try it (for e-mail) |
| **Link**                 | A web address that you open, in an e-mail or on a screen (to an issue, or to finish creating an account); never the connection between two issues, which is a *Relation* (so *link* stays in the Don't-say column of *Relation*, and TXT-TERMS allows the web sense by entries in `tools/checks/terms-exemptions.toml`) | address (for a link) |
| **Short e-mails**        | An organization choice: e-mails leave out all issue text (title and comments); an e-mailed search then also leaves out its name | — |
| **Handle**               | A person's short unique name for mentions (`@ana.brandt`), changeable in *My settings* | username, nick (in UI) |

## AI

| Say                      | Meaning                                                            | Don't say                          |
|--------------------------|--------------------------------------------------------------------|------------------------------------|
| **Assistant**            | The built-in AI helper. Not an agent: it only proposes, and only to the person using it | copilot (in UI) |
| **Ask in your own words** | Type a sentence; the assistant makes a search from it, which you can change before it runs | natural language query, NLQ (in UI) |
| **Summarize** | The assistant sums up an issue and its comments and names the comments it used | digest (in UI) |
| **What changed since my last visit** | The assistant sums up what happened to an issue since you last opened it | catch-up, delta (in UI) |
| **Write it up for me** | Paste an error or rough notes; the assistant fills in the new issue for you to check | autofill, generate (in UI) |
| **Suggest fields** | The assistant offers a type, labels and a priority for a new issue, never a person | auto-triage (in UI) |
| **AI budget** | The most the assistant may cost in a month, for the organization or one person, in money or tokens | quota, credits (in UI) |
| **Suggestions**          | Values the assistant proposes, shown for you to accept or reject   | triage                             |
| **AI apps (MCP)**        | Outside AI tools connected through MCP                             | —                                  |
| **Hand over** (to an agent) | Give one or several issues, by their IDs, to one of your agents to work on. The issue keeps its person | delegate, dispatch, assign to agent (in UI) |
| **Worked on by …**       | Shown on an issue while an agent works on it: *worked on by Fixer* | — |
| **Brief**                | What an agent is given with a hand-over: the issue's text, its steps, *Done when*, a note, and the answers to its questions | prompt, spec, ticket context (in UI) |
| **Done when**            | The part of a brief that says how to check the work is done        | acceptance criteria, definition of done (in UI) |
| **Standing rule**        | Lets one of your agents work on everything a saved search finds, by proposals or by handing over what it finds; it runs out (30 days, at most 90) unless an administrator allows rules that never run out | trigger, subscription, watch rule, automation, change only these fields (in UI) |
| **Propose changes**      | The way of working of a standing rule that only proposes: the agent reads what the saved search finds, and a person applies each proposal. The other way is *Hand over what it finds* | suggest only, dry run (in UI) |
| **Hand over what it finds** | The way of working of a standing rule that makes a hand-over of each issue the saved search finds, once, within the limits of the agent. The other way is *Propose changes* | auto-assign, auto-dispatch, fully automatic (in UI) |
| **Never runs out**       | The choice of a standing rule that has no end. It is offered only when an administrator has switched on *Allow rules that never run out*; it can be stopped at any time | forever, permanent, unlimited (in UI) |
| **Agent work**           | The record on an issue of what an agent did: the brief, its attempts, questions and the review. Kept apart from the comments | agent log, transcript (in UI) |
| **Attempt**              | One go of an agent at a handed-over issue: plan, steps, results    | iteration, job (in UI) |
| **Waiting for the agent / Agent working / Waiting for you / Ready for review / Agent gave up / Stopped** | The states of agent work. *Waiting for you* means a question or a plan waits for a person | needs input, idle (in UI) |
| **Agent working / Paused / Stopped** (an agent) | The states of an agent itself, shown as a pill on *My agents*, its page and the list of agents: it may work on what it was given; its person or a limit paused it and *Resume* lets it go on (a limit says which: *"Fixer paused: 60 changes in a minute"*); it was stopped and never works again | idle, disabled, suspended (in UI) |
| **Approve plan**         | Let an agent start an attempt after reading its plan               | — |
| **Accept / Send back / Throw away** | The three answers of a review: keep the result; try again with a note; undo everything the attempts changed in Bugaboo | merge, reject, revert (in UI) |
| **Accept by itself when its checks pass** | A project setting for handed-over issues; off at the start | auto-merge, auto-accept (in UI) |
| **My agents**            | Your agents and all their work in one place, *Waiting for you* first | agent dashboard, fleet (in UI) |
| **Stop all my agents**   | Stop every one of your agents at once                              | kill switch (in UI) |
| **Create several agents** | Make a list of agents on *My agents*, each with its own key, in one step and with the password once; all or nothing | bulk create, batch provisioning (in UI) |
| **Ask for agents** (a program) | An AI app or a script with your key asks you for agents, with a reason; nothing is made until you approve | provision, request access (in UI) |
| **Request for agents** | What a program asked for: the agents, what each is for, and the reason; it waits a day for *Approve* or *Decline* on *My agents* | ticket, pending approval (in UI) |
| **What it is for** (an agent asked for) | A few words a program gives to say what an agent it asks for will do, such as *plans* or *reviews*; shown with the request. Never called a *role*, which is a set of permissions | persona, job title (in UI) |
| **Collect the keys** (a program) | The one time the program that asked fetches the keys of the agents you approved; nobody else can, and not twice | pickup token, claim (in UI) |
| **Agents in this project** | The switch in a project's settings: its first choice follows the level above and names it with its value (*As the organization (on)*, or *As WEB (off)* below a project), then *On* and *Off*; off, no agent works in that project | agents on/off, enable agents (in UI) |
| **AI apps in this project** | The switch of AI apps in a project's settings, the same choices as *Agents in this project*; off, no AI app reads or changes anything in that project | AI on/off for the project (in UI) |
| **Assistant in this project** | The switch of the assistant in a project's settings; it follows the organization until the project has its own; off, the assistant is kept from that project | AI in this project (in UI) |
| **Kinds of AI** | The three ways AI works in Bugaboo, always named in this order: agents, AI apps, the assistant. Each is its own switch, for the organization and for each project; switching one off never switches another off. *Never sent to AI* keeps all three out | AI on/off as one switch (in UI) |
| **Look-up** (of the assistant) | One use of a tool by the assistant to read something in Bugaboo while it answers a question. An administrator sets the most for one question (*Most look-ups for one question*, also *No limit*); a person may choose a lower number (*Look-ups for my questions*) | API call, query (in UI) |
| **Run** (of an app, an agent or a change to many issues) | Everything one session of an AI app, one attempt of an agent or one *Change many issues* changed; shown with its progress and as a list, and undone in one step | batch, transaction (in UI) |
| **Written by an AI app / Written by an agent** | Labels on text written through MCP, stored with the text like *Written with the assistant* | AI-generated content (as label) |
| **Written with the assistant** | Label on text the assistant wrote or proposed; also stored with the text | AI-generated content (as label) |
| **Set up the assistant** | The step in *Organization settings › Connections › AI* where an administrator chooses the AI provider, the model, its address and key, and switches AI on | configure LLM, AI integration (in UI) |
| **AI guide**             | The short guide to AI for everybody (`userDocs/ai/literacy.md`), shown as a page of the app and linked from the assistant and from *Set up the assistant* | AI literacy guide, AI manual (in UI) |
| **AI provider**          | The service that writes the assistant's answers: *Anthropic*, *Other provider or own server* (any service that speaks the chat way of OpenAI, with its address) or *A model on your own server*, as the screen *Set up the assistant* names them | LLM, model vendor, LLM provider (in UI) |
| **Local model**          | An AI model that runs on the organization's own server, so nothing leaves it; the private choice | self-hosted LLM, on-prem model (in UI) |
| **Data processing agreement** | The contract with an outside AI provider about personal data (GDPR Art. 28); an administrator confirms it is in place before an outside provider is switched on | DPA, AVV (in UI) |
| **What goes where**      | The list of what may be sent to AI, to which provider and in which country | data flow, egress (in UI) |
| **Never sent to AI**     | A mark on a field or a project: kept from the assistant, AI apps and agents, even for people who can read it | AI exclusion, redact, mask (in UI) |
| **Send names of people** | An organization choice, off at the start: people go to an outside AI provider by name, not as their role (*"a Team member"*) | share PII, include identities (in UI) |
| **Looking at**           | The top of the assistant panel: what the assistant may read for this question (an issue, a list, a project); each can be removed | context window (on screens) |
| **Proposed change**      | A change the assistant or a standing rule suggests, shown before and after; nothing is saved until *Apply* | suggestion card, diff (in UI) |
| **Apply / Discard**      | The two answers to a proposed change: save it as yourself, or drop it | accept the proposal (on screens) |
| **Allow**                | The answer on the page where an AI app asks to work with your account; it shows what the app may do | authorize, grant, consent (as button, in UI) |
| **Take back** (an app's access, an agent key) | End what an app or a key may do, at once | revoke, deauthorize (in UI) |
| **See only / See and change** (for apps) | What an AI app may do with your account; the same words as for access keys, and never more than you | read-write access, OAuth scopes (on screens) |
| **Pause / Resume** (an agent) | Hold an agent so it starts nothing new, and let it go on; a limit pauses an agent too | suspend, throttle (in UI) |
| **Take** (an issue) | An agent claims an issue that was handed over to it and starts an attempt; of two agents only one gets it | grab, claim, pick up |
| **Limits** (of an agent) | How much an agent may do: changes a minute, issues at once, attempts on one issue; at most the organization's maximum | quota (in UI) |
| **Budget** (of a hand-over) | How much an agent may spend on a handed-over issue: attempts, time and the cost it reports | quota (in UI) |
| **Plan needs approval**  | A choice of a hand-over: each attempt waits for *Approve plan* before the agent works | gated, human in the loop (in UI) |
| **Check** (a result)     | A result an agent attaches with *passed* or *failed*, such as its tests; Bugaboo does not run or verify it | CI status, build status (in UI) |
| **Accepted by itself**   | The list in *My agents* of attempts that were accepted because every check passed, until a person looked at them | auto-merged (in UI) |
| **Undo the run**         | Put back everything one run changed, in one step; a change somebody made afterwards is skipped and named | rollback, revert (in UI) |
| **Wait for work** (an agent) | An agent asks Bugaboo to answer when work waits for it (a hand-over or work sent back), or after its seconds, at most five minutes; it only reads | long poll (in UI) |
| **May hand over to my other agents** | A switch of an agent, set by its person and off at the start: the agent may hand issues of its own work over to another agent of the same person, giving no more than it has itself | delegate, sub-agent (in UI) |
| **May undo its own runs** | A switch of an agent, set by its person and off at the start: the agent may use *Undo the run* on the runs of its own attempts | self-revert, rollback (in UI) |
| **Thrown away** (a comment of an agent) | What the history says of a comment an agent wrote in a run that was undone: it was there and is gone, with no text kept | redacted, purged (in UI) |
| **History** (of an agent) | The list on an agent's page of what it handed over and what it undid, newest first | audit log, activity feed (in UI) |

On screens the AI is always *the assistant*, *an AI app* or *an agent*: never *bot*, *copilot*, *auto-pilot* or a vendor's word, and a credential is never a *token*. These words fail TXT-TERMS through the rows above and the row of *Agent*.

## Internal terms (docs and code only, never in the UI)

| Term                | Meaning                                                               |
|---------------------|-----------------------------------------------------------------------|
| Policy engine       | The server component that makes every permission decision             |
| Assignment          | One row of *Who has which role*: a person or group, a role or *No access*, and where it counts. Screens say "Ana has the role Team member in Website" |
| Permission catalogue | The one list of permissions in `bb-policy`, each with its sentence, topic, where it counts and kind |
| Field catalogue     | The one list of built-in fields in `bb-core` that field permissions apply to |
| Readable fields     | The fields one person may read, which the caller passes to the search language (`ReadableFields`); a field outside them is as unknown as one that does not exist. Not the *field catalogue* (the built-in fields of `bb-core`) |
| `PersonRef`         | How every person in an answer is shown, worked out for the viewer: name, role label, *Someone* or *Former user* |
| Readable ID         | The code name (`ReadableId`) of the *Issue ID* people see (`WEB-142`); `IssueId` is the stored key that never changes |
| Edit notice         | The code name (`EditNotice`, `EditNotices`) of the note a person gets about their text: *Ask … to finish*, *Edit anyway*, given back |
| Signed link         | A download link good for 5 minutes and one person; every download checks access again (ADR-0032) |
| Notifications reader | The outbox reader that turns events into notifications for each person (ADR-0033) |
| Instance            | One installed Bugaboo server                                          |
| AST                 | The parsed form of a search, shared by Simple and Advanced search     |
| Design tokens       | Named theme values (`bg.surface`), the only way code uses colors and sizes |
| Message catalog     | The single file of all user-facing text                               |
| Presentation        | How a saved search is shown (list, board, timeline, calendar, map)    |
| Plan (of a timeline) | What the server works out for the rows on screen: each bar's days, the worked-out days of *Plan by effort*, the dependencies and the plan warnings, for the reader (ADR-0030, amendment M8). The browser draws it and holds no rule of it |
| Sold model          | Customers run Bugaboo themselves (UI: *Self-hosted*)                  |
| Served model        | We run Bugaboo for customers (UI: *Hosted by Bugaboo*)                |
| Control plane       | Our separate system that creates, updates, backs up and monitors served instances; it holds no customer data |
| Operator            | Us, when running served instances; our staff have no default access to customer data |
| Manufacturer        | Us, as the maker of the software under the CRA, in both models        |
| Person links        | What a person is to a row that names them (`author`, `recipient`, `subject`, `actor`, `holder`), declared beside the personal-data marks of each entity (ADR-0044) |
| Walk of a person's data | `PersonData`: the one way to find every row that names one person, read by *Download my data*, *Remove a person* and the removal plan (ADR-0044) |
| Index of the walk   | The tables `…_names_person`: for each row of the events, the history, the notifications, the jobs, the runs of many changes and the proposals of agents whose changes or JSON hold the ID of a person, the row and the person, written with the row; the walk finds those rows through it (ADR-0044) |
| Legal-hold name     | The one place a removed person's name is kept: on the tombstone, with its reason and end date, read only where ADR-0035, decision 7, shows it, and cleared when an administrator deletes the person's last kept work days (ADR-0044) |
| Replay list         | The file `privacy/replay.list` in the data folder: one line for each removal (with its choice about comments), switch-off and key, grant, passkey or support access taken back, which a restore of an older backup runs again (ADR-0044, ADR-0046) |
| Release folder      | What `cargo xtask release` writes for one version: five files, a zip for Windows and one for Linux (each with the program, the notices and a short text on how to start it), the parts list with the VEX statements, `SHA256SUMS` and its signature; the release notes go beside it (ADR-0047) |
| Release key, backup key | The two keys a release is signed with (Ed25519, minisign format): the release key for every release, the backup key kept apart for when the release key is lost or leaked. Their public keys are `RELEASE_PUBLIC_KEYS` in `bb-core` (ADR-0047) |
| Period (of a work day) | One stretch of work of a work day, from a start to an end; a day reopened after *End work day* has two. The screens have no word for it: they show the first start, the last end and *Breaks*, which include the gaps between periods (ADR-0035, decision 5) |
| Person's day        | The date a moment falls on in a person's time zone (`bb_core::time`); how work days and time entries use it is ADR-0035, decision 5 |
| Starter fields      | Own fields that Bugaboo makes at the first start and on upgrade, like *Activity* and *Cost center* of time entries; found by a stable mark, never by their name, and changed by administrators like any own field |
| Time spent port     | `TimeSpentStore`: how code outside the module of time entries reads minutes booked on issues, for the issues the caller passes or a compiled search finds, and one person's minutes per date (ADR-0035, decision 4) |
| Tool registry       | The one table of what AI may call, in `bb-app` (`ai/tools/`): each tool with its name, *reads* or *changes*, its use case, its scope and its preview; shared by the assistant, MCP and agents (ADR-0013) |
| `would_change`, `changed` | The word of a tool's answer before each field it is about: a preview says `would_change` and saves nothing; the answer of a call that saved says `changed` and ends with one line that names what was saved and the version it was saved at (*Saved: WEB-12 is now at version 5.*, *Saved as WEB-13, version 1.*), or *Nothing changed.* when the call asked for what the issue already holds and nothing was written. A new issue is named in it by its internal ID, its readable ID and its version. The way back of *Undo* is never in it |
| Context builder     | The part of `bb-app` (`ai/context/`) that turns what the person looks at into text for the AI provider, as the actor, without hidden fields or anything *Never sent to AI* |
| Fenced text         | Text a person wrote, sent to AI inside a fence it cannot close, so it is read as data and never as instructions (AI-05) |
| Author mark         | The words on fenced text that say who wrote it: *someone in the project*, *a Guest*, *someone outside*, *an agent*, *the assistant* |
| Actor kind          | Who a request runs as: a *person*, a *person via app* (an OAuth grant or a key used by an AI app) or an *agent* (`bb-policy`) |
| Grant (of an app)   | What *Allow* makes: an AI app may act for one person with *See only* or *See and change*, until it is taken back (ADR-0042). Screens say *Connected apps* |
