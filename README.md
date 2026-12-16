<p align="center">
  <img src="docs/media/banner.svg" alt="Bugaboo: a self-hosted issue tracker and project management for teams of people and AI agents" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-5b3fd9" alt="License: AGPL-3.0-or-later"></a>
  <a href="docs/adr/0040-version-numbers.md"><img src="https://img.shields.io/badge/version-0.7.0-5b3fd9" alt="Version 0.7.0"></a>
  <a href="#where-it-stands"><img src="https://img.shields.io/badge/status-pre--1.0-orange" alt="Status: before version 1.0"></a>
  <a href="web/packages/api-client/LICENSE"><img src="https://img.shields.io/badge/API%20client-MIT-2ea44f" alt="The API client is under the MIT license"></a>
</p>

# Bugaboo

**A self-hosted issue tracker and project management for teams of people and AI agents.** Plain words, every screen on a phone as well as on a computer, and privacy built in.

*Bug* plus *boo*, as in shooing a bug away: you hush it, mark it done, and it is gone.

<p align="center">
  <img src="docs/media/issue-list-themes.gif" alt="The list of issues of Quillmoor Cycle Works, a made-up bicycle workshop, grouped by status, shown one after the other in the four themes Daylight, Paper, Dusk and Midnight" width="100%">
</p>

<sub>The pictures on this page show **Quillmoor Cycle Works, a made-up bicycle workshop**, with made-up people. Its repairs, frames, orders and open day are only the example. The top picture shows its list in the four themes of the app. The picture of the timeline shows the plan of a mobile app in the sample organization that comes with Bugaboo, also made up.</sub>

> **Before version 1.0.** Version 0.7.0 is a free public preview: what you see below works and is tested. Teams and connections to other tools are the part being built next.

## Who it is for

Bugaboo is for a team that wants to keep track of its work in one place it owns: a workshop, an office, a school, a club, a software team. Each piece of work is an *issue*: a repair, a question, an order, a bug. People report issues, pick them up, talk about them and mark them done.

