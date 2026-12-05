import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { getSchema } from "@tiptap/core";
import { Node as PmNode, type Schema } from "@tiptap/pm/model";
import { describe, expect, it } from "vitest";

import {
  ChipViews,
  MARKS,
  NODES,
  extensionsOf,
  moduleLocation,
  startConversion,
  type Node,
  type NodeSpec,
} from "@bugaboo/editor/testing";

import { repoRoot } from "./ports.ts";

/** The words do not matter to a schema. */
const labels = { itemDone: "", itemNotDone: "" };

/** The sanitizer corpus, the texts the native test of `bb-markdown` reads. */
const corpus = join(repoRoot, "crates/bb-markdown/tests/corpus");

const conversion = startConversion(() => readFileSync(moduleLocation));
const schema: Schema = getSchema(
  extensionsOf({ conversion, imageHosts: [], labels, chips: new ChipViews() }),
);

/**
 * What the schema Tiptap builds says of each node of the generated list, in the shape of that list.
 * Tiptap may give a node a group more (`block list`) and attributes more; the generated ones must be
 * among them.
 */
function built(spec: NodeSpec): NodeSpec {
  const type = schema.nodes[spec.name];
  const node = type?.spec;
  const groups = (node?.group ?? "").split(" ");
  return {
    name: spec.name,
    content: node?.content ?? "",
    group: groups.includes(spec.group) ? spec.group : (node?.group ?? ""),
    inline: type?.isInline === true,
    atom: node?.atom === true,
    marks: spec.marks === null ? null : (node?.marks ?? null),
    attrs: spec.attrs.filter((attr) => attr in (node?.attrs ?? {})),
  };
}

describe("doc_01_the_editor_schema_is_the_generated_one", () => {
  it("has exactly the nodes of the generated list, with their content, group and attributes", () => {
    expect(Object.keys(schema.nodes).toSorted()).toEqual(NODES.map((node) => node.name).toSorted());
    expect(NODES.map((spec) => built(spec))).toEqual(NODES);
  });

  it("has exactly the marks of the generated list, in their order", () => {
    expect(Object.keys(schema.marks)).toEqual([...MARKS]);
  });
});

/** The texts of the corpus the editor can hold, with their documents. */
function heldTexts(): [string, Node][] {
  return readdirSync(corpus)
    .filter((file) => file.endsWith(".md"))
    .flatMap((name) => {
      const opened = conversion.open(readFileSync(join(corpus, name), "utf8"), []);
      return "document" in opened ? [[name, opened.document] as [string, Node]] : [];
    });
}

describe("doc_01_the_documents_of_the_corpus_fit_the_editor", () => {
  it.each(heldTexts())("%s is a document of the schema and writes back the same", (_, document) => {
    const node = PmNode.fromJSON(schema, document);
    node.check();
    expect(conversion.markdown(node.toJSON(), [])).toBe(conversion.markdown(document, []));
  });
});
