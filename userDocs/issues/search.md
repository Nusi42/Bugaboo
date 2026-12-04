# Searching for issues

The search bar stands above a list of issues. It has two ways to write the same search. Switching between them never loses anything.

## The words box

The box at the start of the bar, "Find words in titles and descriptions", is the quickest way to find issues: type a few words and the list follows when you stop typing for a moment. It finds the issues whose title or description has every word. It writes one filter into the search, `title contains "…" or description contains "…"`, which Advanced search shows like any other; empty the box to take it away. On a phone the box stands above "Filters". Press `/` to go to it.

## Simple search

Each filter is a button, filled with a soft color, for example "Priority: at least high". Press it to change the filter, or press its ✕ to take it away. "Add filter" lists the fields you may read, each with the icon of its kind: the most used first, then all fields by name. Its box has the focus at once, so you can type a few letters of a field straight away. "Any of" joins filters with *or*: write them with "or" between them.

A filter that has no picker is a button with a dashed outline and its text. Press it to change it as text.

## Advanced search

Write the search as text, for example `status is Open and assigned to is me`. The words are marked, suggestions come up where the cursor is, and a mistake is underlined and told in plain words below the box before anything is sent to the server. Press `Esc` to close the suggestions. Press "Help" for a sheet of the words with examples that go into the search with one press.

When Bugaboo thinks you meant another word, a button such as "Use “priority”" puts it right and runs the search. While you are still typing at the end of the text, the list below keeps the results of the last search without a note; the note that they are the last ones comes when you leave the box or move the cursor away from the end. When the address of a page holds a search with a mistake, the page says "Fix the mistake to see issues." with "Help".

A field you may not read is told exactly like a field that does not exist.

Press `/` to go to the search bar: to the words box in Simple search, to the box of the text in Advanced search.

### Looking for words

`contains` finds issues that have words in their title, description, comments or file names: `contains crash`, or `contains "login error"` for both words, which may be in different texts of the issue. End a word with `*` to find every word that starts like it: `contains notif*`. A word is a run of letters and digits; capitals do not matter, but letters and accents are looked at as they are written, so `Straße` and `strasse` are two words.

Issues that have the words in their **title** come first, then the others, newest first. Write `sort by` to choose another order. `title contains …` and `description contains …` look in that one text only. A field of your own that holds a long text is searched as `notes contains …`.

The limits of a search (how many filters, how long) are on [Limits of a search](search-limits.md).

### Lengths of time

A field that holds a length of time is written in hours and minutes: `2 hours`, `45 minutes` or `1 hour 30 minutes`. Only minutes and hours are used, so a search means the same for everyone. A bare number such as `5` is a mistake, and Bugaboo shows how to write it.

## Saving and sharing

"Save search" keeps the filters, with how the results are shown, under a name. At first only you can see it. A saved search has its own address, `/s/…`, and appears in the menu under "Saved searches": the ones you created, then the ones shared with you, each with the icon of how it shows its results (a list, a board, a timeline, a map or a calendar).

"Show as" above the results is a row of five buttons on a computer: List, Board, Timeline, Map and Calendar. The arrow keys move from one to the next. On a phone it is a list to pick from in the sheet of "Filters".

When you change an open saved search, "Save" (your own) or "Save a copy" (somebody else's) appears next to its name. Leaving without saving keeps the saved search as it was.

What you can do with an open saved search is under "More" beside it: "Share" (for your own searches), "E-mail me this search" and, with agents, "Create a standing rule". "Share" lists the groups and projects you may share with. Everyone sees only the issues and fields they are allowed to see. A project lead can also choose a saved search as the project's list.

When a search finds nothing, the page shows its filters, each with ✕ to take it away, and "Remove all filters".

## The list

The list under the search bar is the list of the project too: the same filters, the same columns. **Customize** chooses the columns, their order and width; a column is sorted by pressing its name. **Group by** puts the issues in groups, for example by status group or by who they are assigned to, each with its count; a group folds with its arrow. Under each group a quiet row of totals says how many issues it holds and, under each column of *Estimated time*, *Time left*, *Time spent* or an own field of numbers, their sum. A sum adds up only the values you may see; when fewer issues gave a value than the group holds, it says so: "2h over 1 of 2 issues". The count line says how many issues the search finds among those you may read and how many are shown. Tick issues to change many at once.

A project can show a saved search as its list: its filters and columns are what you see when you open the project, until you change them.

## Quick search

Press `Ctrl` and `K` anywhere, or the button *Search* in the menu. Type words: the issues whose title has them come up under the box, with your saved searches and pages that match. The first result is ready: `Enter` opens it, the arrow keys choose another one, `Esc` closes the box. Typing an issue ID such as `WEB-142` opens that issue.

Quick search shows only what you may read, like every search.

## On a phone

The search bar is one button, "Filters (3)", that opens the filters in a sheet from the bottom. Advanced search is a text box in the same sheet.
