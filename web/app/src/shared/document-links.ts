import type { Schema } from "@bugaboo/api-client";

/** A link between a document and an issue made by hand; the others come from the text of a page (*Mentioned in*). */
export const BY_HAND: Schema<"LinkKind"> = "by-hand";
