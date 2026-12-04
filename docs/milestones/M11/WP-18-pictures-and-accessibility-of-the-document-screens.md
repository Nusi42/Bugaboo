# WP-18 — Pictures and accessibility of the document screens

**Wave 4 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Sonnet (pictures and their review against a fixed list; checks that exist grow by entries)
**Features:** DOC-01, DOC-02, DOC-03, DOC-05, DOC-07, DOC-08 (all document screens, in four themes); UX-04 (accessibility).

## Goal

Every new screen of M11 has its reference pictures in the four themes on a computer and a phone, and every drag and every tool of the new screens works by keys and with a screen reader.

## Where

- **Owns:** `web/app/e2e/visual/` (the reference pictures of the document screens and the fixed data and clock they are made from), TEST-VISUAL's list of screens (`xtask/src/checks/test_visual.rs`: the documents section, a page, the editor, compare, the trash, *Search documents*), TEST-A11Y's entries (the tree's drag, the pins' drag, the editor's toolbar), axe runs of the new screens, fixes of what the pictures and axe find in the screens of WP-15 to WP-17.
- **Does not touch:** the server.

## What is decided

- **Pictures** as in M10 (M10-Q19): made from fixed data and a fixed clock with motion off, compared on the Windows run only, within the 10 MB limit of TEST-VISUAL; if the new pictures need more room, the lead asks the maintainer before the limit changes. Three runs in a row must agree before the new pictures count.
- **Keys:** every drag of the new screens is named in `web/app/src/shared/drag-kinds.ts` with its typed way; the editor's toolbar, the side panel, the versions panel, compare and the badge of a lock are reached and named by keys; a chip says the issue's ID, status and title to a screen reader.
- **Looked at:** the builder looks at every picture against the ten rules of UX design §1.1 and the visual system of §7 and names the pictures in the report.

## Tasks

1. Write the acceptance tests below.
2. The reference pictures; TEST-VISUAL's list.
3. TEST-A11Y's entries; axe in the four themes; the fixes found.
4. A report with every picture looked at.

## Acceptance tests (write first)

- TEST-VISUAL: the document screens in four themes, computer and phone (`visual documents …`).
- TEST-A11Y: `a11y the tree moves a document by keys`, `a11y the editor's toolbar by keys`, `a11y compare by keys`, `a11y a pin moved by keys`, axe without findings in the four themes.

## Checks

TEST-VISUAL (grown), TEST-A11Y (grown), THEME-ONLY.

## Docs to update

Architecture §11 (*Visual tests*: the new screens); the accessibility statement if something it promises changes.

## Review

A UX review of all pictures in the four themes on computer and phone; code review of the fixes with the SSOT/DRY/ODR gate.

## Personal data

The pictures show invented people only.

## Depends on

Waves 1 to 3 merged. WP-19's measurements wait until this package has pushed its last change.
