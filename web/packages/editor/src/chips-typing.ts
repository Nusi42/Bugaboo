/**
 * Typed and pasted issue IDs become chips (DOC-04): found with the one rule of an ID in
 * `bb-markdown`, where the person changed the text, as the renderer finds them.
 */
import type { Node as PmNode } from "@tiptap/pm/model";
import { Plugin, PluginKey, type EditorState, type Transaction } from "@tiptap/pm/state";

import { chipName, ID } from "./chips.ts";
import type { Conversion } from "./conversion.ts";
import type { MarkKind } from "./editor-schema.generated.ts";

/** Marks in which an issue ID is no chip: the renderer finds none in code or in a link. */
const NO_CHIPS_IN: ReadonlySet<string> = new Set<MarkKind>(["code", "link"]);

/** A stretch of the new document. */
interface Range {
  readonly from: number;
  readonly to: number;
}

/** The places of the new document that one step changed, and those before it moved along. */
function withStep(
  ranges: readonly Range[],
  map: ReturnType<Transaction["steps"][number]["getMap"]>,
): Range[] {
  const moved = ranges.map((range) => ({
    from: map.mapResult(range.from, -1).pos,
    to: map.mapResult(range.to, 1).pos,
  }));
  map.forEach((_oldStart, _oldEnd, newStart, newEnd) => {
    moved.push({ from: newStart, to: newEnd });
  });
  return moved;
}

/** The places of the new document that the transactions changed. */
function changedRanges(transactions: readonly Transaction[]): readonly Range[] {
  return transactions
    .flatMap((transaction) => transaction.steps)
    .reduce<readonly Range[]>((ranges, step) => withStep(ranges, step.getMap()), []);
}

/** An ID found where a chip should be. */
interface Found extends Range {
  readonly id: string;
}

/** What the search for IDs in a block needs to know. */
interface Search {
  readonly conversion: Conversion;
  readonly changed: readonly Range[];
  /** Where the cursor stands, unless the change was a paste: an ID ending there is still typed. */
  readonly typingAt: number | undefined;
}

/** The IDs of one run of plain text that the change touched. */
function idsOfRun(run: string, runStart: number, search: Search): Found[] {
  return search.conversion
    .issueIds(run)
    .map((place): Found => ({
      from: runStart + place.start,
      to: runStart + place.end,
      id: run.slice(place.start, place.end),
    }))
    .filter(
      (place) =>
        place.to !== search.typingAt &&
        search.changed.some((range) => range.from <= place.to && range.to >= place.from),
    );
}

/** The IDs of a block of text, run by run: a chip, an image, code or a link ends a run. */
function idsOfBlock(block: PmNode, at: number, search: Search): Found[] {
  const found: Found[] = [];
  let run = "";
  let runStart = at + 1;
  block.forEach((child, offset) => {
    const plain = child.isText && !child.marks.some((mark) => NO_CHIPS_IN.has(mark.type.name));
    if (plain) {
      run += child.text ?? "";
      return;
    }
    found.push(...idsOfRun(run, runStart, search));
    run = "";
    runStart = at + 1 + offset + child.nodeSize;
  });
  found.push(...idsOfRun(run, runStart, search));
  return found;
}

/** The meta of a transaction of pasted content: every ID in it becomes a chip, also the last one. */
export const PASTED = "bugaboo-pasted";

const chipsKey = new PluginKey("issueChips");

/** The chips the transactions call for, as one more transaction; `null` when there are none. */
function chipsOf(
  transactions: readonly Transaction[],
  state: EditorState,
  conversion: Conversion,
): Transaction | null {
  const chipType = state.schema.nodes[chipName];
  const changed = changedRanges(transactions);
  if (chipType === undefined || changed.length === 0) {
    return null;
  }
  const pasted = transactions.some((transaction) => transaction.getMeta(PASTED) === true);
  const search: Search = {
    conversion,
    changed,
    typingAt: pasted || !state.selection.empty ? undefined : state.selection.head,
  };
  const found: Found[] = [];
  state.doc.descendants((block, at) => {
    if (!block.isTextblock) {
      return true;
    }
    const touched = changed.some((range) => range.from <= at + block.nodeSize && range.to >= at);
    if (touched && block.type.spec.code !== true) {
      found.push(...idsOfBlock(block, at, search));
    }
    return false;
  });
  if (found.length === 0) {
    return null;
  }
  const transaction = state.tr;
  for (const place of found.toReversed()) {
    const marks = state.doc.resolve(place.from + 1).marks();
    transaction.replaceWith(place.from, place.to, chipType.create({ [ID]: place.id }, null, marks));
  }
  return transaction;
}

/**
 * Turns IDs into chips where the person typed or pasted, as the renderer finds them: in a run of
 * text without code or a link. An ID the cursor still stands at the end of waits, so `WEB-14` does
 * not become a chip on the way to `WEB-142`.
 */
export function chipsWhileTyping(conversion: Conversion): Plugin {
  return new Plugin({
    key: chipsKey,
    appendTransaction: (transactions, _old, state) =>
      transactions.some((transaction) => transaction.docChanged)
        ? chipsOf(transactions, state, conversion)
        : null,
  });
}
