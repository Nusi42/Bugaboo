// Turns the OpenAPI document on standard input into TypeScript types. `cargo xtask gen api` runs
// this; nobody calls it by hand. Its one argument is the name of the mark of a string that the
// server rendered as HTML (from `bb-api-words`, so it is written once): such a property gets the
// type `SafeHtml`.
//
// The types of the whole API are too long for one file, so they come in parts: the addresses
// (`paths`), the shapes (`components`) and the operations (`operations`). Standard output is one
// JSON object with the text of each part by its name; each part imports what it names of the
// others. `schema.ts` puts them together again, so users import from one place.
import openapiTS, { astToString } from "openapi-typescript";
import ts from "typescript";

const safeHtmlMark = process.argv[2];
if (safeHtmlMark === undefined) {
  throw new Error("the name of the safe-HTML mark is missing");
}

const chunks = [];
for await (const chunk of process.stdin) {
  chunks.push(chunk);
}
// A description is wrapped where the doc comment in Rust is. Its lines are joined again, so the
// comment of the type holds the words and not the margins; a list and a new paragraph stay.
const document = JSON.parse(Buffer.concat(chunks).toString("utf8"), (name, value) =>
  (name === "description" || name === "summary") && typeof value === "string"
    ? value.replaceAll(/(?<!\n)\n(?![\n\-*|>#`]|\d+\.)/gu, " ")
    : value,
);

// An object that lists no properties is an open object, whose form is somebody else's standard:
// the challenge and the answer of a passkey belong to WebAuthn. openapi-typescript would make it
// `Record<string, never>`, an object that must stay empty.
const openObject = ts.factory.createTypeReferenceNode("Record", [
  ts.factory.createKeywordTypeNode(ts.SyntaxKind.StringKeyword),
  ts.factory.createKeywordTypeNode(ts.SyntaxKind.UnknownKeyword),
]);

const syntaxTree = await openapiTS(document, {
  // Not `immutable`: that would make every list a `readonly T[]`, which the `Readable` helper of
  // openapi-fetch cannot read (it turns such a list into an object without `map`). Screens take
  // answers as read-only parameters instead (lint: prefer-readonly-parameter-types).
  immutable: false,
  transform(schemaObject) {
    if (schemaObject[safeHtmlMark] === true) {
      return ts.factory.createTypeReferenceNode("SafeHtml");
    }
    const open =
      schemaObject.type === "object" &&
      schemaObject.properties === undefined &&
      schemaObject.additionalProperties === undefined;
    return open ? openObject : undefined;
  },
});

// The part of each declaration, by its name; `webhooks` and `$defs` are empty and stay with the
// part they belong to.
const partOf = {
  paths: "paths",
  webhooks: "paths",
  components: "components",
  $defs: "components",
  operations: "operations",
};
const nodes = { paths: [], components: [], operations: [] };
for (const node of syntaxTree) {
  const part = partOf[node.name?.text];
  if (part === undefined) {
    throw new Error(`a declaration of no part: ${node.name?.text ?? ts.SyntaxKind[node.kind]}`);
  }
  nodes[part].push(node);
}
const parts = {};
for (const [part, declared] of Object.entries(nodes)) {
  const text = astToString(declared);
  // What the part names of the others, and the type of the server's HTML.
  const imports = Object.keys(nodes)
    .filter((other) => other !== part && text.includes(`${other}[`))
    .map((other) => `import type { ${other} } from "./${other}.ts";`);
  if (text.includes("SafeHtml")) {
    imports.push('import type { SafeHtml } from "../safe-html.ts";');
  }
  parts[part] = `${imports.join("\n")}\n\n${text}`;
}
process.stdout.write(JSON.stringify(parts));
