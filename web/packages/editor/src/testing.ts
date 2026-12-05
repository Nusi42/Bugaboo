/**
 * For tests that run under Node: the conversion started from the bytes of its module, without the
 * network, and the schema of the editor. The product loads the module with the editor and nothing
 * else.
 */
export { moduleLocation, startConversion, type Conversion } from "./conversion.ts";
export { extensionsOf } from "./schema.ts";
export { ChipViews } from "./chips.ts";
export { MARKS, NODES, type Node, type NodeSpec } from "./editor-schema.generated.ts";
