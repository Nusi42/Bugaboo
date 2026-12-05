/**
 * What the page editor adds to Tiptap's nodes, from the generated list: the attribute `tight` of a
 * list, the image and the issue chip (ADR-0011 amendment 2026-12-04).
 */
import { Extension, Node, type AnyExtension } from "@tiptap/core";
import type { Node as PmNode } from "@tiptap/pm/model";

import { chipNode, type ChipPlaces } from "./chips.ts";
import type { Conversion } from "./conversion.ts";
import { NODES } from "./editor-schema.generated.ts";
import { specOf } from "./spec.ts";

/** The attribute of a list that `bb-markdown` keeps beside Tiptap's: written without empty lines. */
const TIGHT = "tight";

/** `tight` on every list that keeps it, as the generated list says; a new list starts tight. */
const tightLists = Extension.create({
  name: "tightLists",
  addGlobalAttributes() {
    return [
      {
        types: NODES.filter((node) => node.attrs.includes(TIGHT)).map((node) => node.name),
        attributes: {
          [TIGHT]: { default: true, rendered: false, keepOnSplit: true },
        },
      },
    ];
  },
});

/** An image: only from an address the page would show, and never read from pasted HTML. */
function imageNode(conversion: Conversion, imageHosts: readonly string[]) {
  const spec = specOf("image");
  return Node.create({
    name: spec.name,
    group: spec.group,
    inline: spec.inline,
    atom: spec.atom,
    draggable: true,
    addAttributes() {
      return Object.fromEntries(spec.attrs.map((attr) => [attr, { default: null }]));
    },
    parseHTML() {
      return [];
    },
    renderHTML({ node }: { readonly node: PmNode }) {
      const src = String(node.attrs["src"] ?? "");
      const attributes: Record<string, string> = { alt: String(node.attrs["alt"] ?? "") };
      if (conversion.imageAllowed(src, imageHosts)) {
        attributes["src"] = src;
      }
      return ["img", attributes];
    },
  });
}

/** What the nodes of the page editor need. */
export interface OwnOptions {
  readonly conversion: Conversion;
  readonly imageHosts: readonly string[];
  readonly chips: ChipPlaces;
}

/** The attribute `tight`, the image and the chip. */
export function ownExtensions({ conversion, imageHosts, chips }: OwnOptions): AnyExtension[] {
  return [tightLists, imageNode(conversion, imageHosts), chipNode(chips)];
}
