# WP-01 — Decision records, words, the UX gaps, the maintainer's answers

**Wave 0 · Folder / branch:** `bugaboo.win1` / `WIN1` · **Model:** Opus (the lead)
**Features:** AUTH-04, AUTH-08, NTF-03, NTF-04, NTF-05, AI-06, AI-11, AI-12, AI-13, AI-14, AI-24, QRY-09, SEC-05, SEC-07, SEC-19, SEC-20 (as docs). Docs only.

## Goal

The answers to M12-Q1…Q16 stand where they belong before a builder of wave 1 starts, and the package files of wave 1 are written from them.

## Owns

`docs/adr/0053` to `0055` (new) and the amendments named in the [README](README.md); `docs/glossary.md`; architecture §2, §6, §7 and §12; `docs/02-ux-design.html` (the missing frames); the wording of the feature list where an answer changes it; the package files of M12; the HTML pages generated from these.

## Tasks

1. ADR-0053 *Company sign-in* (Q2, Q3, Q4), ADR-0054 *Restricted issues and See as …* (Q1, Q11), ADR-0055 *Webhooks, import and export* (Q6, Q7, Q8).
2. Amendments: ADR-0013 (Q9, Q10), ADR-0025 (*Restrict issues*, *Import issues*, *Export a project*, *See as someone else*, with their starting roles and whether a key or an agent may hold them), ADR-0029 (Q5), ADR-0042 (Q14), ADR-0044 and ADR-0045 (the new records of a person and their periods), ADR-0046 (Q13).
3. The glossary: the words of M12, each with what not to say.
4. The frames the UX design lacks, for a computer and a phone.
5. Architecture §12: the threats of M12 and *Personal data in M12*; the safety check (Q12).
6. The package files WP-04 to WP-07, then those of each later wave before it starts.

## Acceptance tests

Docs only. The checks of a docs change are the tests: PLAN-TRACE, DOC-ADR-ENFORCED, META-RULE-TRACE, DOC-GENERATED, TXT-TERMS, LINT-LINKS, LINT-SPELL, FMT-MD.

## Review

A reviewer with a fresh context reads the docs against the answers, with the SSOT/DRY/ODR gate: one home for each rule, the others point to it.

## Depends on

The answers (given 2026-12-17). Wave 1 waits for it.
