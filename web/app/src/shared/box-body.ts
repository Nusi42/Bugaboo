import type { Schema } from "@bugaboo/api-client";

// The two shapes of a box of a dashboard and the one way from the first to the second, in a file
// that loads nothing but types, so the benchmarks ask for a box as the screen does
// (`web/tooling/bench/`).

/** A box as the person sees it: its place packed for them. */
export type Box = Schema<"BoxItem">;

/** A box as a change or a preview asks for it. */
export type AskedBox = Schema<"BoxBody">;

/** A box as a change asks for it: what the person sees of it, with its ID so the change keeps it. */
export function bodyOf(box: Box): AskedBox {
  return {
    id: box.id,
    kind: box.kind,
    column: box.column,
    row: box.row,
    width: box.width,
    height: box.height,
    title: box.title,
    by: box.by,
    shape: box.shape,
    span: box.span,
    saved_search: box.saved_search,
    search_text: box.search_text,
  };
}
