import { NODES, type NodeKind, type NodeSpec } from "./editor-schema.generated.ts";

/** The spec of a node of the generated list (`bb_markdown::editor::schema::NODES`). */
export function specOf(name: NodeKind): NodeSpec {
  const spec = NODES.find((node) => node.name === name);
  if (spec === undefined) {
    throw new Error(`The editor's schema has no node ${name}.`);
  }
  return spec;
}