- **One program to install.** The server and the app in the browser are one program, with its database built in. No cloud account, no outside service.
- **Plain words for everyone.** The screens are written for people who are not experts, with the same words everywhere ([glossary](docs/glossary.md)). It works with a keyboard and a screen reader, and on phones, tablets and computers alike.
- **Privacy by design.** No tracking, no outside scripts or fonts, only the cookies it needs. It is built for teams in Germany and elsewhere in the EU, with the GDPR in mind ([more below](#privacy)).
- **Project management, step by step.** Built today: projects and sub-projects, each with its own roles, fields and workflows; lists that you filter, group by status, person or any field, and keep as saved searches to share; and time on issues with a timer or by hand, with the working hours of each day as German law asks; the assistant, AI apps and agents; the timeline with Gantt charts, dependencies, work times and plan warnings; the privacy tools, backups, upgrades and signed releases; boards, calendars, a map of how issues relate, releases, dashboards and searches by e-mail; and documents: folders, pages and files with versions, locks and search. Planned: teams and connections to other tools ([what comes next](#what-comes-next)).
- **One team of people and AI agents.** Everything about a piece of work stays on its issue, so whoever picks it up next, a person or an agent, starts from what the last one knew. Agents and AI apps work on issues through MCP, with at most the rights of their person ([more below](#ai-agents-and-bugaboo-as-shared-memory)).

## A short tour

### Find anything in a moment

Press `Ctrl` `K` and type: quick search finds issues, saved searches, projects and pages while you type. Lists can be filtered, grouped and saved, and a search language with a visual builder answers questions like *everything about brakes that is not done*.

<p align="center">
  <img src="docs/media/quick-search.gif" alt="A recording: quick search opens over the list, finds the issues about brakes while the word is typed, and one is opened" width="100%">
</p>

### Everything about a piece of work on one page

An issue holds its description, its status, the person it is assigned to, labels, tags and the fields your team adds, such as *Customer* or *Frame size*. Sub-issues, links to other issues, files, comments and the history of every change are there too.

<p align="center">
  <img src="docs/media/open-an-issue.gif" alt="A recording: the pointer opens the issue about a cargo bike from the list; its page shows the description, the status Repairing, the details and its sub-issue" width="100%">
</p>

### Report an issue in a few seconds

*New issue* is one key away (`C`). A draft is kept if you close the window, and each team can choose which fields the form shows.

<p align="center">
  <img src="docs/media/report-an-issue.gif" alt="A recording: in the list of the repairs, the window for a new issue opens, a title is typed, and the new issue opens" width="100%">
</p>

### Plan on a timeline

Any list can be shown as a timeline: its issues as bars over the days, weeks or months, grouped by the goal they belong to, with the dependencies between them as arrows. With *Plan by effort* the bars are worked out from the estimates and from the working hours and days away of each person, and plan warnings say when a plan does not fit, such as a goal that ends after its due date. *Deadline drivers* outlines the chain of issues that sets the end.

<p align="center">
  <img src="docs/media/timeline.png" alt="The timeline of the goal Mobile app 2.0 in weeks: its six issues as bars after today, joined by arrows where one waits for another, each with its person, the goal's bar over them ending at its due date, and Not scheduled yet beside the chart" width="100%">
</p>

### A board, a calendar and a map

The same search can also be a board of cards in columns by status, with rows by person and a card limit for a column; a calendar of the issues on their due dates; or a relation map of everything connected to an issue, step by step, that never shows a chain through an issue you may not see. Dragging a card changes its status through the workflow, and dragging an issue to another day changes its date. Releases say where a bug was found and where its fix is planned.

<p align="center">
  <img src="docs/media/board.png" alt="The board of the project Website of the sample organization: its issues as cards in columns by status, in rows by the person they are assigned to, and the column In progress over its card limit of three" width="100%">
</p>

### Your own way of working

Each project can have its own statuses and the steps between them, drawn as a map. A step can ask for something first, such as who does the work. You change a workflow as a draft, try it, and publish it when it is right.

<p align="center">
  <img src="docs/media/workflows.png" alt="The workflow of the repairs drawn as a map: Booked in, Checked, Waiting for parts, Repairing, Ready for pickup and Picked up, with the steps between them" width="100%">
</p>

### Who sees and does what

Roles and permissions are set up in the browser, for the whole organization or for one project. A customer can be a *Guest* in one project, a field can be hidden from a role, and *Check access* answers what one person can do, project by project. One set of rules decides every read and every change: in the browser, in search, in notifications, and later for AI apps too.

<p align="center">
  <img src="docs/media/roles.png" alt="The page of roles and permissions: the six starting roles and the two roles of the workshop, Mechanic and Bookkeeper" width="100%">
</p>

### On a computer and on a phone

<table>
  <tr>
    <td width="68%">
      <img src="docs/media/issue-page.png" alt="The page of one issue: the list on the left, the description, status and details on the right" width="100%">
    </td>
    <td width="32%" align="center">
      <img src="docs/media/issue-list-phone.png" alt="The list of the repairs on a phone" width="100%">
    </td>
  </tr>
</table>

The pictures and recordings show the theme Paper. The app has four themes, two light and two dark, and settings for the size of text and the spacing.

### Also there today

Time on issues with a timer or by hand, estimates, a weekly timesheet and the daily start and end of work, with plain warnings for the working-time rules; signing in with a password, a passkey or a two-step code; invitations and groups; notifications in the app and by e-mail; files with previews; saved searches you can share, pin to the sidebar and get by e-mail; totals of any search, grouped by a field; dashboards built from ready-made boxes and shared like saved searches; keyboard shortcuts you can change; and a security log that shows when somebody tampered with it.

## AI in Bugaboo

AI can help with issues in three ways, and each can be switched on or off by itself:

- **Agents** work on their own on issues a person hands over. A person reviews the result.
- **AI apps**, such as Claude Code, work as you, with at most your rights.
- **The assistant** is a helper in a panel. It only proposes; nothing is saved until you press **Apply**.

The assistant is off at the start. Nothing marked *Never sent to AI* leaves Bugaboo. Every change an AI makes is marked and can be undone in one step.

[How AI works in Bugaboo](userDocs/ai/ai-in-bugaboo.md)

## AI agents and Bugaboo as shared memory

*Built in milestone M7 of the [roadmap](docs/04-milestones.md): the **assistant** beside the page, which answers questions about an issue and proposes a change that you see before and after, apply, and can undo; the page where an administrator sets AI up (the provider or a model on your own server, the agreement, what goes where); AI apps that sign in through MCP; runs of an app that can be undone in one step; and agent work on the issue: *Hand over* to an agent, its attempts, questions and plan, and the review that accepts, sends back or throws away; and *My agents*, where a person sees what their agents do and wait for, pauses or stops them, sets their limits and makes standing rules, with a page for each agent and a list of every agent for administrators; standing rules that hand over what a saved search finds, so an agent can work with nobody watching; and a guide to AI inside the app.*

An AI agent starts fresh every time. It remembers nothing of yesterday and knows only what is written down where it can read it. A person keeps much of a task in their head; an agent cannot.

Bugaboo is meant to be the place where it is written down. When you hand an issue to an agent, the issue holds everything: the **brief** (what is wanted, and when it is done), each **attempt** with its plan, steps and results, the **questions** the agent asked and your **answers**. The next agent, or a person, continues where the last one stopped instead of starting from nothing. And the work stays in your hands:

- **Reached through MCP,** the open standard through which AI apps and agents use other programs. An AI app works as you and can do what you can do, no more.
- **Permissioned like everything else.** An agent can do at most what its person can, sees only what that person may see, and is never the person an issue is assigned to.
- **Asks instead of guessing.** A question waits on the issue and you get a notification. You can ask an agent to show its plan before it starts.
- **Every result is reviewed.** You accept it, send it back with a note, or throw it away, and then everything the agent changed is undone in one step.
- **Off until you turn it on.** An administrator decides whether AI is used at all, for the organization or for a project.

The details are in the [decision record about agents](docs/adr/0029-ai-agents.md) and the [feature list](docs/01-feature-list.md) (AI-20 to AI-38).

## What comes next

In the order of the [roadmap](docs/04-milestones.md):

1. **Teams and connections to other tools:** company sign-in, automation hooks and the rest of the assistant.
2. **Then:** tools for administrators, and live updates.

Every planned feature is in the [feature list](docs/01-feature-list.md).

## Where it stands

<p align="center">
  <img src="docs/media/roadmap.svg" alt="The 16 milestones M0 to M15 as tiles with their number of features: M0 to M11 are done, M12 (teams, integrations and AI 1.0) is next" width="100%">
</p>

Twelve of the 16 milestones are done, and releases are out ([releases](https://github.com/Nusi42/Bugaboo/releases)). The version number counts toward the plan ([how](docs/adr/0040-version-numbers.md)): today it is **0.7.0**, **0.9.0** will mean that every planned feature is built, and **1.0.0** comes after the last milestone.

## Try it

To install a release, follow [Install Bugaboo](userDocs/install/README.md). To run Bugaboo from its source, first install [Git](https://git-scm.com), [Node.js](https://nodejs.org) 26 and [Rust](https://rustup.rs), on Windows, Linux or WSL. Then type:

```sh
git clone https://github.com/Nusi42/Bugaboo.git
cd Bugaboo
cargo xtask dev --sample
```

The last command fetches the few other things it needs, builds Bugaboo (the first time takes a while) and starts it on a sample organization of 50 made-up people. Then it shows the address to open in your browser. It also says where the file `sign-in.txt` is: sign in as the first person in it, an administrator. Without `--sample`, Bugaboo starts empty and a short setup guides you.

## Privacy

Bugaboo runs where you put it and sends nothing anywhere unless an administrator turns it on (e-mail and AI). It has no tracking and loads nothing from other websites. Every stored field that holds personal data is marked as such, so that it can be exported, removed and kept only as long as the rules of the organization say: everybody downloads their own data from *My settings*, and administrators switch off and remove people and set how long each kind of data is kept. Bugaboo helps an organization meet the GDPR; the organization that runs it stays responsible.

## Contributing

How Bugaboo is built and checked, its architecture, how to make the pictures on this page again, and the contributor license agreement are in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Bugaboo is free software under the [GNU Affero General Public License, version 3 or later](LICENSE) (`AGPL-3.0-or-later`). In plain words: you may use it, change it and run your changed version. If you give a changed version to others, or let others use it over a network, you must share its source under the same license.

The client library of its API, [`@bugaboo/api-client`](web/packages/api-client), is under the [MIT license](web/packages/api-client/LICENSE), so your own programs can use it without taking on the AGPL.

The maintainer also offers Bugaboo under other terms, for example for a commercial edition; ask if you need that.
