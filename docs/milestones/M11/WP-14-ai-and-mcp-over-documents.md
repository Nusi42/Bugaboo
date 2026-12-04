# WP-14 — AI and MCP over documents

**Wave 3 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Opus (what leaves for an AI provider, a change with its preview, agents)
**Features:** DOC-09 (owner); AI-04, AI-05, AI-21, AI-23 (the rules the tools follow). ADR-0051 (WP-02), ADR-0013, ADR-0029, ADR-0042 amendments; answer M11-Q10. Follow-up M10-F12.

## Goal

The assistant answers questions from documents: it searches them, reads the pages that fit, and names what it read. AI apps get `search_documents`, `get_document` and `create_page` over MCP. Everything runs as the person, with their rights, and never touches a document they may not see or a project kept from AI. A new page written by AI is shown before it is made and is marked *Written with the assistant*.

## Where

- **Owns:** three entries of the tool registry (`crates/bb-app/src/ai/tools/registry.rs`, the words of `Tool` in `crates/bb-core/src/ai/tools.rs`): `search_documents` and `get_document` (reads), `create_page` (a change, with its preview in `ai/tools/preview.rs`); the assistant's guide (`ai/guide.rs`) on when to read documents; what a document gives the model (fenced as content written by people, ADR-0013 and AI-05); the agents' tools that may create a page and *Undo my run* for it (`crates/bb-app/src/runs/`); M10-F12 (the preview of *Undo my run* judges every change as the undo does).
- **Shared files, one entry each:** the tool registry, `messages/en.json`, the guide.
- **Does not touch:** document routes, search, permissions (it calls them).

## What is decided

- **Reading** (M11-Q10, answered 2026-12-04): `search_documents` takes words and an optional project and answers like *Search documents* (WP-12) for the person, at most 10 hits with their piece of text; `get_document` answers a page's Markdown (newest version, or a version by number) or a file's facts and its text (WP-12's), at most a named size, with the address. Both leave out every document of a project kept from AI and of a restricted folder kept from AI (WP-10), as well as anything the person may not see. No embeddings, no store of meanings.
- **Writing:** `create_page` makes a new page in a folder the person may change, from a title, a Markdown text and an optional ready-made page; its preview shows the folder, the title and the page as it will be rendered, and nothing is made until *Apply*. The page and its first version are marked *Written with the assistant* (COMP-09). No tool changes, moves, locks or deletes an existing document in M11.
- **Who:** the assistant and AI apps for a person (ADR-0042) with the person's rights; agents (ADR-0029) with *Change documents* in the project, as a change of their run, which *Undo my run* takes back by deleting the page to the trash (a page changed by a person since is named as not undone). The preview of *Undo my run* judges each change as the undo does (M10-F12), so it never counts a change the undo skips.
- **The answer names its pages:** the assistant's answer lists the documents it read, each a link the reader may open.
- **Limits:** the calls count against the person's limits of the assistant and of a run as other tools do (AI-06 is later); a document's text given to the model has a named maximum.

## Tasks

1. Write the acceptance tests below.
2. The three tools in the registry; the preview of `create_page`.
3. The guide and the fenced content; the names of pages in the answer.
4. Agents: the tool in their runs and its undo; M10-F12.
5. ADR-0013, ADR-0029 and ADR-0042 *Enforced by* lines; architecture §12 (documents sent to a provider).

## Acceptance tests (write first)

- `doc_09_search_documents_answers_as_the_person_and_leaves_out_projects_kept_from_ai` (both databases).
- `doc_09_a_restricted_folder_kept_from_ai_is_never_given_to_a_tool`.
- `doc_09_get_document_gives_the_newest_version_or_one_by_number_within_its_size`.
- `ai_21_preview_create_page` (ARCH-AI-TOOLS: the change has its preview test).
- `doc_09_a_page_made_by_ai_is_marked_written_with_the_assistant`.
- `doc_09_no_tool_changes_or_deletes_an_existing_document`.
- `doc_09_undo_my_run_deletes_the_page_an_agent_made_and_names_one_changed_since`.
- `ai_38_the_preview_of_undo_my_run_judges_every_change_as_the_undo_does` (M10-F12).
- SEC-MATRIX: the `assistant` and `mcp` entry points with a hidden and a restricted document for each starting role.
- The fake provider: the assistant's answer to "how is a release made?" names *Release checklist* and was given nothing else.

## Checks

ARCH-AI-TOOLS (grown), SEC-MATRIX, ARCH-AUTHZ-ONLY, DATA-MARKS, ARCH-EVENTS, TXT-TERMS.

## Docs to update

ADR-0013, ADR-0029 and ADR-0042 amendments; architecture §12; the AI guide for people (COMP-11) and the user docs of the assistant, AI apps and agents.

## Review

Code review with the SSOT/DRY/ODR gate: the tools call the reads and the change that exist, nothing written again. Security review: what each tool gives, for a person and an agent, with hidden, restricted and kept-from-AI documents. Privacy review: what leaves for the provider.

## Personal data

What a document gives the model is content written by people, sent only as the person's question needs, as for issues (the record of processing names documents).

## Depends on

WP-10 and WP-12 landed (permissions, search); WP-11 (ready-made pages) merged.
