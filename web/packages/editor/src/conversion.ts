/**
 * Markdown to the editor's document and back, by `bb-markdown` in WebAssembly (ADR-0011, amendment
 * 2026-12-04): the module of `bb-wasm-editor`, built by `cargo xtask wasm` into `generated/` (never
 * committed). This file is the one place that loads it; the editor imports it with its own chunk, so
 * the module is fetched the first time a page is edited (PERF-04). There is no Markdown or HTML
 * library in the browser: the editor is set only from the document this gives.
 */
import { offsetsOf } from "@bugaboo/wasm-search/offsets";

import init, {
  image_allowed,
  initSync,
  issue_ids,
  link_allowed,
  open_page,
  page_markdown,
} from "../generated/bb_wasm_editor.js";
import type { Opened } from "./editor-schema.generated.ts";

/** Where the module is. Vite turns this into the address of the built file. */
export const moduleLocation = new URL("../generated/bb_wasm_editor_bg.wasm", import.meta.url);

/** Where an issue ID stands in a text, in units of the string. */
export interface Place {
  readonly start: number;
  readonly end: number;
}

/** What the editor asks of `bb-markdown`. */
export interface Conversion {
  /** The document of a page's Markdown, or why the editor cannot hold it. */
  readonly open: (text: string, imageHosts: readonly string[]) => Opened;
  /**
   * The Markdown of a document, in the one normal form of a page. The document is the editor's
   * JSON as ProseMirror gives it (untyped); `bb-markdown` reads it as a `Node` and refuses
   * anything else.
   */
  readonly markdown: (document: unknown, imageHosts: readonly string[]) => string;
  /** Where the issue IDs of a line of text are, as the renderer finds them. */
  readonly issueIds: (text: string) => readonly Place[];
  /** Whether a link to the address stays a link when the page is shown. */
  readonly linkAllowed: (address: string) => boolean;
  /** Whether an image from the address is shown with the page. */
  readonly imageAllowed: (address: string, imageHosts: readonly string[]) => boolean;
}

/** Whether a value read from the module is an answer of `open_page`. */
function isOpened(value: unknown): value is Opened {
  return (
    typeof value === "object" &&
    value !== null &&
    (("document" in value && typeof value.document === "object") ||
      ("unheld" in value && typeof value.unheld === "string"))
  );
}

const conversion: Conversion = {
  open: (text, imageHosts) => {
    const answer: unknown = JSON.parse(open_page(text, [...imageHosts]));
    if (!isOpened(answer)) {
      throw new Error("bb-markdown gave something that is no document.");
    }
    return answer;
  },
  markdown: (document, imageHosts) => page_markdown(JSON.stringify(document), [...imageHosts]),
  issueIds: (text) => {
    const bytes = issue_ids(text);
    const offsets = offsetsOf(text);
    const places: Place[] = [];
    for (let at = 0; at + 1 < bytes.length; at += 2) {
      places.push({
        start: offsets.inString(bytes[at] ?? 0),
        end: offsets.inString(bytes[at + 1] ?? 0),
      });
    }
    return places;
  },
  linkAllowed: (address) => link_allowed(address),
  imageAllowed: (address, imageHosts) => image_allowed(address, [...imageHosts]),
};

let loading: Promise<void> | undefined;

/** Loads the module on the first call; every later call gets the same answer. */
export function loadConversion(): Promise<Conversion> {
  loading ??= init({ module_or_path: moduleLocation }).then(() => {});
  // A failed load (the network) may be tried again the next time.
  loading.catch(() => {
    loading = undefined;
  });
  return loading.then(() => conversion);
}

/** Starts the module from its bytes, without the network: for tests that run under Node. */
export function startConversion(read: () => BufferSource): Conversion {
  initSync({ module: read() });
  return conversion;
}
